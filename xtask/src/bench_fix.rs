//! `cargo xtask bench-fix`: the cost of `origami fix` next to `format` on
//! the ABAP files of the test corpus, and of CDS-FIX-001 on its DDLS and
//! DDLX files. Writes `docs/benchmark-fix-data.json` and the generated
//! section of `docs/benchmark-fix.md`.
//!
//! Three ways to run on the same inputs: `format`; `fix` with no rule;
//! `fix` with all 40 rules (39 ABAP rules and CDS-FIX-001) and
//! `abap_release = "7.58"`. Series, one after another:
//!
//! * in process, one thread, 5 passes over the ABAP files: per file the
//!   three ways (the median of the 5 runs per file), and the stages of an
//!   all-rules run (lexing, one pass of matching, the rewrite stage, the
//!   last pass that makes no edit, the formatter on the rewritten source);
//! * a new process per file (median-sized, 95th-percentile-sized and largest
//!   ABAP file), 30 runs after 2 warm-up runs;
//! * the whole corpus from the command line with 1 to 10 threads, the first
//!   run and the median of the 5 runs after it, and peak memory from one
//!   more run under `/usr/bin/time -l`;
//! * each rule alone, in process on one thread, 5 passes over the corpus:
//!   `fix`, the rewrite stage, one pass of matching, and the rewrites made;
//! * the passes over the rules each file needs, by running the pipeline's
//!   passes rule by rule through the public API (checked against the
//!   pipeline's output);
//! * CDS-FIX-001 on the DDLS and DDLX files, in process and as one command;
//! * ABAP Cleaner, if `ABAP_CLEANER_PLUGINS` is set: its default profile,
//!   its rules that correspond to origami's ABAP rules, and those plus its
//!   layout rules, warm per file and over the whole project.
//!
//! A series starts only when the load average of the last minute is at
//! most 3; it waits otherwise, and the data records the load it started at.
//!
//! Run `cargo build --release -p abap-origami -p xtask`, then
//! `target/release/xtask bench-fix`. `--report` only rewrites the Markdown
//! section from the data file.

use crate::bench_compare::{command_line, ensure_memory, per_input, timed_jvm};
use crate::bench_matrix::{
    binary, compile_abap_cleaner_bench, f, machine, ms, peak_rss, round, sources, summary, today,
    wall_times,
};
use crate::fix_oracle::{RELEASE, all_rules};
use crate::root;
use origami_core::{CdsFixRule, Code, FixRule, Language, LanguageHint, Options, fix_with, format};
use origami_fix::Step;
use origami_fix::cds::CdsStep;
use origami_syntax::SourceText;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const PASSES: usize = 5;
const COLD_RUNS: usize = 30;
const PROJECT_RUNS: usize = 5;
const THREADS: [usize; 5] = [1, 2, 4, 8, 10];
const MAX_LOAD: f64 = 3.0;
/// Below this many rewrites the time per rewrite is not shown.
const MIN_REWRITES: f64 = 20.0;
const START: &str = "<!-- bench-fix:start -->";
const END: &str = "<!-- bench-fix:end -->";

/// The three ways to run: key, `fix` as the command, all rules.
const MODES: [(&str, bool, bool); 3] = [
    ("format", false, false),
    ("fix_none", true, false),
    ("fix_all", true, true),
];

/// The engine stage of each rule (docs/REWRITES.md, "Edits" and the rule
/// sections).
const STAGES: &[(&str, &str)] = &[
    ("ABAP-FIX-004", "tokens; statements (E2) for chains"),
    ("ABAP-FIX-005", "tokens; statements (E2) for chains"),
    ("ABAP-FIX-022", "statements (E2)"),
    ("ABAP-FIX-023", "statements (E2)"),
    ("ABAP-FIX-024", "statements (E2)"),
    ("ABAP-FIX-025", "statements (E2)"),
    ("ABAP-FIX-026", "statements (E2)"),
    ("ABAP-FIX-027", "added statements (E2b)"),
    ("ABAP-FIX-028", "added statements (E2b)"),
    ("ABAP-FIX-030", "added statements (E2b)"),
    ("ABAP-FIX-031", "added statements (E2b)"),
    ("ABAP-FIX-032", "comments (E3)"),
    ("ABAP-FIX-033", "comments (E3)"),
    ("ABAP-FIX-034", "comments (E3)"),
    ("ABAP-FIX-038", "tokens"),
    ("ABAP-FIX-039", "comments (E3)"),
    ("ABAP-FIX-040", "local declarations (E5)"),
    ("ABAP-FIX-041", "local declarations (E5)"),
    ("ABAP-FIX-042", "local declarations (E5)"),
    ("CDS-FIX-001", "CDS (E4)"),
];

fn stage(id: &str) -> &'static str {
    STAGES
        .iter()
        .find(|(r, _)| *r == id)
        .map_or("tokens", |(_, s)| s)
}

/// One input file.
struct Input {
    /// Relative to the repository root.
    rel: PathBuf,
    bytes: Vec<u8>,
    /// Normalized text, `None` if it does not decode.
    text: Option<String>,
    lines: usize,
    hint: LanguageHint,
    /// For a CDS file, its kind.
    cds: Option<Language>,
}

fn inputs() -> Result<(Vec<Input>, Vec<Input>), String> {
    let mut abap = Vec::new();
    let mut cds = Vec::new();
    for s in sources()? {
        let name = s.path.to_string_lossy().into_owned();
        let kind = if name.ends_with(".asddls") {
            Some(Language::Ddls)
        } else if name.ends_with(".asddlxs") {
            Some(Language::Ddlx)
        } else {
            None
        };
        if !s.abap && kind.is_none() {
            continue;
        }
        let input = Input {
            rel: s.path.strip_prefix(root()).unwrap_or(&s.path).to_path_buf(),
            text: SourceText::decode(&s.bytes)
                .ok()
                .map(|t| t.text().to_string()),
            lines: s.lines,
            hint: LanguageHint::Path(name),
            cds: kind,
            bytes: s.bytes,
        };
        if s.abap {
            abap.push(input)
        } else {
            cds.push(input)
        }
    }
    abap.sort_by(|a, b| a.rel.cmp(&b.rel));
    cds.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok((abap, cds))
}

