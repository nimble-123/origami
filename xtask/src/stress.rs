//! `stress [iterations] [seed]`: mutation testing on stable Rust.
//!
//! Takes corpus files, applies random mutations (delete, insert or duplicate
//! bytes and lines, insert ABAP/CDS punctuation, comment and quote
//! characters), formats the result and checks:
//! * no X001 (self-check failed) and no X002 (panic);
//! * when formatting succeeds, formatting the output again gives the same
//!   output (idempotency).
//!
//! Each input is formatted at a random combination of line width, indent
//! width and keyword case from `idempotency::options`.
//!
//! An ABAP input that passes these checks also goes through `fix` with all
//! rewrite rules at the same settings: no X001 or X002, and a second `fix`
//! over the output rewrites nothing and returns it unchanged (F.8). A DDLS or
//! DDLX input does the same with the CDS rules. W005 is counted in the
//! summary by rule and invariant, not a failure.
//!
//! The warning rules (ABAP-FIX-043 and 044) run on the same inputs, alone
//! and with all rewrite rules: no X001 or X002; with only the warning rules
//! the output is what `format` writes (they change nothing); a second run
//! over the output gives the same findings. A finding that its check
//! withdraws (W005, "Warning of ABAP-FIX-043 withdrawn: failed check 043.6
//! (...)") is a disagreement of rule and check: it is counted by rule and
//! check in the summary, and the input is written to target/stress/ as
//! `warn{n}.abap`.
//!
//! The mutations are drawn one after another, so a seed always gives the
//! same inputs; the checks run in batches on one thread per core.
//!
//! Failing inputs are written to target/stress/ for reproduction.

use crate::corpus::{files, manifest};
use crate::root;
use origami_core::{
    CdsFixRule, Code, FixRule, FixSet, FixWarningRule, Fixed, Language, LanguageHint, Options,
    fix_set, fix_with, format,
};
use std::collections::BTreeMap;

/// xorshift64*: deterministic, no dependency.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
}

const SNIPPETS: &[&[u8]] = &[
    b".",
    b",",
    b":",
    b"(",
    b")",
    b"[",
    b"]",
    b"{",
    b"}",
    b"'",
    b"`",
    b"|",
    b"\"",
    b"*",
    b"\n",
    b" ",
    b"##NO_TEXT",
    b"@",
    b"->",
    b"=>",
    b"~",
    b"//",
    b"--",
    b"/*",
    b"*/",
    b";",
    b"\n*",
    b"IF ",
    b"ENDIF.",
    b"METHOD m.",
    b"ENDMETHOD.",
    b"VALUE #( ",
    b" )",
    b"define ",
    b"key ",
    b"\t",
    b"\r\n",
    b"\xc3\xa4",
];

fn mutate(rng: &mut Rng, src: &[u8]) -> Vec<u8> {
    let mut out = src.to_vec();
    let n = 1 + rng.below(4);
    for _ in 0..n {
        let len = out.len();
        match rng.below(6) {
            0 if len > 0 => {
                let at = rng.below(len);
                let cut = 1 + rng.below(8.min(len - at));
                out.drain(at..at + cut);
            }
            1 => {
                let at = rng.below(len + 1);
                let s = SNIPPETS[rng.below(SNIPPETS.len())];
                out.splice(at..at, s.iter().copied());
            }
            2 if len > 0 => {
                let a = rng.below(len);
                let b = (a + 1 + rng.below(40)).min(len);
                let piece = out[a..b].to_vec();
                let at = rng.below(len + 1);
                out.splice(at..at, piece);
            }
            3 => {
                // Swap two lines.
                let text = String::from_utf8_lossy(&out).into_owned();
                let mut lines: Vec<&str> = text.split('\n').collect();
                if lines.len() > 2 {
                    let a = rng.below(lines.len());
                    let b = rng.below(lines.len());
                    lines.swap(a, b);
                    out = lines.join("\n").into_bytes();
                }
            }
            4 if len > 0 => {
                // Re-indent a random line.
                let at = rng.below(len);
                let line_start = out[..at]
                    .iter()
                    .rposition(|&c| c == b'\n')
                    .map(|p| p + 1)
                    .unwrap_or(0);
                let spaces = rng.below(12);
                out.splice(line_start..line_start, std::iter::repeat_n(b' ', spaces));
            }
            _ => {
                // Join two lines.
                if let Some(p) = out.iter().position(|&c| c == b'\n') {
                    let skip = rng.below(len.max(1));
                    let p = out[skip.min(len)..]
                        .iter()
                        .position(|&c| c == b'\n')
                        .map(|q| q + skip)
                        .unwrap_or(p);
                    if p < out.len() {
                        out[p] = b' ';
                    }
                }
            }
        }
    }
    out
}

const BATCH: usize = 1_000;

/// What the checks found for one mutated input.
#[derive(Default)]
struct Outcome {
    formatted: bool,
    error: bool,
    fixed: bool,
    discarded: bool,
    /// The rules whose rewrites W005 discarded in the run with all rules
    /// (once per diagnostic), as `ABAP-FIX-038 F.3`.
    discarded_by: Vec<String>,
    /// The findings the warning rules made, and the failed checks of the
    /// findings they withdrew, as "ABAP-FIX-043 043.6".
    findings: usize,
    withdrawn: Vec<String>,
    problem: Option<String>,
}

