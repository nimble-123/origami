//! The CDS part of `fix-oracle` (docs/REWRITES.md, "CDS-FIX-001: ABAP
//! Cleaner side", and "CDS sources (E4)"): each registered CDS rule runs,
//! alone and with the others, on every DDLS and DDLX file of the corpus.
//! A run fails on W005, X001 or X002, and when a second run still rewrites
//! or changes anything (F.8). abaplint's CDS parser then reads input and
//! output (a failure on the output is a problem) and flattens its
//! annotation nodes into the ordered leaves (introducer, path, value
//! tokens), which must be equal: a second implementation of the model
//! check, apart from origami's reader. With no CDS rule registered, it
//! does nothing and prints nothing.

use crate::corpus::{files, manifest};
use crate::oracle::{CdsLeaf, lex_all};
use crate::root;
use origami_core::{CdsFixRule, Code, LanguageHint, Options, fix_with};
use std::path::PathBuf;

/// The CDS rules and their runs: each alone, and all together.
fn runs() -> Vec<(&'static str, Vec<CdsFixRule>)> {
    let all: Vec<CdsFixRule> = origami_fix::cds::rule_ids()
        .filter_map(origami_fix::cds::rule)
        .collect();
    if all.is_empty() {
        return Vec::new();
    }
    let mut runs: Vec<(&'static str, Vec<CdsFixRule>)> =
        all.iter().map(|r| (r.id, vec![*r])).collect();
    runs.push(("all", all));
    runs
}

/// What differs between the leaves abaplint reads in the input and in the
/// output of one run; `None` when they are equal.
pub(crate) fn leaves_differ(
    input: Option<&[CdsLeaf]>,
    output: Option<&[CdsLeaf]>,
) -> Option<String> {
    match (input, output) {
        (_, None) => Some("abaplint's CDS parser fails on the output".into()),
        (None, Some(_)) => None, // the input is no file abaplint reads
        (Some(a), Some(b)) if a.len() != b.len() => Some(format!(
            "abaplint reads {} annotation leaves in the input, {} in the output",
            a.len(),
            b.len()
        )),
        (Some(a), Some(b)) => a.iter().zip(b).position(|(x, y)| x != y).map(|k| {
            format!(
                "leaf {k} differs: {:?} in the input, {:?} in the output",
                a[k], b[k]
            )
        }),
    }
}

/// The CDS problems of `fix-oracle`; prints its own line when a CDS rule
/// is registered.
pub(crate) fn run() -> Result<Vec<String>, String> {
    let runs = runs();
    if runs.is_empty() {
        return Ok(Vec::new());
    }
    let m = manifest()?;
    let tmp = root().join("target/fix-oracle/cds");
    let _ = std::fs::remove_dir_all(&tmp);
    let opts = Options::default();
    let mut problems = Vec::new();
    let (mut inputs, mut outputs): (Vec<String>, Vec<(usize, &str, String)>) = (vec![], vec![]);
    let mut count = 0;
    for r in &m.repo {
        for (rel, path) in files(r) {
            if !(rel.ends_with(".asddls") || rel.ends_with(".asddlxs")) {
                continue;
            }
            let name = format!("{}/{rel}", r.name);
            let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
            let hint = LanguageHint::Path(path.to_string_lossy().into_owned());
            let mut wrote = false;
            for (run, rules) in &runs {
                let f = fix_with(&bytes, &hint, &opts, &[], rules, None);
                let bad = |d: &[origami_core::Reported]| {
                    d.iter()
                        .find(|d| matches!(d.code, Code::W005 | Code::X001 | Code::X002))
                        .map(|d| {
                            format!(
                                "{} at line {}: {}",
                                d.code.as_str(),
                                d.range.start.line,
                                d.message
                            )
                        })
                };
                if let Some(p) = bad(&f.result.diagnostics) {
                    problems.push(format!("{name} [{run}]: {p}"));
                    continue;
                }
                let Some(out) = f.result.output else { continue };
                if f.rewrites.is_empty() {
                    continue;
                }
                count += f.rewrites.len();
                let again = fix_with(&out, &hint, &opts, &[], rules, None);
                if !again.rewrites.is_empty() || again.result.output.as_deref() != Some(&out[..]) {
                    problems.push(format!("{name} [{run}]: not idempotent (F.8)"));
                }
                if !wrote {
                    inputs.push(path.to_string_lossy().into_owned());
                    wrote = true;
                }
                let dir = tmp.join(run);
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let file_name = PathBuf::from(&rel)
                    .file_name()
                    .map_or_else(String::new, |f| f.to_string_lossy().into_owned());
                let out_path = dir.join(format!("{}__{}__{file_name}", r.name, inputs.len()));
                std::fs::write(&out_path, out).map_err(|e| e.to_string())?;
                outputs.push((
                    inputs.len() - 1,
                    run,
                    out_path.to_string_lossy().into_owned(),
                ));
            }
        }
    }
    let mut paths = inputs.clone();
    paths.extend(outputs.iter().map(|o| o.2.clone()));
    let mut lexed = if paths.is_empty() {
        Vec::new()
    } else {
        lex_all(&paths)?
    };
    let after = lexed.split_off(inputs.len().min(lexed.len()));
    for ((i, run, _), a) in outputs.iter().zip(&after) {
        let b = &lexed[*i];
        if let Some(p) = leaves_differ(b.cds.as_deref(), a.cds.as_deref()) {
            problems.push(format!("{} [{run}]: {p}", inputs[*i]));
        }
    }
    println!(
        "fix-oracle cds: {} runs; rewrites {count}; abaplint compared {} files ({} outputs); {} problems",
        runs.len(),
        inputs.len(),
        outputs.len(),
        problems.len()
    );
    Ok(problems)
}

#[cfg(test)]
mod tests {
    use super::leaves_differ;
    use crate::oracle::CdsLeaf;

    fn leaf(intro: &str, path: &[&str], value: &[&str]) -> CdsLeaf {
        (
            intro.into(),
            path.iter().map(|s| s.to_string()).collect(),
            value.iter().map(|s| s.to_string()).collect(),
        )
    }

    #[test]
    fn the_leaves_must_be_equal() {
        let a = vec![
            leaf("@", &["A", "b", "c"], &["1"]),
            leaf("@", &["A", "b", "d"], &[]),
        ];
        assert_eq!(leaves_differ(Some(&a), Some(&a)), None);
        let reordered = vec![a[1].clone(), a[0].clone()];
        assert!(leaves_differ(Some(&a), Some(&reordered)).is_some());
        let other = vec![leaf("@<", &["A", "b", "c"], &["1"]), a[1].clone()];
        assert!(leaves_differ(Some(&a), Some(&other)).is_some());
        assert!(leaves_differ(Some(&a), Some(&a[..1])).is_some());
        // A failure on the output.
        assert!(leaves_differ(Some(&a), None).is_some());
    }
}
