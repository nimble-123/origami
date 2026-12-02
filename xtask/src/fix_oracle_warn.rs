//! The warning rules of `fix-oracle` (docs/REWRITES.md, "Warnings without a
//! change", "In CI (proof 2)"): each warning rule runs alone, and all of
//! them with all rewrite rules, on every ABAP file of the corpus. A run
//! fails when
//!
//! * a run reports W005, X001 or X002 (W005 is a finding its check
//!   withdrew),
//! * the output with a warning rule alone is not byte for byte what
//!   `format` writes, or the output with all rules not that with all rules
//!   but the warning rules (a warning rule changes nothing),
//! * a second run over the output gives other findings (by rule and name),
//! * abaplint does not confirm a finding. It parses the output, which is the
//!   rewritten source formatted (F.10; output token k is token k of the
//!   rewritten source). The finding's procedure, a `MethodImplementation`,
//!   `Form` or `FunctionModule` up to its end statement, must hold no
//!   statement of the types `Unknown`, `MacroCall`, `MacroContent`,
//!   `Include`, `Define`, `ExecSQL`, `NativeSQL`, `TestSeam`,
//!   `TestInjection`, `EnhancementPoint`, `EnhancementSection` or
//!   `Enhancement` and no token of the type `WParenLeft` (and no `ParenLeft`
//!   behind `->` or `=>`), and no token of it may mention the name, apart
//!   from the tokens of the declaration (ABAP-FIX-044). That reads the claim
//!   of a finding with another lexer and parser, and with code that does not
//!   share the rule's or the check's lists. One exception: a procedure with
//!   an `Unknown` statement (abaplint cannot parse a statement that origami
//!   recognises) cannot be confirmed or refuted by abaplint. Its findings
//!   count as "unparsed", not as problems; the token test above, and the
//!   rest of the list, still hold for them. A finding in a procedure with a
//!   statement of another hiding type is still a problem.
//!
//! With no warning rule registered, it does nothing and prints nothing.

use crate::corpus::{files, manifest};
use crate::oracle::{Lexed, Statement, Tok, lex_all};
use crate::{parallel, root, threads};
use origami_core::{
    CdsFixRule, Code, FixRule, FixSet, FixWarningRule, Fixed, LanguageHint, Options, fix_set,
    format,
};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

use crate::fix_oracle::{RELEASE, all_rules};

/// The statement types that hide a use of a name from a reader of the
/// tokens.
const HIDING: &[&str] = &[
    "Unknown",
    "MacroCall",
    "MacroContent",
    "Include",
    "Define",
    "ExecSQL",
    "NativeSQL",
    "TestSeam",
    "TestInjection",
    "EnhancementPoint",
    "EnhancementSection",
    "Enhancement",
];

/// One finding as `fix` locates it in the output.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Found {
    rule: &'static str,
    name: String,
    /// The method of ABAP-FIX-043.
    method: Option<String>,
    line: u32,
    column: u32,
}

/// The finding of the note of `--review`: ``ABAP-FIX-043: parameter IV_ID is
/// never used in method GET`` or ``ABAP-FIX-044: variable LV_X is never
/// used``.
fn found(f: &origami_core::Finding) -> Result<Found, String> {
    let note = f.note.as_str();
    let (name, method) = if f.rule == "ABAP-FIX-043" {
        let after = note
            .split_once(": parameter ")
            .ok_or_else(|| format!("unexpected note {note:?}"))?
            .1;
        let (name, rest) = after
            .split_once(' ')
            .ok_or_else(|| format!("unexpected note {note:?}"))?;
        let method = rest
            .rsplit_once(" in method ")
            .ok_or_else(|| format!("unexpected note {note:?}"))?
            .1;
        (name, Some(method.to_string()))
    } else {
        let before = note
            .split_once(" is never used")
            .ok_or_else(|| format!("unexpected note {note:?}"))?
            .0;
        let name = before
            .rsplit(' ')
            .next()
            .ok_or_else(|| format!("unexpected note {note:?}"))?;
        (name, None)
    };
    Ok(Found {
        rule: f.rule,
        name: name.to_string(),
        method,
        line: f.at.line,
        column: f.at.column,
    })
}

/// What the runs over one file found.
#[derive(Default)]
struct Checked {
    problems: Vec<String>,
    /// The runs whose outputs abaplint reads: name, output, findings.
    outputs: Vec<(String, Vec<u8>, Vec<Found>)>,
    /// Findings by run.
    count: BTreeMap<String, usize>,
}