/// The rule and the check of each W005 that withdraws a finding:
/// `ABAP-FIX-043 043.6`.
fn withdrawn(f: &Fixed) -> Vec<String> {
    f.result
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::W005)
        .filter_map(|d| {
            let rest = d.message.strip_prefix("Warning of ")?;
            let (rule, rest) = rest.split_once(" withdrawn: failed check ")?;
            let check = rest.split_once(' ').map_or(rest, |c| c.0);
            Some(format!("{rule} {check}"))
        })
        .collect()
}

/// The rule and the invariant of each W005 that discards the rewrites of a
/// statement: `ABAP-FIX-038 F.3`.
fn discarded_by(f: &Fixed) -> Vec<String> {
    f.result
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::W005)
        .filter_map(|d| {
            let rest = d.message.split_once(" discarded: ")?.1;
            let (rule, rest) = rest.split_once(" failed check ")?;
            let check = rest.split_once(' ').map_or(rest, |c| c.0);
            Some(format!("{rule} {check}"))
        })
        .collect()
}

/// The findings of a run by rule and note, sorted.
fn found(f: &Fixed) -> Vec<(&'static str, String)> {
    let mut v: Vec<_> = f
        .findings
        .iter()
        .map(|x| (x.rule, x.note.clone()))
        .collect();
    v.sort();
    v
}

type Rules<'a> = (&'a [FixRule], &'a [CdsFixRule], &'a [FixWarningRule]);

fn check(mutated: &[u8], hint: &LanguageHint, opts: &Options, rules: Rules) -> Outcome {
    let mut o = Outcome::default();
    let r = format(mutated, hint, opts);
    if r.has(Code::X001) || r.has(Code::X002) {
        let d = r
            .diagnostics
            .iter()
            .find(|d| matches!(d.code, Code::X001 | Code::X002))
            .unwrap();
        o.problem = Some(format!("{} {}", d.code.as_str(), d.message));
    } else if let Some(out) = &r.output {
        o.formatted = true;
        let again = format(out, hint, opts);
        if again.output.as_deref() != Some(&out[..]) {
            o.problem = Some("not idempotent".into());
        }
    } else {
        o.error = true;
    }
    // The same input through `fix` with every rule: no X001 or X002, and a
    // second run over the output is stable (F.8).
    let fixable = matches!(
        r.language,
        Some(Language::Abap | Language::Ddls | Language::Ddlx)
    );
    if o.problem.is_none() && fixable {
        let (abap, cds, warnings) = rules;
        let fix = |src: &[u8]| fix_with(src, hint, opts, abap, cds, crate::fix_oracle::RELEASE);
        let f = fix(mutated);
        if let Some(d) = f
            .result
            .diagnostics
            .iter()
            .find(|d| matches!(d.code, Code::X001 | Code::X002))
        {
            o.problem = Some(format!("fix: {} {}", d.code.as_str(), d.message));
        } else if let Some(out) = &f.result.output {
            o.fixed = !f.rewrites.is_empty();
            o.discarded = f.result.has(Code::W005);
            o.discarded_by = discarded_by(&f);
            let again = fix(out);
            if again.result.output.as_deref() != Some(&out[..]) || !again.rewrites.is_empty() {
                o.problem = Some("fix: not idempotent".into());
            }
        }
        // The warning rules, alone and with all rewrite rules.
        if o.problem.is_none() && !warnings.is_empty() && r.language == Some(Language::Abap) {
            warn(mutated, hint, opts, rules, &r, &mut o);
        }
    }
    o
}

/// The warning rules on one input: alone (the output is `format`'s) and with
/// all rewrite rules (no X001 or X002), each twice (the same findings).
fn warn(
    mutated: &[u8],
    hint: &LanguageHint,
    opts: &Options,
    rules: Rules,
    plain: &origami_core::FormatResult,
    o: &mut Outcome,
) {
    let (abap, cds, warnings) = rules;
    let runs: [(&str, &[FixRule]); 2] = [("alone", &[]), ("with all rules", abap)];
    for (run, rewrites) in runs {
        let set = FixSet {
            rules: rewrites,
            cds,
            warnings,
            release: crate::fix_oracle::RELEASE,
        };
        let f = fix_set(mutated, hint, opts, &set);
        if let Some(d) = f
            .result
            .diagnostics
            .iter()
            .find(|d| matches!(d.code, Code::X001 | Code::X002))
        {
            o.problem = Some(format!("warnings {run}: {} {}", d.code.as_str(), d.message));
            return;
        }
        o.findings += f.findings.len();
        o.withdrawn.extend(withdrawn(&f));
        if rewrites.is_empty() && f.result.output != plain.output {
            o.problem = Some("warnings alone: the output is not format's".into());
            return;
        }
        let Some(out) = &f.result.output else {
            continue;
        };
        // a finding that was withdrawn is no finding: only runs without a
        // W005 are compared
        let again = fix_set(out, hint, opts, &set);
        if withdrawn(&f).is_empty() && withdrawn(&again).is_empty() && found(&again) != found(&f) {
            o.problem = Some(format!(
                "warnings {run}: a second run gives other findings ({} then {})",
                f.findings.len(),
                again.findings.len()
            ));
            return;
        }
    }
}