fn time<T>(f: impl FnOnce() -> T) -> (f64, T) {
    let t = Instant::now();
    let r = std::hint::black_box(f());
    (ms(t), r)
}

/// Median, min and max of repeated totals, in ms.
fn spread(mut v: Vec<f64>) -> Value {
    v.sort_by(|a, b| a.total_cmp(b));
    json!({
        "n": v.len(),
        "p50": round(v[(v.len() - 1) / 2]),
        "min": round(v[0]),
        "max": round(v[v.len() - 1]),
    })
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[(v.len() - 1) / 2]
}

/// The 1-minute load average.
fn load() -> Option<f64> {
    let out = Command::new("sysctl")
        .args(["-n", "vm.loadavg"])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .find_map(|w| w.replace(',', ".").parse().ok())
}

/// Waits until the 1-minute load average is at most [`MAX_LOAD`] (at most
/// an hour) and returns it.
fn quiet(series: &str, loads: &mut serde_json::Map<String, Value>) -> Result<(), String> {
    let t = Instant::now();
    loop {
        let l = load().unwrap_or(0.0);
        if l <= MAX_LOAD {
            eprintln!("  {series} (load {l:.2}) …");
            loads.insert(series.into(), json!(round(l)));
            return Ok(());
        }
        if t.elapsed().as_secs() > 3600 {
            return Err(format!("load average {l:.2} above {MAX_LOAD} for an hour"));
        }
        eprintln!("  {series}: load {l:.2} above {MAX_LOAD}, waiting …");
        std::thread::sleep(std::time::Duration::from_secs(30));
    }
}

fn cds_rules() -> Vec<CdsFixRule> {
    origami_fix::cds::rule_ids()
        .filter_map(origami_fix::cds::rule)
        .collect()
}

/// The in-process series over the ABAP files: per file the three ways
/// (median of [`PASSES`] runs), and per pass the totals of the stages of an
/// all-rules run.
fn in_process(abap: &[Input], rules: &[FixRule], cds: &[CdsFixRule]) -> Value {
    let opts = Options::default();
    let running: Vec<FixRule> = rules
        .iter()
        .filter(|r| r.runs_at(RELEASE))
        .copied()
        .collect();
    let mut per_file = vec![[Vec::new(), Vec::new(), Vec::new()]; abap.len()];
    let mut totals: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    let mut rewrites = vec![0usize; abap.len()];
    let mut w005 = 0;
    for pass in 0..PASSES {
        let mut t: BTreeMap<&str, f64> = BTreeMap::new();
        for (k, s) in abap.iter().enumerate() {
            let (a, _) = time(|| format(&s.bytes, &s.hint, &opts));
            let (b, _) = time(|| fix_with(&s.bytes, &s.hint, &opts, &[], &[], RELEASE));
            let (c, fixed) = time(|| fix_with(&s.bytes, &s.hint, &opts, rules, cds, RELEASE));
            for (v, x) in per_file[k].iter_mut().zip([a, b, c]) {
                v.push(x);
            }
            *t.entry("format").or_default() += a;
            *t.entry("fix_none").or_default() += b;
            *t.entry("fix_all").or_default() += c;
            if pass == 0 {
                rewrites[k] = fixed.rewrites.len();
                w005 += usize::from(fixed.result.has(Code::W005));
            }
            let (Some(text), Ok(src)) = (&s.text, SourceText::decode(&s.bytes)) else {
                continue;
            };
            let (lex, step) = time(|| Step::new(text.clone()));
            *t.entry("lex").or_default() += lex;
            if let Ok(mut step) = step {
                step.release = RELEASE;
                let (m, _) = time(|| {
                    running
                        .iter()
                        .map(|r| (r.edits)(&step).len())
                        .sum::<usize>()
                });
                *t.entry("match").or_default() += m;
            }
            let (r, out) = time(|| origami_fix::rewrite(text, rules, RELEASE));
            *t.entry("rewrite").or_default() += r;
            let formatted = match &out.text {
                Some(o) => {
                    let (l2, _) = time(|| Step::new(o.clone()));
                    let (r2, _) = time(|| origami_fix::rewrite(o, rules, RELEASE));
                    *t.entry("last_pass").or_default() += (r2 - l2).max(0.0);
                    let bytes = src.encode(o);
                    time(|| format(&bytes, &LanguageHint::Explicit(Language::Abap), &opts)).0
                }
                None => a,
            };
            *t.entry("format_rewritten").or_default() += formatted;
        }
        for (key, v) in t {
            totals.entry(key).or_default().push(v);
        }
        eprintln!("    pass {} of {PASSES}", pass + 1);
    }
    let med: Vec<[f64; 3]> = per_file
        .into_iter()
        .map(|[a, b, c]| [median(a), median(b), median(c)])
        .collect();
    let col = |i: usize| med.iter().map(|m| m[i]).collect::<Vec<_>>();
    let per_line = med
        .iter()
        .zip(abap)
        .map(|(m, s)| m[2] * 1000.0 / s.lines.max(1) as f64)
        .collect();
    let mut order: Vec<usize> = (0..abap.len()).collect();
    order.sort_by(|&a, &b| med[b][2].total_cmp(&med[a][2]));
    let slowest: Vec<Value> = order
        .iter()
        .take(5)
        .map(|&k| {
            let s = &abap[k];
            json!({
                "path": s.rel.strip_prefix("corpus/repos").unwrap_or(&s.rel).display().to_string(),
                "lines": s.lines,
                "kb": round(s.bytes.len() as f64 / 1024.0),
                "format_ms": round(med[k][0]),
                "fix_none_ms": round(med[k][1]),
                "fix_all_ms": round(med[k][2]),
                "rewrites": rewrites[k],
            })
        })
        .collect();
    json!({
        "per_file": {
            "format": summary(col(0)),
            "fix_none": summary(col(1)),
            "fix_all": summary(col(2)),
            "fix_all_us_per_line": summary(per_line),
        },
        "slowest": slowest,
        "rewrites": rewrites.iter().sum::<usize>(),
        "files_rewritten": rewrites.iter().filter(|&&n| n > 0).count(),
        "w005_files": w005,
        "stages": totals.into_iter().map(|(k, v)| (k.to_string(), spread(v))).collect::<serde_json::Map<_, _>>(),
    })
}

