//! `fix-oracle`: the CI proof of the rewrite rules (ADR 0001, "How a rewrite
//! is proven", item 2) on every ABAP file of the corpus.
//!
//! `origami_core::fix` runs with each registered rule alone and with all of
//! them together. A run fails on W005 (the checker discarded an edit), X001
//! or X002, and when a second run over its output still rewrites or changes
//! anything (F.8). The files are spread over one thread per core.
//!
//! The input and every rewritten output then go to the pinned abaplint
//! (tools/abaplint-oracle, two node processes in all). Their statements are
//! compared per statement group (F.6), comment lines left out: a statement
//! abaplint parses in the input must have the same statement type in the
//! output, in particular it must not become `Unknown`. When every statement
//! of the input stays one statement, they are compared one by one. When a
//! rule removes or splits statements (engine stage E2), abaplint's
//! statements are assigned to origami's by where they start, and each
//! group is judged on its own: a removed statement only with a type its
//! rule may remove, a split one pairwise when abaplint counts as many
//! statements in the output as in the input, else only with types its rule
//! may split it into. A statement that gets added statements (E2b) is
//! judged by the types its rule may make of it, and a removed `EndIf` by
//! the rules that re-close `IF` blocks; a group that starts with an `If`
//! and ends with an `EndIf` must be one block in abaplint's structure (a
//! group abaplint builds no structure for is counted as unverified). A
//! file in which abaplint finds no statement (an object type it does not
//! know) is skipped and counted.

use crate::corpus::{files, manifest};
use crate::oracle::{Lexed, Statement, created_pragmas, lex_all, same_code};
use crate::{parallel, root, threads};
use origami_core::{AbapRelease, Code, FixRule, Fixed, LanguageHint, Options, fix};
use origami_syntax::SourceText;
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
    /// Per run: the rules of its rewrites, and the output when it rewrote,
    /// with its statement groups when it removed or split statements.
    rewritten: Vec<Output>,
}

/// A run that rewrote: its name, the rules of its rewrites, its output and
/// its statement groups when it removed or split statements.
type Output = (&'static str, Vec<&'static str>, Vec<u8>, Option<Groups>);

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
            let groups = groups(&bytes, &out, rules_of(runs, run));
            c.rewritten.push((run, rules, out, groups));
        }
    }
    c
}