fn problem(f: &Fixed) -> Option<String> {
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

/// The findings of a run by rule and name, sorted.
fn names(f: &Fixed) -> Vec<(&'static str, String)> {
    let mut v: Vec<_> = f
        .findings
        .iter()
        .filter_map(|x| found(x).ok().map(|x| (x.rule, x.name)))
        .collect();
    v.sort();
    v
}

/// A run: its name, its warning rules, its rewrite rules and the output it
/// must have.
type Run<'a> = (String, Vec<FixWarningRule>, &'a [FixRule], Option<Vec<u8>>);

fn check(name: &str, path: &PathBuf, warnings: &[FixWarningRule], rewrites: &[FixRule]) -> Checked {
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
    let plain = format(&bytes, &hint, &opts).output;
    let no_cds: &[CdsFixRule] = &[];
    // each warning rule alone, then all of them with all rewrite rules
    let mut runs: Vec<Run> = warnings
        .iter()
        .map(|w| (w.id.to_string(), vec![*w], &[][..], plain.clone()))
        .collect();
    let without = fix_set(
        &bytes,
        &hint,
        &opts,
        &FixSet {
            rules: rewrites,
            cds: no_cds,
            warnings: &[],
            release: RELEASE,
        },
    );
    runs.push((
        "all".into(),
        warnings.to_vec(),
        rewrites,
        without.result.output,
    ));
    for (run, ws, rules, expected) in runs {
        let set = FixSet {
            rules,
            cds: no_cds,
            warnings: &ws,
            release: RELEASE,
        };
        let f = fix_set(&bytes, &hint, &opts, &set);
        if let Some(p) = problem(&f) {
            c.problems.push(format!("{name} [{run}]: {p}"));
            continue;
        }
        if f.result.output != expected {
            c.problems.push(format!(
                "{name} [{run}]: the output is not what {} writes (a warning rule changes nothing)",
                if run == "all" {
                    "the rewrite rules alone"
                } else {
                    "format"
                }
            ));
        }
        let Some(out) = f.result.output.clone() else {
            continue;
        };
        if f.findings.is_empty() {
            continue;
        }
        // the second run over the output: the same findings
        let again = fix_set(&out, &hint, &opts, &set);
        if let Some(p) = problem(&again) {
            c.problems.push(format!("{name} [{run}]: second run: {p}"));
        } else if names(&again) != names(&f) {
            c.problems.push(format!(
                "{name} [{run}]: a second run gives other findings (F.8): {:?} then {:?}",
                names(&f),
                names(&again)
            ));
        }
        let mut list = Vec::new();
        for x in &f.findings {
            match found(x) {
                Ok(x) => {
                    *c.count.entry(format!("{run}/{}", x.rule)).or_default() += 1;
                    list.push(x);
                }
                Err(e) => c.problems.push(format!("{name} [{run}]: {e}")),
            }
        }
        c.outputs.push((run, out, list));
    }
    c
}

/// `cargo xtask fix-oracle warnings`: only this part.
pub(crate) fn alone() -> Result<(), String> {
    let problems = run()?;
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!("{} fix-oracle problem(s)", problems.len()))
    }
}

pub(crate) fn run() -> Result<Vec<String>, String> {
    let start = Instant::now();
    let warnings: Vec<FixWarningRule> = origami_fix::warning_rule_ids()
        .filter_map(origami_fix::warning_rule)
        .collect();
    if warnings.is_empty() {
        return Ok(Vec::new());
    }
    let rewrites = all_rules();
    let m = manifest()?;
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
    let checked = parallel(&todo, |(name, _, path)| {
        check(name, path, &warnings, &rewrites)
    });
    let tmp = root().join("target/fix-oracle/warnings");
    let _ = std::fs::remove_dir_all(&tmp);
    let mut problems = Vec::new();
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    let mut paths: Vec<String> = Vec::new();
    let mut verify: Vec<(String, String, Vec<Found>)> = Vec::new();
    for ((name, out_name, _), c) in todo.iter().zip(checked) {
        problems.extend(c.problems);
        for (k, v) in c.count {
            *count.entry(k).or_default() += v;
        }
        for (run, out, list) in c.outputs {
            let dir = tmp.join(&run);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let out_path = dir.join(out_name);
            std::fs::write(&out_path, out).map_err(|e| e.to_string())?;
            paths.push(out_path.to_string_lossy().into_owned());
            verify.push((name.clone(), run, list));
        }
    }
    let share = paths.len().div_ceil(threads()).max(1);
    let mut lexed = Vec::new();
    for l in parallel(&paths.chunks(share).collect::<Vec<_>>(), |c| lex_all(c)) {
        lexed.extend(l?);
    }
    if lexed.len() != paths.len() {
        return Err("abaplint oracle returned a wrong number of results".into());
    }
    let (mut confirmed, mut skipped) = (0, 0);
    // the unparsed findings by file: how many, and the lines of the first
    // `Unknown` statement of each
    let mut unparsed: BTreeMap<&str, (usize, Vec<u32>)> = BTreeMap::new();
    for ((name, run, list), l) in verify.iter().zip(&lexed) {
        if l.statements.iter().all(|s| s.kind == "Comment") {
            eprintln!("skip {name} [{run}]: abaplint finds no statement");
            skipped += list.len();
            continue;
        }
        for f in list {
            match confirm(l, f) {
                Ok(Verdict::Confirmed) => confirmed += 1,
                Ok(Verdict::Unparsed(row)) => {
                    let e = unparsed.entry(name.as_str()).or_default();
                    e.0 += 1;
                    if !e.1.contains(&row) {
                        e.1.push(row);
                    }
                }
                Err(e) => problems.push(format!(
                    "{name} [{run}]: abaplint does not confirm {} `{}` at line {}: {e}",
                    f.rule, f.name, f.line
                )),
            }
        }
    }
    for p in &problems {
        eprintln!("FAIL {p}");
    }
    for (name, (n, rows)) in &unparsed {
        eprintln!(
            "unparsed {name}: {n} finding(s), abaplint: Unknown statement at line(s) {rows:?}"
        );
    }
    let unparsed_total: usize = unparsed.values().map(|v| v.0).sum();
    let per_run: Vec<String> = count.iter().map(|(k, v)| format!("{k} {v}")).collect();
    println!(
        "fix-oracle warnings: {} files, {} warning rules alone and with all rules; findings: {}; abaplint confirmed {confirmed}, unparsed {unparsed_total} in {} files, skipped {skipped}; {} problems ({:.0?})",
        todo.len(),
        warnings.len(),
        per_run.join(", "),
        unparsed.len(),
        problems.len(),
        start.elapsed()
    );
    Ok(problems)
}