/// Representative files: the median-sized, the 95th-percentile-sized and
/// the largest ABAP file.
fn representative(abap: &[Input]) -> Vec<&Input> {
    let mut v: Vec<&Input> = abap.iter().collect();
    v.sort_by_key(|s| (s.lines, s.bytes.len()));
    let at = |p: f64| v[((p / 100.0) * (v.len() - 1) as f64).round() as usize];
    vec![at(50.0), at(95.0), v[v.len() - 1]]
}

struct Configs {
    none: PathBuf,
    all: PathBuf,
}

fn configs() -> Result<Configs, String> {
    let dir = root().join("target/bench");
    let ids: Vec<String> = origami_fix::rule_ids()
        .chain(origami_fix::cds::rule_ids())
        .map(|id| format!("\"{id}\""))
        .collect();
    let release = "7.58";
    let none = dir.join("fix-none.toml");
    let all = dir.join("fix-all.toml");
    std::fs::write(&none, "[fix]\nrules = []\n").map_err(|e| e.to_string())?;
    std::fs::write(
        &all,
        format!(
            "[fix]\nrules = [{}]\nabap_release = \"{release}\"\n",
            ids.join(", ")
        ),
    )
    .map_err(|e| e.to_string())?;
    Ok(Configs { none, all })
}

/// The CLI in one of the [`MODES`], `--check`, with `args` and `paths`.
fn cli(bin: &Path, c: &Configs, mode: usize, args: &[&str], paths: &[&Path]) -> Command {
    let (_, is_fix, all) = MODES[mode];
    let mut cmd = Command::new(bin);
    cmd.current_dir(root()).env_remove("CLAUDECODE");
    if is_fix {
        cmd.arg("fix");
    }
    cmd.arg("--config")
        .arg(if all { &c.all } else { &c.none })
        .arg("--check")
        .args(args)
        .args(paths);
    cmd
}

/// Fails unless `cmd` exits with 0 or 1 (`--check` found changes).
fn runs_ok(mut cmd: Command) -> Result<(), String> {
    let out = cmd.output().map_err(|e| e.to_string())?;
    match out.status.code() {
        Some(0 | 1) => Ok(()),
        _ => Err(format!(
            "{:?} failed: {}",
            cmd.get_args().take(4).collect::<Vec<_>>(),
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .next()
                .unwrap_or("")
        )),
    }
}

fn cold(bin: &Path, c: &Configs, files: &[&Input]) -> Result<Value, String> {
    let mut rows = Vec::new();
    for s in files {
        let mut row = json!({ "lines": s.lines, "path": s.rel.display().to_string() });
        for (m, (key, ..)) in MODES.iter().enumerate() {
            let paths = [s.rel.as_path()];
            let v = wall_times(|| cli(bin, c, m, &[], &paths), 2, COLD_RUNS)?;
            row[*key] = summary(v);
        }
        rows.push(row);
    }
    Ok(Value::Array(rows))
}

/// One command over `paths`: the first run, the median of the
/// [`PROJECT_RUNS`] after it.
fn project(
    bin: &Path,
    c: &Configs,
    mode: usize,
    j: usize,
    paths: &[&Path],
) -> Result<Value, String> {
    ensure_memory("a whole-corpus run")?;
    let js = j.to_string();
    let v = wall_times(
        || cli(bin, c, mode, &["-j", &js], paths),
        0,
        PROJECT_RUNS + 1,
    )?;
    Ok(json!({ "cold_ms": round(v[0]), "warm": summary(v[1..].to_vec()) }))
}

