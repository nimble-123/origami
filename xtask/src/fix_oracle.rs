//! `fix-oracle`: the CI proof of the rewrite rules (ADR 0001, "How a rewrite
//! is proven", item 2) on every ABAP file of the corpus.
//!
//! `origami_core::fix` runs with each registered rule alone and with all of
//! them together. A run fails on W005 (the checker discarded an edit), X001
//! or X002, and when a second run over its output still rewrites or changes
//! anything (F.8). The files are spread over one thread per core.
//!
//! The input and every rewritten output then go to the pinned abaplint
//! (tools/abaplint-oracle, two node processes in all). A rewrite keeps the
//! statements (F.6), so they are compared one by one, comment lines left
//! out: a statement abaplint parses in the input must have the same
//! statement type in the output, in particular it must not become
//! `Unknown`. A file in which abaplint finds no statement (an object type it
//! does not know) is skipped and counted.

use crate::corpus::{files, manifest};
use crate::oracle::{Lexed, Statement, lex_all};
use crate::{parallel, root, threads};
use origami_core::{AbapRelease, Code, FixRule, Fixed, LanguageHint, Options, fix};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

/// The `abap_release` the corpus runs use: the newest release ABAP
/// Cleaner's release list names, so that every rule runs, as with ABAP
/// Cleaner's default "Latest".
pub(crate) const RELEASE: Option<AbapRelease> = Some(AbapRelease::new(7, 58));

/// Every registered rule, in the order of their IDs.
pub(crate) fn all_rules() -> Vec<FixRule> {
    origami_fix::rule_ids()
        .filter_map(origami_fix::rule)
        .collect()
}

/// A problem a run reports: W005, X001 or X002.
fn reported(f: &Fixed) -> Option<String> {
    f.result
        .diagnostics
        .iter()
        .find(|d| matches!(d.code, Code::W005 | Code::X001 | Code::X002))
        .map(|d| {
            format!(
                "{} at line {}: {}",
                d.code.as_str(),
                d.range.start.line,
                d.message
            )
        })
}

/// What the runs over one file found.
#[derive(Default)]
struct Checked {
    problems: Vec<String>,
    /// Per run: the rules of its rewrites, and the output when it rewrote.
    rewritten: Vec<(&'static str, Vec<&'static str>, Vec<u8>)>,
}

fn check(name: &str, path: &PathBuf, runs: &[(&'static str, Vec<FixRule>)]) -> Checked {
    let mut c = Checked::default();
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            c.problems.push(format!("{name}: {e}"));
            return c;
        }
    };
    let hint = LanguageHint::Path(path.to_string_lossy().into_owned());
    let opts = Options::default();
    for (run, rules) in runs {
        let f = fix(&bytes, &hint, &opts, rules, RELEASE);
        if let Some(p) = reported(&f) {
            c.problems.push(format!("{name} [{run}]: {p}"));
            continue;
        }
        let Some(out) = f.result.output else {
            continue;
        };
        let again = fix(&out, &hint, &opts, rules, RELEASE);
        if let Some(p) = reported(&again) {
            c.problems.push(format!("{name} [{run}]: second run: {p}"));
        } else if let Some(w) = again.rewrites.first() {
            c.problems.push(format!(
                "{name} [{run}]: not idempotent (F.8): the second run rewrites {} place(s), the first at output line {} ({})",
                again.rewrites.len(),
                w.at.line,
                w.rule
            ));
        } else if again.result.output.as_deref() != Some(&out[..]) {
            c.problems.push(format!(
                "{name} [{run}]: not idempotent (F.8): the second run changes the output"
            ));
        }
        if !f.rewrites.is_empty() {
            let rules = f.rewrites.iter().map(|w| w.rule).collect();
            c.rewritten.push((run, rules, out));
        }
    }
    c
}

/// The changes of statement type the proof allows, because the "After" of
/// the rule makes them (docs/REWRITES.md), and only in a run with that rule
/// (or `all`): abaplint reads an assignment as `Move`, so the statement that
/// ABAP-FIX-005 (`ADD`, `SUBTRACT`, `MULTIPLY`, `DIVIDE`), ABAP-FIX-010
/// (`CreateObject`), ABAP-FIX-013 (the `Call` with `RECEIVING`) and
/// ABAP-FIX-014 (`Describe`) write as an assignment becomes a `Move`. The
/// rules ABAP-FIX-006, 011, 012 and 015 keep the type: `Move`, `Raise`,
/// `Call` and `Data`, `Constant`, `Type`.
fn becomes_assignment(run: &str, from: &str, to: &str) -> bool {
    let rule = match from {
        "Add" | "Subtract" | "Multiply" | "Divide" => "ABAP-FIX-005",
        "CreateObject" => "ABAP-FIX-010",
        "Call" => "ABAP-FIX-013",
        "Describe" => "ABAP-FIX-014",
        _ => return false,
    };
    to == "Move" && (run == rule || run == "all")
}

