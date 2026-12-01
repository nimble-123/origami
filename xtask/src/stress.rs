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
//! summary, not a failure.
//!
//! The mutations are drawn one after another, so a seed always gives the
//! same inputs; the checks run in batches on one thread per core.
//!
//! Failing inputs are written to target/stress/ for reproduction.

use crate::corpus::{files, manifest};
use crate::root;
use origami_core::{CdsFixRule, Code, FixRule, Language, LanguageHint, Options, fix_with, format};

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
    problem: Option<String>,
}

fn check(
    mutated: &[u8],
    hint: &LanguageHint,
    opts: &Options,
    rules: (&[FixRule], &[CdsFixRule]),
) -> Outcome {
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
        let fix = |src: &[u8]| {
            let (abap, cds) = rules;
            fix_with(src, hint, opts, abap, cds, crate::fix_oracle::RELEASE)
        };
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
            let again = fix(out);
            if again.result.output.as_deref() != Some(&out[..]) || !again.rewrites.is_empty() {
                o.problem = Some("fix: not idempotent".into());
            }
        }
    }
    o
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
                (&rules, &cds_rules),
            )
        });
        for ((it, name, mutated, opts), o) in batch.iter().zip(outcomes) {
            formatted += o.formatted as usize;
            errors += o.error as usize;
            fixed += o.fixed as usize;
            discarded += o.discarded as usize;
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
    println!(
        "stress: {iterations} mutated inputs (seed {seed}): {formatted} formatted, {errors} rejected with E-codes; fix with all rules (ABAP and CDS) rewrote {fixed}, W005 in {discarded}; {failures} failures"
    );
    if failures > 0 {
        Err(format!("{failures} stress failure(s)"))
    } else {
        Ok(())
    }
}