/// Each rule alone, in process on one thread, [`PASSES`] passes over the
/// files: `fix`, the rewrite stage and one pass of matching; with the
/// baseline (`fix` with no rule, lexing) measured in the same passes.
fn per_rule(abap: &[Input], cds_files: &[Input], rules: &[FixRule], cds: &[CdsFixRule]) -> Value {
    let opts = Options::default();
    let n = rules.len() + cds.len();
    // Per rule and pass: fix, rewrite, match totals.
    let mut fix_t = vec![vec![0.0; PASSES]; n];
    let mut rw_t = vec![vec![0.0; PASSES]; n];
    let mut match_t = vec![vec![0.0; PASSES]; n];
    let mut base_abap = vec![0.0; PASSES];
    let mut base_cds = vec![0.0; PASSES];
    let mut lex_abap = vec![0.0; PASSES];
    let mut lex_cds = vec![0.0; PASSES];
    let mut rewrites = vec![0usize; n];
    let mut files = vec![0usize; n];
    let mut w005 = vec![0usize; n];
    for pass in 0..PASSES {
        for s in abap {
            base_abap[pass] += time(|| fix_with(&s.bytes, &s.hint, &opts, &[], &[], RELEASE)).0;
            let Some(text) = &s.text else { continue };
            let (lex, step) = time(|| Step::new(text.clone()));
            lex_abap[pass] += lex;
            let step = step.ok().map(|mut st| {
                st.release = RELEASE;
                st
            });
            for (k, r) in rules.iter().enumerate() {
                let one = std::slice::from_ref(r);
                let (a, fixed) = time(|| fix_with(&s.bytes, &s.hint, &opts, one, &[], RELEASE));
                fix_t[k][pass] += a;
                rw_t[k][pass] += time(|| origami_fix::rewrite(text, one, RELEASE)).0;
                if let Some(st) = &step
                    && r.runs_at(RELEASE)
                {
                    match_t[k][pass] += time(|| (r.edits)(st)).0;
                }
                if pass == 0 {
                    rewrites[k] += fixed.rewrites.len();
                    files[k] += usize::from(!fixed.rewrites.is_empty());
                    w005[k] += usize::from(fixed.result.has(Code::W005));
                }
            }
        }
        for s in cds_files {
            base_cds[pass] += time(|| fix_with(&s.bytes, &s.hint, &opts, &[], &[], RELEASE)).0;
            let (Some(text), Some(lang)) = (&s.text, s.cds) else {
                continue;
            };
            let (lex, step) = time(|| CdsStep::new(text.clone(), lang));
            lex_cds[pass] += lex;
            for (i, r) in cds.iter().enumerate() {
                let k = rules.len() + i;
                let one = std::slice::from_ref(r);
                let (a, fixed) = time(|| fix_with(&s.bytes, &s.hint, &opts, &[], one, RELEASE));
                fix_t[k][pass] += a;
                rw_t[k][pass] += time(|| origami_fix::cds::rewrite(text, lang, one)).0;
                if let Ok(st) = &step {
                    match_t[k][pass] += time(|| (r.edits)(st)).0;
                }
                if pass == 0 {
                    rewrites[k] += fixed.rewrites.len();
                    files[k] += usize::from(!fixed.rewrites.is_empty());
                    w005[k] += usize::from(fixed.result.has(Code::W005));
                }
            }
        }
        eprintln!("    pass {} of {PASSES}", pass + 1);
    }
    let ids = rules.iter().map(|r| r.id).chain(cds.iter().map(|r| r.id));
    let rows: Vec<Value> = ids
        .enumerate()
        .map(|(k, id)| {
            let is_cds = k >= rules.len();
            let (base, lex) = if is_cds {
                (&base_cds, &lex_cds)
            } else {
                (&base_abap, &lex_abap)
            };
            // Per pass, minus the baseline of the same pass.
            let fix_extra = fix_t[k].iter().zip(base).map(|(a, b)| a - b).collect();
            let rw_extra = rw_t[k].iter().zip(lex).map(|(a, b)| a - b).collect();
            json!({
                "id": id,
                "stage": stage(id),
                "files": if is_cds { cds_files.len() } else { abap.len() },
                "rewrites": rewrites[k],
                "files_rewritten": files[k],
                "w005_files": w005[k],
                "fix_ms": spread(fix_t[k].clone()),
                "fix_minus_baseline_ms": spread(fix_extra),
                "rewrite_ms": spread(rw_t[k].clone()),
                "rewrite_minus_lexing_ms": spread(rw_extra),
                "match_ms": spread(match_t[k].clone()),
            })
        })
        .collect();
    json!({
        "baseline_abap_ms": spread(base_abap),
        "baseline_cds_ms": spread(base_cds),
        "lexing_abap_ms": spread(lex_abap),
        "lexing_cds_ms": spread(lex_cds),
        "rules": rows,
    })
}

/// The passes over the rules one file needs, found by running the
/// pipeline's passes rule by rule: in each pass, every rule that reports
/// an edit on the current text is applied alone (`rewrite` with that rule).
/// Returns the passes (with edits, plus the last one without, at most 4) and
/// whether the text found equals the pipeline's output.
fn passes(text: &str, rules: &[FixRule]) -> (usize, bool) {
    let mut running: Vec<FixRule> = rules
        .iter()
        .filter(|r| r.runs_at(RELEASE))
        .copied()
        .collect();
    running.sort_by_key(|r| r.id);
    let mut t = text.to_string();
    let mut edited_passes = 0;
    for _ in 0..4 {
        let mut edited = false;
        for r in &running {
            let Ok(mut step) = Step::new(t.clone()) else {
                break;
            };
            step.release = RELEASE;
            if (r.edits)(&step).is_empty() {
                continue;
            }
            edited = true;
            if let Some(out) = origami_fix::rewrite(&t, std::slice::from_ref(r), RELEASE).text {
                t = out;
            }
        }
        if !edited {
            break;
        }
        edited_passes += 1;
    }
    let pipeline = origami_fix::rewrite(text, rules, RELEASE)
        .text
        .unwrap_or_else(|| text.to_string());
    ((edited_passes + 1).min(4), pipeline == t)
}

fn pass_counts(abap: &[Input], rules: &[FixRule]) -> Value {
    let results = crate::parallel(abap, |s| s.text.as_deref().map(|t| passes(t, rules)));
    let mut hist: BTreeMap<String, usize> = BTreeMap::new();
    let mut mismatches = 0;
    for (p, same) in results.into_iter().flatten() {
        *hist.entry(p.to_string()).or_default() += 1;
        mismatches += usize::from(!same);
    }
    json!({ "files_by_passes": hist, "emulation_differs": mismatches })
}

/// CDS-FIX-001 on the DDLS and DDLX files: per file in process (median of
/// [`PASSES`] runs), and as one command.
fn cds_series(
    bin: &Path,
    c: &Configs,
    files: &[Input],
    cds: &[CdsFixRule],
) -> Result<Value, String> {
    let opts = Options::default();
    let mut runs = vec![[Vec::new(), Vec::new()]; files.len()];
    let mut totals = [vec![], vec![]];
    let mut rewrites = 0;
    let mut rewritten = 0;
    for pass in 0..PASSES {
        let mut t = [0.0, 0.0];
        for (k, s) in files.iter().enumerate() {
            let (a, _) = time(|| format(&s.bytes, &s.hint, &opts));
            let (b, fixed) = time(|| fix_with(&s.bytes, &s.hint, &opts, &[], cds, RELEASE));
            runs[k][0].push(a);
            runs[k][1].push(b);
            t[0] += a;
            t[1] += b;
            if pass == 0 {
                rewrites += fixed.rewrites.len();
                rewritten += usize::from(!fixed.rewrites.is_empty());
            }
        }
        totals[0].push(t[0]);
        totals[1].push(t[1]);
    }
    let col = |i: usize| {
        runs.iter()
            .map(|r| median(r[i].clone()))
            .collect::<Vec<_>>()
    };
    let paths: Vec<&Path> = files.iter().map(|s| s.rel.as_path()).collect();
    let mut cli_runs = serde_json::Map::new();
    for (m, key) in [(0, "format"), (2, "fix_all")] {
        for j in [1, 10] {
            cli_runs.insert(format!("{key}_j{j}"), project(bin, c, m, j, &paths)?);
        }
    }
    Ok(json!({
        "files": files.len(),
        "lines": files.iter().map(|s| s.lines).sum::<usize>(),
        "per_file": { "format": summary(col(0)), "fix": summary(col(1)) },
        "total_ms": { "format": spread(totals[0].clone()), "fix": spread(totals[1].clone()) },
        "rewrites": rewrites,
        "files_rewritten": rewritten,
        "cli": cli_runs,
    }))
}

