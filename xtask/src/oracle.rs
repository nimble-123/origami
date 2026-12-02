//! `oracle`: runs the pinned abaplint lexer (tools/abaplint-oracle) on the
//! input and the output of every ABAP corpus file and compares the token
//! sequences: type plus text, with words compared case-insensitively outside
//! strings, templates and comments. This catches lexer bugs that origami's own
//! self-check would share.
//!
//! Both sides are brought into one form for the two changes the self-check
//! allows (docs/INVARIANTS.md, section 3): a period or comma that follows
//! comments stands in front of them (ABAP-SPACE-001), an ABAP Doc tag
//! line has one blank after the tag and one before `|` (ABAP-DOC-001), and
//! a `"` comment that continues with a letter or digit has one space after
//! the `"` (ABAP-COMMENT-003).

use crate::corpus::{files, manifest};
use crate::root;
use origami_core::{LanguageHint, Options, format};
use serde::Deserialize;
use std::io::Write;
use std::process::{Command, Stdio};

#[derive(Deserialize)]
pub(crate) struct Lexed {
    path: String,
    pub tokens: Vec<Tok>,
    /// abaplint's statements in source order (used by `fix-oracle`).
    pub statements: Vec<Statement>,
    /// abaplint's `IF` blocks: where the `If` and its `EndIf` start, line
    /// and column (used by `fix-oracle`).
    #[serde(default)]
    pub ifs: Vec<[u32; 4]>,
    /// For a DDLS or DDLX file, the leaves of its annotations as abaplint's
    /// CDS parser reads them; `None` when it fails (used by `fix-oracle`).
    #[serde(default)]
    pub cds: Option<Vec<CdsLeaf>>,
}

/// One leaf of an annotation: introducer, path, value tokens.
pub(crate) type CdsLeaf = (String, Vec<String>, Vec<String>);

#[derive(Deserialize)]
pub(crate) struct Statement {
    /// abaplint's statement class; `Unknown` when it cannot parse it.
    #[serde(rename = "type")]
    pub kind: String,
    pub row: u32,
    /// The column of its first token, from 1, in characters.
    #[serde(default)]
    pub col: u32,
}

#[derive(Deserialize, PartialEq)]
pub(crate) struct Tok {
    #[serde(rename = "type")]
    pub kind: String,
    pub text: String,
    /// Where the token starts, from 1, the column in characters (used by
    /// `fix-oracle` for the warning rules).
    #[serde(default)]
    pub row: u32,
    #[serde(default)]
    pub col: u32,
}

fn normalize(t: &Tok) -> (String, String) {
    let literal = matches!(
        t.kind.as_str(),
        "String"
            | "StringTemplate"
            | "StringTemplateBegin"
            | "StringTemplateMiddle"
            | "StringTemplateEnd"
            | "Comment"
    );
    let text = if t.kind == "Comment" {
        abap_doc_line(&t.text)
            .or_else(|| spaced_comment(&t.text))
            .unwrap_or_else(|| t.text.clone())
    } else if literal {
        t.text.clone()
    } else {
        t.text.to_ascii_uppercase()
    };
    (t.kind.clone(), text)
}

/// ABAP-COMMENT-003: `"text` as `" text`; `None` for other comments.
fn spaced_comment(s: &str) -> Option<String> {
    let rest = s.strip_prefix('"')?;
    rest.chars()
        .next()
        .filter(|c| c.is_alphanumeric())
        .map(|_| format!("\" {rest}"))
}

/// `"! @parameter name | text` (or `@raising`, `@exception`) with one blank
/// after the tag and one before `|`; `None` for any other comment.
fn abap_doc_line(s: &str) -> Option<String> {
    let blank = |c: char| c == ' ' || c == '\t';
    let rest = s.strip_prefix("\"!")?.trim_start_matches(blank);
    let tag = ["@parameter", "@raising", "@exception"]
        .into_iter()
        .find(|t| {
            rest.get(..t.len())
                .is_some_and(|r| r.eq_ignore_ascii_case(t))
        })?;
    let head = &s[..s.len() - rest.len() + tag.len()];
    let after = &rest[tag.len()..];
    let name_part = after.trim_start_matches(blank);
    if name_part.len() == after.len() {
        return None;
    }
    let end = name_part.find(|c: char| blank(c) || c == '|')?;
    let bar = name_part[end..].trim_start_matches(blank);
    if end == 0 || !bar.starts_with('|') {
        return None;
    }
    Some(format!("{head} {} {bar}", &name_part[..end]))
}