// abaplint's side -------------------------------------------------------

fn at(t: &Tok) -> (u32, u32) {
    (t.row, t.col)
}

fn start(s: &Statement) -> (u32, u32) {
    (s.row, s.col)
}

/// The words of `text` bounded by anything but a letter, a digit or `_`:
/// whether `name` stands in `text` as such, in any letter case.
fn mentions(text: &str, name: &str) -> bool {
    let (t, n) = (text.as_bytes(), name.as_bytes());
    let boundary = |b: u8| !(b.is_ascii_alphanumeric() || b == b'_');
    !n.is_empty()
        && t.windows(n.len()).enumerate().any(|(i, w)| {
            w.eq_ignore_ascii_case(n)
                && (i == 0 || boundary(t[i - 1]))
                && t.get(i + n.len()).is_none_or(|&b| boundary(b))
        })
}

/// The token of the finding in abaplint's tokens: on its line, with its
/// text (a `!` and the letter case aside), the nearest to its column.
fn locate(l: &Lexed, f: &Found) -> Result<usize, String> {
    l.tokens
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            t.row == f.line
                && !matches!(t.kind.as_str(), "Comment" | "Pragma")
                && t.text.trim_start_matches('!').eq_ignore_ascii_case(&f.name)
        })
        .min_by_key(|(_, t)| t.col.abs_diff(f.column))
        .map(|(i, _)| i)
        .ok_or_else(|| {
            format!(
                "no token `{}` at line {} in abaplint's tokens",
                f.name, f.line
            )
        })
}

/// The procedures of abaplint's statements as ranges of statement indices,
/// `(first, last)`: a `MethodImplementation`, `Form` or `FunctionModule` up
/// to its end statement.
fn procedures(l: &Lexed) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut open: Option<(usize, &str)> = None;
    for (i, s) in l.statements.iter().enumerate() {
        match s.kind.as_str() {
            "MethodImplementation" => open = Some((i, "EndMethod")),
            "Form" => open = Some((i, "EndForm")),
            "FunctionModule" => open = Some((i, "EndFunction")),
            k => {
                if let Some((first, end)) = open
                    && k == end
                {
                    out.push((first, i));
                    open = None;
                }
            }
        }
    }
    out
}

/// The range of tokens of the statements `first` to `last`: from the start
/// of the first up to the start of the statement behind the last.
fn token_range(l: &Lexed, first: usize, last: usize) -> std::ops::Range<usize> {
    let from = start(&l.statements[first]);
    let to = l.statements.get(last + 1).map(start);
    let a = l.tokens.partition_point(|t| at(t) < from);
    let b = to.map_or(l.tokens.len(), |to| {
        l.tokens.partition_point(|t| at(t) < to)
    });
    a..b
}

/// The second token of the statement `i` (its name), in lower case.
fn second_token(l: &Lexed, i: usize) -> Option<String> {
    let r = token_range(l, i, i);
    l.tokens[r]
        .iter()
        .filter(|t| !matches!(t.kind.as_str(), "Comment" | "Pragma"))
        .nth(1)
        .map(|t| t.text.to_ascii_lowercase())
}