/// ABAP Cleaner's profiles: key, Bench mode, label.
const CLEANER: [(&str, &str); 3] = [
    ("default", "default profile"),
    ("fix-layout", "corresponding rules and layout rules"),
    ("fix", "corresponding rules only"),
];

fn java_lines(cp: &str, args: &[&str]) -> Vec<String> {
    Command::new("java")
        .args(["-cp", cp])
        .args(args)
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn abap_cleaner(abap: &[Input]) -> Result<Option<Value>, String> {
    let Ok(plugins) = std::env::var("ABAP_CLEANER_PLUGINS") else {
        return Ok(None);
    };
    let cp = compile_abap_cleaner_bench(&plugins)?;
    let list = root().join("target/bench/fix-abap-files.txt");
    let paths: Vec<String> = abap
        .iter()
        .map(|s| root().join(&s.rel).display().to_string())
        .collect();
    std::fs::write(&list, paths.join("\n") + "\n").map_err(|e| e.to_string())?;
    let mut profiles = serde_json::Map::new();
    for (mode, _) in CLEANER {
        ensure_memory("an ABAP Cleaner run")?;
        eprintln!("    ABAP Cleaner {mode} …");
        let out = root().join(format!("target/bench/fix-cleaner-{mode}.out"));
        let mut cmd = Command::new("java");
        cmd.args(["-Xmx2g", "-cp", &cp, "Bench", mode])
            .arg(&list)
            .arg("3")
            .arg(&out);
        let r = timed_jvm(&cmd)?;
        if r.wall.len() != 3 || r.reported.len() != 3 {
            return Err("ABAP Cleaner did not report three passes".into());
        }
        let (times, errors) = per_input(&out)?;
        profiles.insert(
            mode.into(),
            json!({
                "per_file_ms": summary(times.iter().map(|us| us / 1000.0).collect()),
                "errors": errors.len(),
                "project_cold_ms": round(r.wall[0]),
                "project_warm_ms": r.reported[2],
                "pass_ms": r.reported,
                "peak_rss_mb": r.rss,
            }),
        );
    }
    let version = std::fs::read_dir(&plugins)
        .ok()
        .and_then(|d| {
            d.flatten().find_map(|e| {
                let n = e.file_name().to_string_lossy().into_owned();
                n.strip_prefix("com.sap.adt.abapcleaner_")
                    .and_then(|v| v.strip_suffix(".jar"))
                    .map(str::to_string)
            })
        })
        .unwrap_or_default();
    Ok(Some(json!({
        "version": version,
        "jdk": command_line("java", &["-version"]).lines().nth(1).unwrap_or("").to_string(),
        "fix_rules": java_lines(&cp, &["Compare", "fix-profile"]),
        "layout_rules": java_lines(&cp, &["Compare", "profile"]),
        "profiles": profiles,
    })))
}

pub fn run() -> Result<(), String> {
    if cfg!(debug_assertions) {
        return Err(
            "build with `cargo build --release -p xtask` and run target/release/xtask bench-fix"
                .into(),
        );
    }
    let bin = binary()?;
    std::fs::create_dir_all(root().join("target/bench")).map_err(|e| e.to_string())?;
    let (abap, cds_files) = inputs()?;
    let rules = all_rules();
    let cds = cds_rules();
    let c = configs()?;
    let abap_paths: Vec<&Path> = abap.iter().map(|s| s.rel.as_path()).collect();
    for m in 0..MODES.len() {
        runs_ok(cli(&bin, &c, m, &[], &abap_paths[..1]))?;
    }
    eprintln!(
        "bench-fix: {} ABAP files, {} DDLS/DDLX files, {} ABAP rules and {} CDS rule",
        abap.len(),
        cds_files.len(),
        rules.len(),
        cds.len()
    );
    let mut loads = serde_json::Map::new();

    quiet("in process", &mut loads)?;
    let in_proc = in_process(&abap, &rules, &cds);
    quiet("new process per file", &mut loads)?;
    let cold_v = cold(&bin, &c, &representative(&abap))?;
    quiet("whole corpus", &mut loads)?;
    let mut threads = Vec::new();
    for j in THREADS {
        let mut row = json!({ "threads": j });
        for (m, (key, ..)) in MODES.iter().enumerate() {
            row[*key] = project(&bin, &c, m, j, &abap_paths)?;
        }
        threads.push(row);
    }
    let mut rss = serde_json::Map::new();
    for (m, (key, ..)) in MODES.iter().enumerate() {
        for j in [1, 10] {
            let cmd = cli(&bin, &c, m, &["-j", &j.to_string()], &abap_paths);
            rss.insert(format!("{key}_j{j}"), json!(peak_rss(&cmd)));
        }
    }
    quiet("per rule", &mut loads)?;
    let rules_v = per_rule(&abap, &cds_files, &rules, &cds);
    quiet("passes", &mut loads)?;
    let passes_v = pass_counts(&abap, &rules);
    quiet("CDS", &mut loads)?;
    let cds_v = cds_series(&bin, &c, &cds_files, &cds)?;
    quiet("ABAP Cleaner", &mut loads)?;
    let cleaner = abap_cleaner(&abap)?;

    let mut m = machine();
    m["os_version"] = json!(command_line("sw_vers", &["-productVersion"]));
    m["rustc"] = json!(command_line("rustc", &["-V"]));
    let data = json!({
        "date": today(),
        "machine": m,
        "corpus": {
            "abap_files": abap.len(),
            "abap_lines": abap.iter().map(|s| s.lines).sum::<usize>(),
        },
        "release": "7.58",
        "rules": origami_fix::rule_ids().chain(origami_fix::cds::rule_ids()).collect::<Vec<_>>(),
        "load": loads,
        "in_process": in_proc,
        "cold": cold_v,
        "threads": threads,
        "peak_rss_mb": rss,
        "per_rule": rules_v,
        "passes": passes_v,
        "cds": cds_v,
        "abap_cleaner": cleaner,
    });
    let path = root().join("docs/benchmark-fix-data.json");
    std::fs::write(&path, serde_json::to_string_pretty(&data).unwrap() + "\n")
        .map_err(|e| e.to_string())?;
    write_report(&data)?;
    eprintln!("bench-fix: wrote docs/benchmark-fix-data.json and docs/benchmark-fix.md");
    Ok(())
}

/// Rewrites the generated section of docs/benchmark-fix.md from
/// docs/benchmark-fix-data.json (`cargo xtask bench-fix --report`).
pub fn report_only() -> Result<(), String> {
    let text = std::fs::read_to_string(root().join("docs/benchmark-fix-data.json"))
        .map_err(|e| e.to_string())?;
    write_report(&serde_json::from_str(&text).map_err(|e| e.to_string())?)
}

fn write_report(d: &Value) -> Result<(), String> {
    let path = root().join("docs/benchmark-fix.md");
    let doc = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let (Some(a), Some(b)) = (doc.find(START), doc.find(END)) else {
        return Err(format!(
            "{} lacks the markers {START} … {END}",
            path.display()
        ));
    };
    let new = format!("{}{START}\n{}{}", &doc[..a], section(d), &doc[b..]);
    std::fs::write(&path, new).map_err(|e| e.to_string())
}

const LABELS: [(&str, &str); 3] = [
    ("format", "`format`"),
    ("fix_none", "`fix`, no rule"),
    ("fix_all", "`fix`, all 40 rules"),
];

/// `a / b`, as `2.4×`.
fn ratio(a: &Value, b: &Value) -> String {
    match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) if b > 0.0 => {
            let r = a / b;
            if r >= 10.0 {
                format!("{r:.0}×")
            } else {
                format!("{r:.1}×")
            }
        }
        _ => "–".into(),
    }
}