/// The normalized tokens, with every period and comma moved in front of the
/// comments directly before it.
fn canonical(tokens: &[Tok]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::with_capacity(tokens.len());
    for t in tokens {
        let tok = normalize(t);
        if tok.0 == "Punctuation" && matches!(tok.1.as_str(), "." | ",") {
            let at = out.len() - out.iter().rev().take_while(|c| c.0 == "Comment").count();
            out.insert(at, tok);
        } else {
            out.push(tok);
        }
    }
    out
}

pub(crate) fn lex_all(paths: &[String]) -> Result<Vec<Lexed>, String> {
    let script = root().join("tools/abaplint-oracle/lex.mjs");
    let mut child = Command::new("node")
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start node: {e}"))?;
    {
        let mut stdin = child.stdin.take().unwrap();
        for p in paths {
            writeln!(stdin, "{p}").map_err(|e| e.to_string())?;
        }
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(
            "abaplint oracle failed (did you run `npm ci` in tools/abaplint-oracle?)".into(),
        );
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).map_err(|e| e.to_string()))
        .collect()
}

pub fn run() -> Result<(), String> {
    let m = manifest()?;
    let tmp = root().join("target/oracle");
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let opts = Options::default();
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    for r in &m.repo {
        for (rel, path) in files(r) {
            if !rel.ends_with(".abap") {
                continue;
            }
            let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
            let res = format(
                &bytes,
                &LanguageHint::Path(path.to_string_lossy().into_owned()),
                &opts,
            );
            let Some(out) = res.output else { continue };
            let out_path = tmp.join(format!("{}__{}", r.name, rel.replace('/', "__")));
            std::fs::write(&out_path, out).map_err(|e| e.to_string())?;
            inputs.push(path.to_string_lossy().into_owned());
            outputs.push(out_path.to_string_lossy().into_owned());
        }
    }
    if inputs.is_empty() {
        return Err("no ABAP corpus files to compare (run `cargo xtask corpus fetch`)".into());
    }
    let a = lex_all(&inputs)?;
    let b = lex_all(&outputs)?;
    for (side, lexed) in [("inputs", &a), ("outputs", &b)] {
        if lexed.len() != inputs.len() {
            return Err(format!(
                "abaplint oracle returned {} results for {} {side}",
                lexed.len(),
                inputs.len()
            ));
        }
    }
    let mut mismatches = 0;
    for (x, y) in a.iter().zip(b.iter()) {
        let xa = canonical(&x.tokens);
        let yb = canonical(&y.tokens);
        if xa != yb {
            mismatches += 1;
            eprintln!("MISMATCH {} vs {}", x.path, y.path);
        }
    }
    println!(
        "oracle: {} files compared, {mismatches} mismatches",
        a.len()
    );
    if mismatches > 0 {
        Err(format!("{mismatches} oracle mismatch(es)"))
    } else {
        Ok(())
    }
}

/// The tokens of `l` without comments, normalized as for the comparison.
fn code(l: &Lexed) -> Vec<(String, String)> {
    l.tokens
        .iter()
        .filter(|t| t.kind != "Comment")
        .map(normalize)
        .collect()
}

/// The `"#EC` comments of `l` (in any letter case).
fn pseudo_comments(l: &Lexed) -> usize {
    l.tokens
        .iter()
        .filter(|t| t.kind == "Comment" && t.text.to_ascii_uppercase().starts_with("\"#EC"))
        .count()
}

/// `fix-oracle` for a rule that changes only comments (E3): the output has
/// the tokens of the input, comments left out.
pub(crate) fn same_code(input: &Lexed, output: &Lexed) -> bool {
    code(input) == code(output)
}