/// The changes of statement type the proof allows, because the "After" of
/// the rule makes them (docs/REWRITES.md), and only in a run with that rule
/// (or `all`): abaplint reads an assignment as `Move`, so the statement that
/// ABAP-FIX-005 (`ADD`, `SUBTRACT`, `MULTIPLY`, `DIVIDE`), ABAP-FIX-010
/// (`CreateObject`), ABAP-FIX-013 (the `Call` with `RECEIVING`), ABAP-FIX-014
/// (`Describe`), ABAP-FIX-040 (`Condense`) and ABAP-FIX-041 (`Translate`)
/// write as an assignment becomes a `Move`. The rules ABAP-FIX-006, 011, 012,
/// 015 and 042 keep the type: `Move`, `Raise`, `Call`, `Data`, `Constant`,
/// `Type`, and for 042 the `Move` or `Call` the statement was. ABAP-FIX-045
/// writes a `ReadTable` as an `Assign`.
fn becomes_assignment(run: &str, from: &str, to: &str) -> bool {
    if from == "ReadTable" {
        return to == "Assign" && (run == "ABAP-FIX-045" || run == "all");
    }
    let rule = match from {
        "Add" | "Subtract" | "Multiply" | "Divide" => "ABAP-FIX-005",
        "CreateObject" => "ABAP-FIX-010",
        "Call" => "ABAP-FIX-013",
        "Describe" => "ABAP-FIX-014",
        "Condense" => "ABAP-FIX-040",
        "Translate" => "ABAP-FIX-041",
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
    let mut outputs: Vec<(usize, &str, String, Option<Groups>)> = Vec::new();
    for ((_, out_name, path), c) in todo.iter().zip(checked) {
        problems.extend(c.problems);
        if c.rewritten.is_empty() {
            continue;
        }
        inputs.push(path.to_string_lossy().into_owned());
        for (run, rules, out, groups) in c.rewritten {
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
                groups,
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
    let mut allowed = Allowed::new();
    let mut unverified = 0;
    for (i, b) in before.iter().enumerate() {
        let x = code_statements(b);
        let name = &inputs[i];
        if x.is_empty() {
            eprintln!("skip {name}: abaplint finds no statement");
            skipped += 1;
            continue;
        }
        for ((_, run, _, groups), a) in outputs.iter().zip(&after).filter(|((at, ..), _)| *at == i)
        {
            compared += 1;
            let y = code_statements(a);
            let mut judge = Judge {
                name,
                run,
                problems: &mut problems,
                allowed: &mut allowed,
                ifs: &a.ifs,
                unverified: &mut unverified,
            };
            match groups {
                Some(g) => judge.groups(g, &x, &y),
                None if x.len() != y.len() => judge.problems.push(format!(
                    "{name} [{run}]: abaplint reads {} statements in the input, {} in the output",
                    x.len(),
                    y.len()
                )),
                None => {
                    for (x, y) in x.iter().zip(&y) {
                        judge.pair(x, y);
                    }
                }
            }
            judge.comments(b, a);
        }
    }
    for p in &problems {
        eprintln!("FAIL {p}");
    }
    let per_rule: Vec<String> = count.iter().map(|(k, v)| format!("{k} {v}")).collect();
    let mut changes: Vec<String> = allowed
        .iter()
        .map(|((run, from, to), n)| format!("{run} {from} to {to} {n}"))
        .collect();
    if unverified > 0 {
        changes.push(format!(
            "{unverified} groups of If to EndIf abaplint built no structure for"
        ));
    }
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
    // The warning rules, when any is registered.
    problems.extend(crate::fix_oracle_warn::run()?);
    // The CDS rules (E4), when any is registered.
    problems.extend(crate::fix_oracle_cds::run()?);
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!("{} fix-oracle problem(s)", problems.len()))
    }
}

/// The changes of statement type the proof allowed, by run, input type and
/// output type, with their number.
type Allowed = BTreeMap<(String, String, String), usize>;

/// The statement types abaplint may read in a statement that a rule removes
/// (a group of no statement, F.6), by rule; the rules that remove
/// statements (engine stage E2) add theirs. ABAP-FIX-022 removes lone
/// periods (abaplint's `Empty`) and empty chains (`:,.`, which abaplint reads
/// as `Unknown`), ABAP-FIX-023 the visibility sections and ABAP-FIX-024 a
/// whole `CLEAR`.
const REMOVED: &[(&str, &[&str])] = &[
    ("ABAP-FIX-022", &["Empty", "Unknown"]),
    ("ABAP-FIX-023", &["Public", "Protected", "Private"]),
    ("ABAP-FIX-024", &["Clear"]),
];

/// The statement types abaplint may read in the output of a statement that
/// a rule splits, when abaplint counts more or fewer statements there than
/// in the input statement, by rule and the type of the input statement;
/// the rules that split statements (engine stage E2) add theirs. abaplint
/// counts the elements of a chain as statements already, so ABAP-FIX-004,
/// 005 and 025 need no entry; ABAP-FIX-026 turns the one `Move` of `a = b =
/// c.` into several, and ABAP-FIX-024 takes elements out of the chain of
/// `Clear`s.
const SPLIT: &[(&str, &str, &[&str])] = &[
    ("ABAP-FIX-024", "Clear", &["Clear"]),
    ("ABAP-FIX-026", "Move", &["Move"]),
];

/// The rules that change how many statements abaplint counts in a statement
/// without changing origami's count (F.6): ABAP-FIX-024 removes elements of a
/// chain; ABAP-FIX-029 changes the type of a statement (`Exit` to `Return`),
/// which `ADDED` judges. A run with one of them is judged per statement group.
const CHANGES_COUNT: &[&str] = &["ABAP-FIX-024", "ABAP-FIX-029"];

/// The groups of a statement that gets added statements (E2b), by rule:
/// the statement type of the input statement and those of its group, in
/// order, as docs/REWRITES.md lists them for ABAP-FIX-027 to 031 (for
/// example `("ABAP-FIX-027", "Check", &["If", "Continue", "EndIf"])`). The
/// rules that add statements add theirs.
const ADDED: &[(&str, &str, &[&str])] = &[
    ("ABAP-FIX-027", "Check", &["If", "Continue", "EndIf"]),
    ("ABAP-FIX-028", "Check", &["If", "Return", "EndIf"]),
    ("ABAP-FIX-029", "Exit", &["Return"]),
    ("ABAP-FIX-030", "If", &["If", "Continue", "EndIf"]),
    ("ABAP-FIX-031", "If", &["If", "Return", "EndIf"]),
];

/// The rules that re-close an `IF` block (E2b): the `EndIf` they remove, a
/// group of no statement, is allowed; the group of its `If` is judged by
/// `ADDED`, where abaplint must pair the `If` with the `EndIf` added to it.
const RECLOSING: &[&str] = &["ABAP-FIX-030", "ABAP-FIX-031"];

/// The rules that change only comments (E3): in their run, the output has
/// the tokens of the input, comments left out (and so the statement types,
/// compared one by one).
const COMMENTS_ONLY: &[&str] = &["ABAP-FIX-032", "ABAP-FIX-033", "ABAP-FIX-039"];

/// The rules that change only the letter case of words (ABAP-FIX-038): in
/// their run, the output has the tokens of the input, compared without
/// regard to case except literals and string templates, comments left out
/// (and so the statement types, compared one by one).
const CASE_ONLY: &[&str] = &["ABAP-FIX-038"];

/// The rules that create pragmas for pseudo comments (E3): in their run, the
/// output has the tokens of the input and new pragmas, each directly in
/// front of the `.` or `,` that a `"#EC` comment followed, and as many
/// `"#EC` comments fewer.
const CREATED_PRAGMAS: &[&str] = &["ABAP-FIX-034"];

fn of_run(run: &str, rule: &str) -> bool {
    run == rule || run == "all"
}

fn removable(run: &str, kind: &str) -> bool {
    REMOVED
        .iter()
        .any(|(rule, kinds)| (run == *rule || run == "all") && kinds.contains(&kind))
}

fn splits_into(run: &str, from: &str, to: &str) -> bool {
    SPLIT
        .iter()
        .any(|(rule, f, kinds)| (run == *rule || run == "all") && *f == from && kinds.contains(&to))
}

/// The statement groups of a run that removed or split statements (F.6):
/// for each statement of the input the number of statements of the output
/// it became, and where the statements of the input and of the output
/// start, as abaplint counts (line and column from 1, the column in
/// characters).
struct Groups {
    sizes: Vec<usize>,
    input: Vec<(u32, u32)>,
    output: Vec<(u32, u32)>,
}

/// The rules of the run named `run`.
fn rules_of<'a>(runs: &'a [(&'static str, Vec<FixRule>)], run: &str) -> &'a [FixRule] {
    runs.iter()
        .find(|(r, _)| *r == run)
        .map_or(&[][..], |(_, rules)| rules.as_slice())
}

/// The groups of `rules` on `input`, whose formatted output is `output`;
/// `None` when every statement stays one statement. The formatter keeps
/// the statements of the rewritten source (F.10).
fn groups(input: &[u8], output: &[u8], rules: &[FixRule]) -> Option<Groups> {
    let src = SourceText::decode(input).ok()?;
    let sizes = origami_fix::rewrite(src.text(), rules, RELEASE).groups;
    if sizes.iter().all(|&n| n == 1) && !rules.iter().any(|r| CHANGES_COUNT.contains(&r.id)) {
        return None;
    }
    Some(Groups {
        sizes,
        input: starts(input)?,
        output: starts(output)?,
    })
}

/// Where each statement of `bytes` starts, as abaplint counts.
fn starts(bytes: &[u8]) -> Option<Vec<(u32, u32)>> {
    let src = SourceText::decode(bytes).ok()?;
    let step = origami_fix::Step::new(src.text().to_string()).ok()?;
    let text = step.text.as_str();
    let (mut line, mut line_start, mut at) = (1, 0, 0);
    let mut out = Vec::with_capacity(step.statements.len());
    for s in &step.statements {
        let offset = step.tokens()[s.start].start as usize;
        for (k, b) in text[at..offset].bytes().enumerate() {
            if b == b'\n' {
                line += 1;
                line_start = at + k + 1;
            }
        }
        at = offset;
        out.push((line, 1 + text[line_start..offset].chars().count() as u32));
    }
    Some(out)
}

/// abaplint's statements by the statement of origami that holds their start:
/// the last one that starts in front of it or there.
fn assign<'a>(starts: &[(u32, u32)], statements: &[&'a Statement]) -> Vec<Vec<&'a Statement>> {
    let mut by = vec![Vec::new(); starts.len()];
    for &s in statements {
        let k = starts.partition_point(|&p| p <= (s.row, s.col));
        if let Some(v) = by.get_mut(k.saturating_sub(1)) {
            v.push(s);
        }
    }
    by
}