pub fn run(args: &[&str]) -> Result<(), String> {
    let iterations: usize = args.first().and_then(|a| a.parse().ok()).unwrap_or(5_000);
    let seed: u64 = args
        .get(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(0x5EED_0F0E_1C0D_E5A7);
    let m = manifest()?;
    let mut inputs: Vec<(String, Vec<u8>)> = Vec::new();
    for r in &m.repo {
        for (_, path) in files(r) {
            let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
            if bytes.len() < 40_000 {
                inputs.push((path.to_string_lossy().into_owned(), bytes));
            }
        }
    }
    if inputs.is_empty() {
        return Err("no corpus files — run `cargo xtask corpus fetch`".into());
    }
    let out_dir = root().join("target/stress");
    std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    // Each input gets a random line width, indent and keyword case.
    let settings = crate::idempotency::options();
    let mut rng = Rng(seed | 1);
    let rules = crate::fix_oracle::all_rules();
    let cds_rules: Vec<CdsFixRule> = origami_fix::cds::rule_ids()
        .filter_map(origami_fix::cds::rule)
        .collect();
    let mut failures = 0;
    let mut formatted = 0;
    let mut errors = 0;
    let mut fixed = 0;
    let mut discarded = 0;
    let mut findings = 0;
    let mut withdrawn_checks: BTreeMap<String, usize> = BTreeMap::new();
    let mut discarded_rules: BTreeMap<String, usize> = BTreeMap::new();
    let warnings: Vec<FixWarningRule> = origami_fix::warning_rule_ids()
        .filter_map(origami_fix::warning_rule)
        .collect();
    // The mutations are drawn in order, so a seed gives the same inputs as
    // before; each batch is then checked on one thread per core.
    for first in (0..iterations).step_by(BATCH) {
        let batch: Vec<_> = (first..iterations.min(first + BATCH))
            .map(|it| {
                let (name, src) = &inputs[rng.below(inputs.len())];
                let mutated = mutate(&mut rng, src);
                let opts = &settings[rng.below(settings.len())];
                (it, name, mutated, opts)
            })
            .collect();
        let outcomes = crate::parallel(&batch, |(_, name, mutated, opts)| {
            check(
                mutated,
                &LanguageHint::Path(name.to_string()),
                opts,
                (&rules, &cds_rules, &warnings),
            )
        });
        for ((it, name, mutated, opts), o) in batch.iter().zip(outcomes) {
            formatted += o.formatted as usize;
            errors += o.error as usize;
            fixed += o.fixed as usize;
            discarded += o.discarded as usize;
            findings += o.findings;
            for d in &o.discarded_by {
                *discarded_rules.entry(d.clone()).or_default() += 1;
            }
            // W005 from a rule that must never be withdrawn: keep the input
            if o.discarded_by
                .iter()
                .any(|d| d.starts_with("ABAP-FIX-038 "))
            {
                let file = out_dir.join(format!("w005_038_{it}.abap"));
                std::fs::write(&file, mutated).map_err(|e| e.to_string())?;
            }
            if !o.withdrawn.is_empty() {
                let file = out_dir.join(format!("warn{it}.abap"));
                std::fs::write(&file, mutated).map_err(|e| e.to_string())?;
                for w in &o.withdrawn {
                    *withdrawn_checks.entry(w.clone()).or_default() += 1;
                }
            }
            let Some(p) = o.problem else { continue };
            failures += 1;
            let ext = name
                .rsplit('/')
                .next()
                .unwrap_or("x")
                .split_once('.')
                .map(|(_, e)| e)
                .unwrap_or("abap");
            let file = out_dir.join(format!("case{it}.{ext}"));
            std::fs::write(&file, mutated).map_err(|e| e.to_string())?;
            if failures <= 20 {
                eprintln!(
                    "FAIL {} ({p}, {}) from {name}",
                    file.display(),
                    crate::idempotency::label(opts)
                );
            }
        }
    }
    let by_rule = discarded_rules
        .iter()
        .map(|(k, v)| format!("{k} {v}"))
        .collect::<Vec<_>>()
        .join(", ");
    let kinds = withdrawn_checks
        .iter()
        .map(|(k, v)| format!("{k} {v}"))
        .collect::<Vec<_>>()
        .join(", ");
    println!(
        "stress: {iterations} mutated inputs (seed {seed}): {formatted} formatted, {errors} rejected with E-codes; fix with all rules (ABAP and CDS) rewrote {fixed}, W005 in {discarded} ({by_rule}); warning rules: {findings} findings, {} withdrawn ({kinds}); {failures} failures",
        withdrawn_checks.values().sum::<usize>(),
    );
    if failures > 0 {
        Err(format!("{failures} stress failure(s)"))
    } else {
        Ok(())
    }
}