/// `fix-oracle` for a rule that creates pragmas for pseudo comments (E3):
/// the output has the tokens of the input, comments left out, and new
/// `Pragma` tokens, each directly in front of a `.` or `,` that a `"#EC`
/// comment followed in the input; and the input has as many more `"#EC`
/// comments. The number of new pragmas, or what differs.
pub(crate) fn created_pragmas(input: &Lexed, output: &Lexed) -> Result<usize, String> {
    // The input's tokens without comments, each `.` or `,` marked when a
    // pseudo comment follows it.
    let mut xs: Vec<((String, String), bool)> = Vec::new();
    for t in &input.tokens {
        if t.kind == "Comment" {
            if t.text.to_ascii_uppercase().starts_with("\"#EC")
                && let Some(last) = xs.last_mut()
            {
                last.1 = matches!(last.0.1.as_str(), "." | ",");
            }
            continue;
        }
        xs.push((normalize(t), false));
    }
    let ys = code(output);
    let (mut i, mut j, mut made) = (0, 0, 0);
    while j < ys.len() {
        let x = xs.get(i);
        if x.is_some_and(|x| x.0 == ys[j]) {
            (i, j) = (i + 1, j + 1);
        } else if ys[j].0 == "Pragma" && x.is_some_and(|x| x.1 && ys.get(j + 1) == Some(&x.0)) {
            (made, j) = (made + 1, j + 1);
        } else {
            return Err(format!(
                "token {j} of the output, `{}`, is not the input's",
                ys[j].1
            ));
        }
    }
    if i != xs.len() {
        return Err("the output ends before the input".into());
    }
    if pseudo_comments(input) != pseudo_comments(output) + made {
        return Err(format!(
            "{made} pragmas, but not as many pseudo comments fewer"
        ));
    }
    Ok(made)
}

#[cfg(test)]
mod comment_tests {
    use super::{Lexed, Tok, created_pragmas, same_code};

    fn lexed(tokens: &[(&str, &str)]) -> Lexed {
        Lexed {
            path: String::new(),
            tokens: tokens
                .iter()
                .map(|&(kind, text)| Tok {
                    kind: kind.into(),
                    text: text.into(),
                    row: 0,
                    col: 0,
                })
                .collect(),
            statements: Vec::new(),
            ifs: Vec::new(),
            cds: None,
        }
    }

    const ID: &str = "Identifier";
    const P: &str = "Punctuation";

    #[test]
    fn comments_only_keeps_the_tokens() {
        let a = lexed(&[("Comment", "* a"), (ID, "x"), (P, ".")]);
        let b = lexed(&[("Comment", "\" a"), (ID, "x"), (P, ".")]);
        assert!(same_code(&a, &b));
        let c = lexed(&[(ID, "y"), (P, ".")]);
        assert!(!same_code(&a, &c));
    }

    #[test]
    fn case_only_keeps_the_tokens_but_their_letter_case() {
        // `CASE_ONLY` of fix-oracle (ABAP-FIX-038): words may change case,
        // literals and string templates may not.
        let a = lexed(&[(ID, "ls_x-countryname"), (P, ".")]);
        let b = lexed(&[(ID, "ls_x-CountryName"), (P, ".")]);
        assert!(same_code(&a, &b));
        let c = lexed(&[(ID, "ls_x-CountryNames"), (P, ".")]);
        assert!(!same_code(&a, &c));
        let d = lexed(&[("String", "'countryname'"), (P, ".")]);
        let e = lexed(&[("String", "'CountryName'"), (P, ".")]);
        assert!(!same_code(&d, &e));
        let f = lexed(&[("StringTemplate", "|countryname|"), (P, ".")]);
        let g = lexed(&[("StringTemplate", "|CountryName|"), (P, ".")]);
        assert!(!same_code(&f, &g));
    }

    #[test]
    fn created_pragmas_stand_where_their_pseudo_comments_were() {
        let a = lexed(&[
            (ID, "a"),
            (P, ","),
            ("Comment", "\"#EC NEEDED"),
            (ID, "b"),
            (P, "."),
        ]);
        let b = lexed(&[
            (ID, "a"),
            ("Pragma", "##NEEDED"),
            (P, ","),
            (ID, "b"),
            (P, "."),
        ]);
        assert_eq!(created_pragmas(&a, &b), Ok(1));
        // In front of another token.
        let c = lexed(&[
            ("Pragma", "##NEEDED"),
            (ID, "a"),
            (P, ","),
            (ID, "b"),
            (P, "."),
        ]);
        assert!(created_pragmas(&a, &c).is_err());
        // The pseudo comment kept.
        let d = lexed(&[
            (ID, "a"),
            ("Pragma", "##NEEDED"),
            (P, ","),
            ("Comment", "\"#EC NEEDED"),
            (ID, "b"),
            (P, "."),
        ]);
        assert!(created_pragmas(&a, &d).is_err());
        // Nothing created.
        assert_eq!(created_pragmas(&a, &a), Ok(0));
    }
}