/// abaplint's statements without comment lines and empty statements, which
/// the formatter may move (a period in front of comments, ABAP-SPACE-001).
fn code_statements(l: &Lexed) -> Vec<&Statement> {
    l.statements
        .iter()
        .filter(|s| !matches!(s.kind.as_str(), "Comment" | "Empty"))
        .collect()
}

pub fn run() -> Result<(), String> {
    let start = Instant::now();
    let m = manifest()?;
    let mut runs: Vec<(&'static str, Vec<FixRule>)> =
        all_rules().into_iter().map(|r| (r.id, vec![r])).collect();
    runs.push(("all", all_rules()));
    let mut todo: Vec<(String, String, PathBuf)> = Vec::new();
    for r in &m.repo {
        for (rel, path) in files(r) {
            if rel.ends_with(".abap") {
                let out_name = format!("{}__{}", r.name, rel.replace('/', "__"));
                todo.push((format!("{}/{rel}", r.name), out_name, path));
            }
        }
    }
    if todo.is_empty() {
        return Err("no ABAP corpus files (run `cargo xtask corpus fetch`)".into());
    }
    let checked = parallel(&todo, |(name, _, path)| check(name, path, &runs));

    let tmp = root().join("target/fix-oracle");
    let _ = std::fs::remove_dir_all(&tmp);
    for (run, _) in &runs {
        std::fs::create_dir_all(tmp.join(run)).map_err(|e| e.to_string())?;
    }
    let mut problems = Vec::new();
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    // abaplint's inputs: each rewritten file once; its outputs with the
    // index of their input and the run they come from.
    let mut inputs: Vec<String> = Vec::new();
    let mut outputs: Vec<(usize, &str, String)> = Vec::new();
    for ((_, out_name, path), c) in todo.iter().zip(checked) {
        problems.extend(c.problems);
        if c.rewritten.is_empty() {
            continue;
        }
        inputs.push(path.to_string_lossy().into_owned());
        for (run, rules, out) in c.rewritten {
            for rule in rules {
                *count
                    .entry(if run == "all" { "all" } else { rule })
                    .or_default() += 1;
            }
            let out_path = tmp.join(run).join(out_name);
            std::fs::write(&out_path, out).map_err(|e| e.to_string())?;
            outputs.push((
                inputs.len() - 1,
                run,
                out_path.to_string_lossy().into_owned(),
            ));
        }
    }
    let rewritten_in = start.elapsed();

    // One node process per core, each with a share of the files.
    let mut paths = inputs.clone();
    paths.extend(outputs.iter().map(|o| o.2.clone()));
    let share = paths.len().div_ceil(threads()).max(1);
    let mut lexed = Vec::new();
    for l in parallel(&paths.chunks(share).collect::<Vec<_>>(), |c| lex_all(c)) {
        lexed.extend(l?);
    }
    if lexed.len() != paths.len() {
        return Err("abaplint oracle returned a wrong number of results".into());
    }
    let after = lexed.split_off(inputs.len());
    let before = lexed;
    let mut skipped = 0;
    let mut compared = 0;
    // the allowed changes of statement type, by run and type
    let mut allowed: BTreeMap<(String, String, String), usize> = BTreeMap::new();
    for (i, b) in before.iter().enumerate() {
        let x = code_statements(b);
        let name = &inputs[i];
        if x.is_empty() {
            eprintln!("skip {name}: abaplint finds no statement");
            skipped += 1;
            continue;
        }
        for ((_, run, _), a) in outputs.iter().zip(&after).filter(|((at, ..), _)| *at == i) {
            compared += 1;
            let y = code_statements(a);
            if x.len() != y.len() {
                problems.push(format!(
                    "{name} [{run}]: abaplint reads {} statements in the input, {} in the output",
                    x.len(),
                    y.len()
                ));
                continue;
            }
            for (x, y) in x.iter().zip(&y) {
                if x.kind != y.kind && becomes_assignment(run, &x.kind, &y.kind) {
                    *allowed
                        .entry((run.to_string(), x.kind.clone(), y.kind.clone()))
                        .or_default() += 1;
                } else if x.kind != y.kind && x.kind != "Unknown" {
                    problems.push(format!(
                        "{name} [{run}]: abaplint reads the statement at input line {} as {}, at output line {} as {}",
                        x.row, x.kind, y.row, y.kind
                    ));
                }
            }
        }
    }
    for p in &problems {
        eprintln!("FAIL {p}");
    }
    let per_rule: Vec<String> = count.iter().map(|(k, v)| format!("{k} {v}")).collect();
    let changes: Vec<String> = allowed
        .iter()
        .map(|((run, from, to), n)| format!("{run} {from} to {to} {n}"))
        .collect();
    println!(
        "fix-oracle: {} files, {} runs each; rewrites: {}; abaplint compared {} files ({compared} outputs), skipped {skipped}; allowed changes of statement type: {}; {} problems ({:.0?}, abaplint {:.0?})",
        todo.len(),
        runs.len(),
        per_rule.join(", "),
        inputs.len() - skipped,
        changes.join(", "),
        problems.len(),
        start.elapsed(),
        start.elapsed() - rewritten_in
    );
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!("{} fix-oracle problem(s)", problems.len()))
    }
}