/// Judges abaplint's statements of one output of one file.
struct Judge<'a> {
    name: &'a str,
    run: &'a str,
    problems: &'a mut Vec<String>,
    allowed: &'a mut Allowed,
    /// abaplint's `IF` blocks of the output: where the `If` and its `EndIf`
    /// start.
    ifs: &'a [[u32; 4]],
    /// The groups of `If` to `EndIf` abaplint built no structure for.
    unverified: &'a mut usize,
}

impl Judge<'_> {
    fn allow(&mut self, from: &str, to: &str) {
        *self
            .allowed
            .entry((self.run.to_string(), from.to_string(), to.to_string()))
            .or_default() += 1;
    }

    /// A group of a statement that got added statements, or a removed
    /// `EndIf` of a re-closed block (E2b), judged by `ADDED` and
    /// `RECLOSING`; `false` for any other group.
    fn added(&mut self, x: &[&Statement], y: &[&Statement]) -> bool {
        self.added_by(x, y, ADDED, RECLOSING)
    }

    /// `added` with the lists `added` and `reclosing`.
    fn added_by(
        &mut self,
        x: &[&Statement],
        y: &[&Statement],
        added: &[(&str, &str, &[&str])],
        reclosing: &[&str],
    ) -> bool {
        let (name, run) = (self.name, self.run);
        let [x] = x else { return false };
        if y.is_empty() && x.kind == "EndIf" && reclosing.iter().any(|r| of_run(run, r)) {
            self.allow("EndIf", "nothing");
            return true;
        }
        let kinds: Vec<&str> = y.iter().map(|s| s.kind.as_str()).collect();
        if !added
            .iter()
            .any(|(rule, from, to)| of_run(run, rule) && *from == x.kind && *to == kinds.as_slice())
        {
            return false;
        }
        self.allow(&x.kind, &kinds.join(" "));
        // The block the group opens closes in it, also in abaplint.
        if let (Some(first), Some(last)) = (y.first(), y.last())
            && first.kind == "If"
            && last.kind == "EndIf"
        {
            match self.ifs.iter().find(|p| (p[0], p[1]) == (first.row, first.col)) {
                Some(p) if (p[2], p[3]) == (last.row, last.col) => {}
                Some(_) => self.problems.push(format!(
                    "{name} [{run}]: abaplint pairs the If at output line {} with an EndIf outside its group",
                    first.row
                )),
                None => *self.unverified += 1,
            }
        }
        true
    }

    /// The tokens of a run of a comment rule (E3): `COMMENTS_ONLY` and
    /// `CREATED_PRAGMAS`; and of a rule that changes letter case only
    /// (`CASE_ONLY`).
    fn comments(&mut self, input: &Lexed, output: &Lexed) {
        let (name, run) = (self.name, self.run);
        if COMMENTS_ONLY.contains(&run) && !same_code(input, output) {
            self.problems.push(format!(
                "{name} [{run}]: a rule that changes only comments changed the tokens"
            ));
        }
        if CASE_ONLY.contains(&run) && !same_code(input, output) {
            self.problems.push(format!(
                "{name} [{run}]: a rule that changes only letter case changed more than the letter case of words"
            ));
        }
        if CREATED_PRAGMAS.contains(&run) {
            match created_pragmas(input, output) {
                Ok(n) => {
                    for _ in 0..n {
                        self.allow("PseudoComment", "Pragma");
                    }
                }
                Err(e) => self.problems.push(format!("{name} [{run}]: {e}")),
            }
        }
    }

    /// A statement of the input and the one it became.
    fn pair(&mut self, x: &Statement, y: &Statement) {
        let (name, run) = (self.name, self.run);
        if x.kind != y.kind && becomes_assignment(run, &x.kind, &y.kind) {
            self.allow(&x.kind, &y.kind);
        } else if x.kind != y.kind && x.kind != "Unknown" {
            self.problems.push(format!(
                "{name} [{run}]: abaplint reads the statement at input line {} as {}, at output line {} as {}",
                x.row, x.kind, y.row, y.kind
            ));
        }
    }

    /// Each statement group on its own: `x` and `y` are abaplint's
    /// statements of the input and the output.
    fn groups(&mut self, g: &Groups, x: &[&Statement], y: &[&Statement]) {
        let (name, run) = (self.name, self.run);
        let (xs, ys) = (assign(&g.input, x), assign(&g.output, y));
        if xs.len() != g.sizes.len() || ys.len() != g.sizes.iter().sum::<usize>() {
            self.problems.push(format!(
                "{name} [{run}]: the statement groups do not fit the statements"
            ));
            return;
        }
        let mut at = 0;
        for (x, &n) in xs.iter().zip(&g.sizes) {
            let y: Vec<&Statement> = ys[at..at + n].iter().flatten().copied().collect();
            at += n;
            if self.added(x, &y) {
                continue;
            }
            if n == 0 {
                for x in x {
                    if removable(run, &x.kind) {
                        self.allow(&x.kind, "nothing");
                    } else {
                        self.problems.push(format!(
                            "{name} [{run}]: abaplint reads the removed statement at input line {} as {}",
                            x.row, x.kind
                        ));
                    }
                }
            } else if x.len() == y.len() {
                for (x, y) in x.iter().zip(&y) {
                    self.pair(x, y);
                }
            } else {
                for y in &y {
                    match x.iter().find(|x| splits_into(run, &x.kind, &y.kind)) {
                        Some(x) => self.allow(&x.kind, &y.kind),
                        None => self.problems.push(format!(
                            "{name} [{run}]: abaplint reads {} statements of {} at input line {}, and one of its split as {} at output line {}",
                            x.len(),
                            x.first().map_or("none", |x| x.kind.as_str()),
                            x.first().map_or(0, |x| x.row),
                            y.kind,
                            y.row
                        )),
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Allowed, Groups, Judge, assign, starts};
    use crate::oracle::Statement;

    fn st(kind: &str, row: u32, col: u32) -> Statement {
        Statement {
            kind: kind.into(),
            row,
            col,
        }
    }

    #[test]
    fn statements_start_where_abaplint_counts() {
        let s = starts("x = 1. y = 2.\r\nä = 1. DATA: a,\n  b.\n".as_bytes()).unwrap();
        assert_eq!(s, [(1, 1), (1, 8), (2, 1), (2, 8)]);
        // abaplint's chain elements start at the chain's first token.
        let x = [st("Move", 1, 8), st("Data", 2, 8), st("Data", 2, 8)];
        let refs: Vec<&Statement> = x.iter().collect();
        let by = assign(&s, &refs);
        assert_eq!(by.iter().map(Vec::len).collect::<Vec<_>>(), [0, 1, 0, 2]);
    }

    fn judged(sizes: &[usize], x: &[Statement], y: &[Statement]) -> Vec<String> {
        // One origami statement where abaplint's statements start (those of
        // a chain at the same place).
        let at = |l: &[Statement]| {
            let mut at: Vec<(u32, u32)> = l.iter().map(|s| (s.row, s.col)).collect();
            at.dedup();
            at
        };
        let g = Groups {
            sizes: sizes.to_vec(),
            input: at(x),
            output: at(y),
        };
        let (mut problems, mut allowed, mut unverified) = (Vec::new(), Allowed::new(), 0);
        let mut judge = Judge {
            name: "f",
            run: "ABAP-FIX-999",
            problems: &mut problems,
            allowed: &mut allowed,
            ifs: &[],
            unverified: &mut unverified,
        };
        let (x, y): (Vec<&Statement>, Vec<&Statement>) = (x.iter().collect(), y.iter().collect());
        judge.groups(&g, &x, &y);
        problems
    }

    #[test]
    fn added_statements_are_judged_by_their_rules_lists() {
        let added: &[(&str, &str, &[&str])] =
            &[("ABAP-FIX-999", "Check", &["If", "Return", "EndIf"])];
        let reclosing = &["ABAP-FIX-999"];
        let judge = |x: &[Statement], y: &[Statement], ifs: &[[u32; 4]]| {
            let (mut problems, mut allowed, mut unverified) = (Vec::new(), Allowed::new(), 0);
            let mut judge = Judge {
                name: "f",
                run: "all",
                problems: &mut problems,
                allowed: &mut allowed,
                ifs,
                unverified: &mut unverified,
            };
            let (x, y): (Vec<&Statement>, Vec<&Statement>) =
                (x.iter().collect(), y.iter().collect());
            let taken = judge.added_by(&x, &y, added, reclosing);
            (taken, problems, unverified)
        };
        let check = [st("Check", 2, 3)];
        let group = [st("If", 2, 3), st("Return", 3, 5), st("EndIf", 4, 3)];
        // abaplint pairs the If with the EndIf of its group.
        assert_eq!(judge(&check, &group, &[[2, 3, 4, 3]]), (true, vec![], 0));
        // With another EndIf.
        let (taken, problems, _) = judge(&check, &group, &[[2, 3, 9, 3]]);
        assert!(taken && problems.len() == 1, "{problems:?}");
        // Without a structure: unverified.
        assert_eq!(judge(&check, &group, &[]), (true, vec![], 1));
        // Another group is not taken; a removed EndIf of a re-closing rule
        // is.
        assert!(!judge(&check, &group[..2], &[]).0);
        assert!(judge(&[st("EndIf", 5, 1)], &[], &[]).0);
        assert!(!judge(&[st("Endloop", 5, 1)], &[], &[]).0);
    }

    #[test]
    fn groups_are_judged_on_their_own() {
        // A statement that stays: compared as before.
        assert!(
            judged(
                &[1, 1],
                &[st("Data", 1, 1), st("Move", 2, 1)],
                &[st("Data", 1, 1), st("Move", 2, 1)]
            )
            .is_empty()
        );
        let p = judged(
            &[1, 1],
            &[st("Data", 1, 1), st("Move", 2, 1)],
            &[st("Data", 1, 1), st("Unknown", 2, 1)],
        );
        assert_eq!(p.len(), 1, "{p:?}");
        // A removed statement: only with a type its rule may remove.
        let p = judged(
            &[0, 1],
            &[st("Public", 1, 1), st("Move", 2, 1)],
            &[st("Move", 1, 1)],
        );
        assert!(
            p[0].contains("removed statement at input line 1 as Public"),
            "{p:?}"
        );
        // A split that abaplint counts alike, pairwise.
        let y = [st("Data", 1, 1), st("Data", 1, 15), st("Move", 2, 1)];
        let x = [st("Data", 1, 1), st("Data", 1, 1), st("Move", 2, 1)];
        assert!(judged(&[2, 1], &x, &y).is_empty());
        // A split that abaplint counts otherwise: only with the types its
        // rule may split into.
        let y = [st("Move", 1, 1), st("Move", 1, 8)];
        let p = judged(&[2], &[st("Move", 1, 1)], &y);
        assert_eq!(p.len(), 2, "{p:?}");
    }

    #[test]
    fn the_lists_of_the_rules_that_remove_and_split() {
        use super::{removable, splits_into};
        // ABAP-FIX-022 to 024 remove what their "After" removes, in a run of
        // their own and with the others
        for run in ["ABAP-FIX-022", "all"] {
            assert!(
                removable(run, "Empty") && removable(run, "Unknown"),
                "{run}"
            );
        }
        assert!(removable("ABAP-FIX-023", "Public"));
        assert!(removable("ABAP-FIX-023", "Protected"));
        assert!(removable("ABAP-FIX-023", "Private"));
        assert!(removable("ABAP-FIX-024", "Clear"));
        assert!(removable("all", "Clear"));
        // and nothing else
        assert!(!removable("ABAP-FIX-022", "Move"));
        assert!(!removable("ABAP-FIX-023", "Clear"));
        assert!(!removable("ABAP-FIX-024", "Public"));
        assert!(!removable("ABAP-FIX-025", "Data"));
        assert!(!removable("ABAP-FIX-026", "Move"));
        // ABAP-FIX-026 makes `Move`s of a `Move`, ABAP-FIX-024 leaves fewer
        // `Clear`s of a chain
        assert!(splits_into("ABAP-FIX-026", "Move", "Move"));
        assert!(splits_into("all", "Clear", "Clear"));
        assert!(!splits_into("ABAP-FIX-026", "Move", "Data"));
        assert!(!splits_into("ABAP-FIX-025", "Data", "Data"));
        assert!(!splits_into("ABAP-FIX-024", "Move", "Move"));
    }
}