fn secs(v: &Value) -> String {
    v.as_f64()
        .map_or("–".into(), |x| format!("{:.2} s", x / 1000.0))
}

/// `p50 (min–max)` of a [`spread`].
fn range(v: &Value) -> String {
    format!("{} ({}–{})", f(&v["p50"]), f(&v["min"]), f(&v["max"]))
}

fn latency_row(name: &str, s: &Value) -> String {
    format!(
        "| {name} | {} | {} | {} | {} |\n",
        f(&s["p50"]),
        f(&s["p95"]),
        f(&s["p99"]),
        f(&s["max"])
    )
}

/// The generated Markdown section. Numbers come only from `d`.
fn section(d: &Value) -> String {
    let m = &d["machine"];
    let c = &d["corpus"];
    let ip = &d["in_process"];
    let st = &ip["stages"];
    let load: Vec<f64> = d["load"]
        .as_object()
        .map(|o| o.values().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    let lo = load.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = load.iter().copied().fold(0.0, f64::max);
    let mut s = String::new();
    s.push_str("<!-- Generated by `cargo xtask bench-fix` from docs/benchmark-fix-data.json; do not edit by hand. -->\n\n");
    s.push_str(&format!(
        "## Current measurement ({})\n\n{}, {} cores, {:.0} GB RAM, macOS {}, {}, origami at commit `{}`. Inputs: the {} ABAP files of the test corpus ({} lines); for CDS-FIX-001 its {} DDLS and DDLX files. `fix` with all rules: the {} rules of `origami fix` and `abap_release = \"{}\"`. Load average of the last minute at the start of each series: {:.1} to {:.1}. All times in milliseconds unless marked.\n\n",
        d["date"].as_str().unwrap_or(""),
        m["cpu"].as_str().unwrap_or(""),
        m["cores"].as_str().unwrap_or(""),
        m["memory_gb"].as_f64().unwrap_or(0.0),
        m["os_version"].as_str().unwrap_or(""),
        m["rustc"].as_str().unwrap_or(""),
        m["commit"].as_str().unwrap_or(""),
        c["abap_files"],
        c["abap_lines"],
        d["cds"]["files"],
        d["rules"].as_array().map_or(0, Vec::len),
        d["release"].as_str().unwrap_or(""),
        lo,
        hi,
    ));

    s.push_str("### One file, in process\n\nThe library functions `format` and `fix` on one thread, as in an editor server or the MCP server: the median of 5 runs per file, over every ABAP file.\n\n| Run | p50 | p95 | p99 | max | sum of the medians |\n|---|---:|---:|---:|---:|---:|\n");
    let pf = &ip["per_file"];
    for (k, label) in LABELS {
        let x = &pf[k];
        let sum = x["mean"].as_f64().unwrap_or(0.0) * x["n"].as_f64().unwrap_or(0.0);
        s.push_str(&format!(
            "| {label} | {} | {} | {} | {} | {} |\n",
            f(&x["p50"]),
            f(&x["p95"]),
            f(&x["p99"]),
            f(&x["max"]),
            f(&json!(sum))
        ));
    }
    s.push_str(&format!(
        "\nWith all rules, `fix` needs {} µs per line at the median (p99 {} µs); at the median file it takes {} the time of `format`. On the corpus the rules make {} rewrites in {} files; {} files report W005 (a rewrite discarded by the checker).\n\n",
        f(&pf["fix_all_us_per_line"]["p50"]),
        f(&pf["fix_all_us_per_line"]["p99"]),
        ratio(&pf["fix_all"]["p50"], &pf["format"]["p50"]),
        ip["rewrites"],
        ip["files_rewritten"],
        ip["w005_files"],
    ));
    s.push_str("The slowest files with all rules (median of 5 runs):\n\n| File | lines | KB | `format` | `fix`, all rules | ratio | rewrites |\n|---|---:|---:|---:|---:|---:|---:|\n");
    for x in ip["slowest"].as_array().into_iter().flatten() {
        s.push_str(&format!(
            "| `{}` | {} | {} | {} | {} | {} | {} |\n",
            x["path"].as_str().unwrap_or(""),
            x["lines"],
            f(&x["kb"]),
            f(&x["format_ms"]),
            f(&x["fix_all_ms"]),
            ratio(&x["fix_all_ms"], &x["format_ms"]),
            x["rewrites"],
        ));
    }

    s.push_str("\n### One file, a new process\n\nThe CLI with `--check`, a new process per call, start-up included, as in a pre-commit hook or an agent calling a command: 30 runs after 2 warm-up runs. `format` and `fix` with no rule read a configuration with an empty `[fix]` list, `fix` with all rules one that lists them.\n\n| File | Run | p50 | p95 | p99 | max |\n|---|---|---:|---:|---:|---:|\n");
    for (r, label) in d["cold"].as_array().into_iter().flatten().zip([
        "median-sized",
        "95th-percentile-sized",
        "largest",
    ]) {
        for (k, run) in LABELS {
            s.push_str(&latency_row(
                &format!("{label} ({} lines) | {run}", r["lines"]),
                &r[k],
            ));
        }
    }

    s.push_str("\n### Whole corpus\n\nOne command over all ABAP files (`--check`, the file paths on the command line): the median and the slowest of 5 runs after a first run that is not counted. Peak memory from one more run under `/usr/bin/time -l`.\n\n| Threads | `format` | `fix`, no rule | `fix`, all rules | max, all rules | all rules vs `format` |\n|---:|---:|---:|---:|---:|---:|\n");
    for r in d["threads"].as_array().into_iter().flatten() {
        s.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} |\n",
            r["threads"],
            f(&r["format"]["warm"]["p50"]),
            f(&r["fix_none"]["warm"]["p50"]),
            f(&r["fix_all"]["warm"]["p50"]),
            f(&r["fix_all"]["warm"]["max"]),
            ratio(&r["fix_all"]["warm"]["p50"], &r["format"]["warm"]["p50"]),
        ));
    }
    let rss = &d["peak_rss_mb"];
    let mb = |k: &str| rss[k].as_f64().map_or("–".into(), |x| format!("{x:.0} MB"));
    s.push_str(&format!(
        "\n| Peak memory | 1 thread | 10 threads |\n|---|---:|---:|\n| `format` | {} | {} |\n| `fix`, no rule | {} | {} |\n| `fix`, all rules | {} | {} |\n",
        mb("format_j1"),
        mb("format_j10"),
        mb("fix_none_j1"),
        mb("fix_none_j10"),
        mb("fix_all_j1"),
        mb("fix_all_j10"),
    ));

    s.push_str("\n### Where the time of an all-rules run goes\n\nIn process, one thread, summed over all ABAP files; the median of 5 passes over the corpus, in brackets the fastest and slowest pass.\n\n| Part | time (ms) |\n|---|---:|\n");
    for (k, label) in [
        ("format", "`format` of the input"),
        ("fix_all", "`fix`, all rules"),
        (
            "rewrite",
            "of which the rewrite stage (`origami_fix::rewrite`)",
        ),
        ("lex", "· lexing and structural pass of the input"),
        (
            "match",
            "· one pass of the 39 ABAP rules over the input, finding edits",
        ),
        (
            "last_pass",
            "· the last pass, which makes no edit, in the files that are rewritten",
        ),
        (
            "format_rewritten",
            "of which the formatter on the rewritten source",
        ),
    ] {
        s.push_str(&format!("| {label} | {} |\n", range(&st[k])));
    }
    let p50 = |k: &str| st[k]["p50"].as_f64().unwrap_or(0.0);
    let rest = p50("rewrite") - p50("lex") - p50("match") - p50("last_pass");
    s.push_str(&format!(
        "\nThe rest of the rewrite stage, {} ms at the medians, is applying the edits, lexing each step's output again, the generic checker and the rules' own checks, and the passes of matching beyond the first and the last; the profile below splits it.\n",
        f(&json!(rest))
    ));

    let pr = &d["per_rule"];
    s.push_str(&format!(
        "\n### Cost per rule\n\nEach rule alone, in process, one thread, summed over the files it runs on (the {} ABAP files; for CDS-FIX-001 the {} DDLS and DDLX files); the median of 5 passes over the corpus. The baseline is `fix` with no rule in the same passes: {} ms for the ABAP files, {} ms for the CDS files. *Extra* is the rule's `fix` minus the baseline; *rewrite stage* is `origami_fix::rewrite` with the rule alone minus lexing ({} ms); *matching* is one call of the rule on the lexed input, the cost of looking alone. Sorted by extra time.\n\n| Rule | Stage | rewrites | files | extra (ms) | spread (ms) | rewrite stage (ms) | matching (ms) | µs per rewrite |\n|---|---|---:|---:|---:|---:|---:|---:|---:|\n",
        c["abap_files"],
        d["cds"]["files"],
        f(&pr["baseline_abap_ms"]["p50"]),
        f(&pr["baseline_cds_ms"]["p50"]),
        f(&pr["lexing_abap_ms"]["p50"]),
    ));
    let mut rows: Vec<&Value> = pr["rules"].as_array().into_iter().flatten().collect();
    rows.sort_by(|a, b| {
        let x = |v: &Value| v["fix_minus_baseline_ms"]["p50"].as_f64().unwrap_or(0.0);
        x(b).total_cmp(&x(a))
    });
    for r in rows {
        let extra = &r["fix_minus_baseline_ms"];
        let n = r["rewrites"].as_f64().unwrap_or(0.0);
        let stage_ms = r["rewrite_minus_lexing_ms"]["p50"].as_f64().unwrap_or(0.0);
        let work = stage_ms - r["match_ms"]["p50"].as_f64().unwrap_or(0.0);
        let per = if n >= MIN_REWRITES && work > 0.0 {
            f(&json!(work * 1000.0 / n))
        } else {
            "–".into()
        };
        let stage_ms = if stage_ms < 0.0 {
            "≈ 0".into()
        } else {
            f(&json!(stage_ms))
        };
        s.push_str(&format!(
            "| {} | {} | {} | {} | {} | {}–{} | {} | {} | {} |\n",
            r["id"].as_str().unwrap_or(""),
            r["stage"].as_str().unwrap_or(""),
            r["rewrites"],
            r["files_rewritten"],
            f(&extra["p50"]),
            f(&extra["min"]),
            f(&extra["max"]),
            stage_ms,
            f(&r["match_ms"]["p50"]),
            per,
        ));
    }
    s.push_str(&format!("\n*µs per rewrite* is the rewrite stage minus matching, divided by the rewrites: what applying, relexing, checking and the second pass cost per rewrite. It is left out (–) for a rule with fewer than {MIN_REWRITES} rewrites or when the difference is not positive: there it is within the noise of the two measurements it is the difference of, and so is a rewrite stage shown as ≈ 0 (it came out slightly below the lexing measured separately). The extras do not add up to the extra of all rules together: each rule alone pays for lexing its own steps and for its own pass that makes no edit, while together the rules share them.\n", MIN_REWRITES = MIN_REWRITES as usize));

    let ps = &d["passes"];
    let hist: Vec<String> = ps["files_by_passes"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, v)| format!("{v} files {k} {}", if k == "1" { "pass" } else { "passes" }))
        .collect();
    s.push_str(&format!(
        "\n### Passes\n\nThe rules run in passes until a pass makes no edit, at most four (docs/CLI.md, \"Order of work\"). With all rules: {}. A file that is rewritten needs at least two passes, the last of which only looks. Found by repeating the pipeline's passes rule by rule through the public API; for {} files the text found this way differs from the pipeline's output. One pass that makes no edit costs {} ms over the files that are rewritten (the table above).\n",
        hist.join(", "),
        ps["emulation_differs"],
        f(&st["last_pass"]["p50"]),
    ));

    let cd = &d["cds"];
    s.push_str(&format!(
        "\n### CDS: CDS-FIX-001\n\nThe {} DDLS and DDLX files of the corpus ({} lines), `format` against `fix` with CDS-FIX-001; the rule makes {} rewrites in {} files.\n\n| Run | p50 | p95 | p99 | max | sum (median of 5 passes) |\n|---|---:|---:|---:|---:|---:|\n",
        cd["files"], cd["lines"], cd["rewrites"], cd["files_rewritten"],
    ));
    for (k, t, label) in [
        ("format", "format", "`format`, in process"),
        ("fix", "fix", "`fix`, in process"),
    ] {
        let x = &cd["per_file"][k];
        s.push_str(&format!(
            "| {label} | {} | {} | {} | {} | {} |\n",
            f(&x["p50"]),
            f(&x["p95"]),
            f(&x["p99"]),
            f(&x["max"]),
            f(&cd["total_ms"][t]["p50"])
        ));
    }
    s.push_str("\n| One command over the files | 1 thread | 10 threads |\n|---|---:|---:|\n");
    for (k, label) in [("format", "`format`"), ("fix_all", "`fix`, all rules")] {
        s.push_str(&format!(
            "| {label} | {} | {} |\n",
            f(&cd["cli"][format!("{k}_j1")]["warm"]["p50"]),
            f(&cd["cli"][format!("{k}_j10")]["warm"]["p50"]),
        ));
    }

    let a = &d["abap_cleaner"];
    if !a.is_null() {
        let p = &a["profiles"];
        let o_file = &pf["fix_all"];
        let j1 = &d["threads"][0]["fix_all"];
        s.push_str(&format!(
            "\n### ABAP Cleaner\n\nABAP Cleaner {} ({}) through its Java API, one JVM over the same {} files, one thread, `-Xmx2g`, 3 passes; warm is the third pass, cold the first pass including the JVM start (wall clock). origami: `fix` with all rules, in process per file (median of 5 runs) and the CLI with `-j 1` over the files (cold the first run, warm the median of the 5 after it). Per file in milliseconds. Files with errors: those ABAP Cleaner reported an error on (it leaves them unchanged; their time counts).\n\n| Tool | per file p50 | p95 | p99 | max | project cold | project warm | warm vs origami `-j 1` | files with errors |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|\n",
            a["version"].as_str().unwrap_or(""),
            a["jdk"].as_str().unwrap_or(""),
            c["abap_files"],
        ));
        s.push_str(&format!(
            "| origami `fix`, all rules | {} | {} | {} | {} | {} | {} | – | – |\n",
            f(&o_file["p50"]),
            f(&o_file["p95"]),
            f(&o_file["p99"]),
            f(&o_file["max"]),
            secs(&j1["cold_ms"]),
            secs(&j1["warm"]["p50"]),
        ));
        for (k, label) in CLEANER {
            let x = &p[k];
            s.push_str(&format!(
                "| ABAP Cleaner, {label} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
                f(&x["per_file_ms"]["p50"]),
                f(&x["per_file_ms"]["p95"]),
                f(&x["per_file_ms"]["p99"]),
                f(&x["per_file_ms"]["max"]),
                secs(&x["project_cold_ms"]),
                secs(&x["project_warm_ms"]),
                ratio(&x["project_warm_ms"], &j1["warm"]["p50"]),
                x["errors"],
            ));
        }
        let ids: Vec<String> = a["fix_rules"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|r| format!("`{r}`"))
            .collect();
        s.push_str(&format!(
            "\nPer file at the median, ABAP Cleaner takes {} (default profile), {} (corresponding rules and layout rules) and {} (corresponding rules only) the time of origami's `fix` with all rules. The corresponding rules ({}): {}. The layout rules are the {} rules of the layout profile of [benchmark-abap-cleaner.md](benchmark-abap-cleaner.md) (`Compare.layoutProfile()`). Peak memory of the ABAP Cleaner runs: {} MB (default), {} MB (corresponding and layout rules), {} MB (corresponding rules).\n",
            ratio(&p["default"]["per_file_ms"]["p50"], &o_file["p50"]),
            ratio(&p["fix-layout"]["per_file_ms"]["p50"], &o_file["p50"]),
            ratio(&p["fix"]["per_file_ms"]["p50"], &o_file["p50"]),
            ids.len(),
            ids.join(", "),
            a["layout_rules"].as_array().map_or(0, Vec::len),
            f(&p["default"]["peak_rss_mb"]),
            f(&p["fix-layout"]["peak_rss_mb"]),
            f(&p["fix"]["peak_rss_mb"]),
        ));
    }
    s.push('\n');
    s
}