/// The procedure the finding is about: for ABAP-FIX-044 the one that holds
/// its token, for ABAP-FIX-043 the implementation of the method that the
/// class definition holding its token declares.
fn procedure(l: &Lexed, f: &Found, token: usize) -> Result<(usize, usize), String> {
    let p = at(&l.tokens[token]);
    let procs = procedures(l);
    if f.method.is_none() {
        let from = |first: usize| start(&l.statements[first]);
        return procs
            .into_iter()
            .find(|&(first, last)| {
                let end = l.statements.get(last + 1).map(start);
                from(first) <= p && end.is_none_or(|e| p < e)
            })
            .ok_or_else(|| "its token lies in no procedure of abaplint's".to_string());
    }
    let method = f.method.as_deref().unwrap_or_default().to_ascii_lowercase();
    // the class definition in front of the token
    let def = (0..l.statements.len())
        .rev()
        .filter(|&i| start(&l.statements[i]) <= p)
        .find(|&i| l.statements[i].kind == "ClassDefinition")
        .ok_or("its token lies in no class definition of abaplint's")?;
    let class = second_token(l, def).ok_or("the class definition has no name")?;
    // its implementation, and the method in it
    let imp = (0..l.statements.len())
        .find(|&i| {
            l.statements[i].kind == "ClassImplementation"
                && second_token(l, i).as_deref() == Some(class.as_str())
        })
        .ok_or("abaplint finds no implementation of the class")?;
    let end = (imp..l.statements.len())
        .find(|&i| l.statements[i].kind == "EndClass")
        .unwrap_or(l.statements.len());
    procs
        .into_iter()
        .find(|&(first, _)| {
            first > imp
                && first < end
                && l.statements[first].kind == "MethodImplementation"
                && second_token(l, first).as_deref() == Some(method.as_str())
        })
        .ok_or_else(|| "abaplint finds no implementation of the method".to_string())
}

/// The tokens of the declaration of the name at token `t`: the element up
/// to its comma or period, a `BEGIN OF` group up to the end of its `END OF`
/// and then to its comma or period.
fn declaration(l: &Lexed, t: usize) -> std::ops::Range<usize> {
    let text = |i: usize| l.tokens.get(i).map_or("", |t| t.text.as_str());
    let is = |i: usize, w: &str| text(i).eq_ignore_ascii_case(w);
    let mut i = t + 1;
    if t >= 2 && is(t - 1, "OF") && is(t - 2, "BEGIN") {
        let mut depth = 1;
        while i < l.tokens.len() && depth > 0 {
            if is(i, "BEGIN") && is(i + 1, "OF") {
                depth += 1;
            } else if is(i, "END") && is(i + 1, "OF") {
                depth -= 1;
            }
            i += 1;
        }
        // the name of the `END OF`
        i += 2;
    }
    while i < l.tokens.len() && !matches!(text(i), "," | ".") {
        i += 1;
    }
    t..(i + 1).min(l.tokens.len())
}

/// What abaplint's reading says of a finding that it does not contradict.
#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    /// abaplint parses the procedure and the token test holds.
    Confirmed,
    /// The procedure holds an `Unknown` statement, at this line, so abaplint
    /// cannot judge; the token test holds.
    Unparsed(u32),
}

/// Whether abaplint's reading confirms the finding.
fn confirm(l: &Lexed, f: &Found) -> Result<Verdict, String> {
    let token = locate(l, f)?;
    let (first, last) = procedure(l, f, token)?;
    let mut unparsed = None;
    for s in l.statements[first..=last]
        .iter()
        .filter(|s| HIDING.contains(&s.kind.as_str()))
    {
        if s.kind == "Unknown" {
            unparsed.get_or_insert(s.row);
        } else {
            return Err(format!(
                "its procedure holds a statement of type {} at line {}",
                s.kind, s.row
            ));
        }
    }
    let range = token_range(l, first, last);
    let skip = if f.method.is_none() {
        declaration(l, token)
    } else {
        0..0
    };
    let mut before: Option<&Tok> = None;
    for i in range {
        let t = &l.tokens[i];
        if matches!(t.kind.as_str(), "Comment" | "Pragma") {
            continue;
        }
        if t.kind == "WParenLeft"
            || (t.kind == "ParenLeft"
                && before.is_some_and(|b| matches!(b.text.as_str(), "->" | "=>")))
        {
            return Err(format!(
                "its procedure holds a dynamic specification at line {}",
                t.row
            ));
        }
        before = Some(t);
        if !skip.contains(&i) && mentions(&t.text, &f.name) {
            return Err(format!(
                "a token of its procedure mentions the name at line {}: {:?}",
                t.row, t.text
            ));
        }
    }
    Ok(unparsed.map_or(Verdict::Confirmed, Verdict::Unparsed))
}
