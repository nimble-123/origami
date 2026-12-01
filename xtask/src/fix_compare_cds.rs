//! The comparison of CDS-FIX-001 with ABAP Cleaner, by scope (docs/REWRITES.md,
//! "CDS-FIX-001: ABAP Cleaner side"): the rule rewrites the annotations of a
//! scope, so the unit counted is a scope, the annotations in front of one
//! element or definition. ABAP Cleaner's `DDL_ANNO_NESTING` runs twice, with
//! its default options and with `SortOrder` "Keep as is (as far as nestings
//! allows)" (`DDL_ANNO_NESTING+KEEP` of `Compare rule`); origami's
//! `fix` with CDS-FIX-001 runs once.
//!
//! The scopes of the input and of the three outputs are read again from the
//! tokens, with a reader of their own that does not call the rule; neither
//! tool adds or removes a scope, so the k-th scope of one text is that of the
//! others. A scope counts as changed by a tool when its tokens, without
//! whitespace and comments, differ from the input's. A scope where the two
//! outputs differ is given one key of the specification, or "unexplained":
//!
//! * `file-kind`: a SRVD or DCL scope, which the rule does not take;
//! * `array-element`: the two outputs differ only inside the arrays;
//! * `sort`: the two outputs hold the same leaves in another order;
//! * `comment`: the scope holds a comment, and the difference is not one of
//!   the above.
//!
//! `blank-line` is layout, which whitespace-free texts do not see.

use crate::fix_compare::UNEXPLAINED;
use origami_core::detect::{FileKind, by_file_name};
use origami_core::{Language, LanguageHint, Options, fix_with};
use origami_fix::cds::CdsStep;
use origami_syntax::TokenIndex;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The keys of the differences, as the specification lists them.
const KEYS: &[&str] = &["sort", "array-element", "file-kind", "comment"];

/// ABAP Cleaner's rule with its default options, and with `SortOrder` kept.
const CLEANER_RULES: [(&str, &str, &str); 2] = [
    ("CDS-FIX-001", "DDL_ANNO_NESTING", "DDL_ANNO_NESTING"),
    (
        "CDS-FIX-001-keep",
        "DDL_ANNO_NESTING (SortOrder keep as is)",
        "DDL_ANNO_NESTING+KEEP",
    ),
];

/// One leaf of an annotation: the introducer, the path and the value.
type Leaf = (String, String, String);

/// The annotations in front of one element or definition.
#[derive(Debug, Clone)]
pub(crate) struct Scope {
    /// The line of the first token, from 1.
    pub(crate) line: usize,
    /// The source of the scope, comments included.
    pub(crate) shown: String,
    /// The tokens of the scope without whitespace and comments.
    pub(crate) text: String,
    /// A comment lies between its first and its last token.
    pub(crate) comment: bool,
    /// The leaves, arrays expanded into the leaves of their elements; None
    /// when the scope is no annotation this reader knows.
    flat: Option<Vec<Leaf>>,
    /// The tokens without whitespace and comments, each array as `[...]`.
    outer: String,
}

type Toks<'a> = Vec<(&'a str, bool)>;

fn is_word(s: &str) -> bool {
    s.chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_')
}

fn is_intro(s: &str) -> bool {
    s == "@" || s == "@<"
}

/// The index after the bracket that closes the one at `j`.
fn skip_balanced(t: &Toks, j: usize) -> usize {
    let mut depth = 0usize;
    for (k, (s, _)) in t.iter().enumerate().skip(j) {
        match *s {
            "{" | "[" | "(" => depth += 1,
            "}" | "]" | ")" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return k + 1;
                }
            }
            _ => {}
        }
    }
    t.len()
}

/// The index after the scalar value at `j`: a sign, one token, and the
/// tokens glued to it (an exponent, `#(` and its brackets).
fn scalar_end(t: &Toks, j: usize) -> usize {
    let n = t.len();
    if j >= n || matches!(t[j].0, "," | "}" | "]" | ")" | ";") || is_intro(t[j].0) {
        return j;
    }
    let mut k = j;
    if matches!(t[k].0, "-" | "+") && k + 1 < n && t[k + 1].1 {
        k += 1;
    }
    k += 1;
    while k < n && t[k].1 && !matches!(t[k].0, "," | "}" | "]" | ")" | ";" | "{" | "[") {
        if is_intro(t[k].0) {
            break;
        }
        k = if t[k].0 == "(" {
            skip_balanced(t, k)
        } else {
            k + 1
        };
    }
    k
}

/// The index after the annotation at `i` (an `@` or `@<`).
fn annotation_end(t: &Toks, i: usize) -> usize {
    let n = t.len();
    let mut j = i + 1;
    if j >= n || !t[j].1 || !is_word(t[j].0) {
        return j;
    }
    while j < n && t[j].1 && (t[j].0 == "." || is_word(t[j].0)) {
        j += 1;
    }
    if j < n && t[j].0 == ":" {
        j += 1;
        if j < n && matches!(t[j].0, "{" | "[") {
            return skip_balanced(t, j);
        }
        return scalar_end(t, j);
    }
    j
}

/// The leaves of the annotations in `t`, arrays expanded or kept whole.
struct Leaves<'a, 'b> {
    t: &'b Toks<'a>,
    p: usize,
    out: Vec<Leaf>,
    expand: bool,
}

impl Leaves<'_, '_> {
    fn at(&self) -> &str {
        self.t.get(self.p).map_or("", |t| t.0)
    }

    /// A name: words and dots.
    fn names(&mut self) -> Option<Vec<String>> {
        let mut path = vec![];
        loop {
            if !is_word(self.at()) {
                return None;
            }
            path.push(self.at().to_string());
            self.p += 1;
            if self.at() == "." {
                self.p += 1;
            } else {
                return Some(path);
            }
        }
    }

    fn leaf(&mut self, intro: &str, path: &[String], value: String) {
        self.out.push((intro.to_string(), path.join("."), value));
    }

    fn value(&mut self, intro: &str, path: &[String]) -> Option<()> {
        match self.at() {
            "{" => {
                self.p += 1;
                loop {
                    match self.at() {
                        "}" => {
                            self.p += 1;
                            return Some(());
                        }
                        "," => self.p += 1,
                        _ => {
                            let mut sub = path.to_vec();
                            sub.extend(self.names()?);
                            if self.at() == ":" {
                                self.p += 1;
                                self.value(intro, &sub)?;
                            } else {
                                self.leaf(intro, &sub, String::new());
                            }
                        }
                    }
                }
            }
            "[" if !self.expand => {
                let end = skip_balanced(self.t, self.p);
                self.leaf(intro, path, "[...]".to_string());
                self.p = end;
                Some(())
            }
            "[" => {
                self.p += 1;
                let mut k = 0;
                loop {
                    match self.at() {
                        "]" => {
                            self.p += 1;
                            return Some(());
                        }
                        "," => self.p += 1,
                        "" => return None,
                        _ => {
                            let mut sub = path.to_vec();
                            sub.push(format!("[{k}]"));
                            self.value(intro, &sub)?;
                            k += 1;
                        }
                    }
                }
            }
            _ => {
                let end = scalar_end(self.t, self.p);
                if end == self.p {
                    return None;
                }
                let text: String = self.t[self.p..end].iter().map(|t| t.0).collect();
                self.leaf(intro, path, text);
                self.p = end;
                Some(())
            }
        }
    }

    fn annotations(mut self) -> Option<Vec<Leaf>> {
        while self.p < self.t.len() {
            let intro = self.at().to_string();
            if !is_intro(&intro) {
                return None;
            }
            self.p += 1;
            let path = self.names()?;
            if self.at() == ":" {
                self.p += 1;
                self.value(&intro, &path)?;
            } else {
                self.leaf(&intro, &path, String::new());
            }
        }
        Some(self.out)
    }
}

/// The tokens of `t` with each array replaced by `[...]`.
fn outer(t: &Toks) -> String {
    let mut out = String::new();
    let mut k = 0;
    while k < t.len() {
        if t[k].0 == "[" {
            out.push_str("[...]");
            k = skip_balanced(t, k);
        } else {
            out.push_str(t[k].0);
            k += 1;
        }
    }
    out
}

fn leaves(t: &Toks, expand: bool) -> Option<Vec<Leaf>> {
    Leaves {
        t,
        p: 0,
        out: vec![],
        expand,
    }
    .annotations()
}

/// The scopes of one CDS source, in source order; None when it does not lex.
pub(crate) fn scopes(text: &str, lang: Language) -> Option<Vec<Scope>> {
    let step = CdsStep::new(text.to_string(), lang).ok()?;
    let toks: Toks = (0..step.tokens().len())
        .map(|i| {
            (
                step.token_text(TokenIndex(i as u32)),
                step.tokens()[i].glued,
            )
        })
        .collect();
    let comments: Vec<(u32, u32)> = step
        .stream
        .trivia
        .iter()
        .filter(|t| t.is_comment())
        .map(|t| (t.start, t.end))
        .collect();
    let n = toks.len();
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if !is_intro(toks[i].0) {
            i += 1;
            continue;
        }
        let first = i;
        while i < n && is_intro(toks[i].0) {
            i = annotation_end(&toks, i).max(i + 1);
        }
        let own: Toks = toks[first..i].to_vec();
        let start = step.tokens()[first].start;
        let end = step.tokens()[i - 1].end;
        out.push(Scope {
            line: text[..start as usize].matches('\n').count() + 1,
            shown: text[start as usize..end as usize].to_string(),
            text: own.iter().map(|t| t.0).collect(),
            comment: comments.iter().any(|&(s, e)| s >= start && e <= end),
            flat: leaves(&own, true),
            outer: outer(&own),
        });
    }
    Some(out)
}

fn same_multiset(a: &[Leaf], b: &[Leaf]) -> bool {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    a.sort();
    b.sort();
    a == b
}

/// The key of a difference between the outputs of origami and ABAP Cleaner
/// for one scope; None when the two are equal. A scope origami changes and
/// ABAP Cleaner leaves is never explained.
pub(crate) fn classify(
    lang: Language,
    input: &Scope,
    origami: &Scope,
    cleaner: &Scope,
) -> Option<&'static str> {
    if origami.text == cleaner.text {
        return None;
    }
    if cleaner.text == input.text {
        return Some(UNEXPLAINED);
    }
    if matches!(lang, Language::Srvd | Language::Dcl) && origami.text == input.text {
        return Some("file-kind");
    }
    if let (Some(fo), Some(fc)) = (&origami.flat, &cleaner.flat) {
        if origami.outer == cleaner.outer && fo == fc {
            return Some("array-element");
        }
        if fo != fc && same_multiset(fo, fc) {
            return Some("sort");
        }
    }
    if input.comment {
        return Some("comment");
    }
    Some(UNEXPLAINED)
}

/// A scope where the two outputs differ.
pub(crate) struct Diff {
    pub(crate) rule: &'static str,
    pub(crate) key: &'static str,
    pub(crate) file: String,
    pub(crate) line: usize,
    pub(crate) input: String,
    pub(crate) origami: String,
    pub(crate) cleaner: String,
}

#[derive(Default)]
struct FileResult {
    skipped: Option<&'static str>,
    cleaner_changed: bool,
    origami_changed: bool,
    identical: bool,
    diffs: Vec<Diff>,
    /// The scopes ABAP Cleaner changes, those origami changes, and those both
    /// change to the same text.
    units: (usize, usize, usize),
}

fn normalized(bytes: &[u8]) -> String {
    let s = String::from_utf8_lossy(bytes)
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    s.strip_prefix('\u{feff}').unwrap_or(&s).to_string()
}

fn compare(
    rule: &'static str,
    name: &str,
    path: &Path,
    lang: Language,
    cleaner: &Path,
    origami: &origami_core::CdsFixRule,
) -> FileResult {
    let mut r = FileResult::default();
    let bytes = std::fs::read(path).expect("corpus file");
    let hint = LanguageHint::Path(path.to_string_lossy().into_owned());
    let f = fix_with(&bytes, &hint, &Options::default(), &[], &[*origami], None);
    r.origami_changed = !f.rewrites.is_empty();
    let Some(out) = f.result.output else {
        r.skipped = Some("origami");
        return r;
    };
    let Ok(cleaned) = std::fs::read(cleaner) else {
        r.skipped = Some("ABAP Cleaner");
        return r;
    };
    let (Some(i), Some(o), Some(c)) = (
        scopes(&normalized(&bytes), lang),
        scopes(&normalized(&out), lang),
        scopes(&normalized(&cleaned), lang),
    ) else {
        r.skipped = Some("ABAP Cleaner");
        return r;
    };
    if i.len() != o.len() || i.len() != c.len() {
        r.diffs.push(Diff {
            rule,
            key: UNEXPLAINED,
            file: name.to_string(),
            line: 1,
            input: format!("{} scopes in the input", i.len()),
            origami: format!("{} scopes", o.len()),
            cleaner: format!("{} scopes", c.len()),
        });
        return r;
    }
    for k in 0..i.len() {
        let (si, so, sc) = (&i[k], &o[k], &c[k]);
        let (ci, oi) = (sc.text != si.text, so.text != si.text);
        r.units.0 += usize::from(ci);
        r.units.1 += usize::from(oi);
        r.units.2 += usize::from(ci && oi && so.text == sc.text);
        r.cleaner_changed |= ci;
        if let Some(key) = classify(lang, si, so, sc) {
            r.diffs.push(Diff {
                rule,
                key,
                file: name.to_string(),
                line: si.line,
                input: si.shown.clone(),
                origami: so.shown.clone(),
                cleaner: sc.shown.clone(),
            });
        }
    }
    r.identical = r.diffs.is_empty();
    r
}

/// The rows to add to the two files of `fix-compare`.
pub(crate) struct Output {
    pub(crate) files: usize,
    pub(crate) summary: String,
    pub(crate) listing: String,
    pub(crate) unexplained: usize,
}

fn cell(s: &str) -> String {
    s.trim()
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\\n")
        .replace('\t', " ")
}

/// ABAP Cleaner's rule over the DDLS, DDLX, DCL and SRVD files of the
/// corpus (BDEF it cannot parse), and the comparison with CDS-FIX-001.
pub(crate) fn run(work: &Path, cp: &str, corpus: &[(String, PathBuf)]) -> Result<Output, String> {
    let rule = origami_fix::cds::rule("CDS-FIX-001").ok_or("CDS-FIX-001 is not registered")?;
    let todo: Vec<(String, PathBuf, Language)> = corpus
        .iter()
        .filter_map(
            |(name, path)| match by_file_name(&name.to_ascii_lowercase()) {
                FileKind::Lang(
                    l @ (Language::Ddls | Language::Ddlx | Language::Dcl | Language::Srvd),
                ) => Some((name.clone(), path.clone(), l)),
                _ => None,
            },
        )
        .collect();
    if todo.is_empty() {
        return Ok(Output {
            files: 0,
            summary: String::new(),
            listing: String::new(),
            unexplained: 0,
        });
    }
    let dir = work.join("cds");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let list = dir.join("files.txt");
    let paths: Vec<String> = todo.iter().map(|t| t.1.display().to_string()).collect();
    std::fs::write(&list, paths.join("\n")).map_err(|e| e.to_string())?;
    eprintln!(
        "ABAP Cleaner: {} CDS files, DDL_ANNO_NESTING twice …",
        todo.len()
    );
    let status = Command::new("java")
        .args(["-Xmx4g", "-cp", cp, "Compare", "rule"])
        .arg(&list)
        .arg(&dir)
        .args(CLEANER_RULES.iter().map(|r| r.2))
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("ABAP Cleaner failed on the CDS files".into());
    }
    let mut out = Output {
        files: todo.len(),
        summary: String::new(),
        listing: String::new(),
        unexplained: 0,
    };
    for (id, shown, cleaner_rule) in CLEANER_RULES {
        let results = crate::parallel(&(0..todo.len()).collect::<Vec<_>>(), |&f| {
            let (name, path, lang) = &todo[f];
            let cleaner = dir.join(cleaner_rule).join(format!("{f}.abap"));
            compare(id, name, path, *lang, &cleaner, &rule)
        });
        let count = |f: fn(&FileResult) -> bool| results.iter().filter(|x| f(x)).count();
        let diffs: Vec<&Diff> = results.iter().flat_map(|x| &x.diffs).collect();
        let of = |k: &str| diffs.iter().filter(|d| d.key == k).count();
        let lost = of(UNEXPLAINED);
        out.unexplained += lost;
        let per_key: Vec<String> = KEYS.iter().map(|k| format!("{k} {}", of(k))).collect();
        let sum = |f: fn(&FileResult) -> usize| results.iter().map(&f).sum::<usize>();
        writeln!(
            out.summary,
            "{id}\t{shown}\t{}\t{}\t{}\t{}\t{}\t{}\t{lost}\t{}\t{}\t{}\t{}",
            count(|x| x.cleaner_changed),
            count(|x| x.origami_changed),
            count(|x| x.identical),
            count(|x| x.skipped == Some("ABAP Cleaner")),
            count(|x| x.skipped == Some("origami")),
            diffs.len(),
            per_key.join(", "),
            sum(|x| x.units.0),
            sum(|x| x.units.1),
            sum(|x| x.units.2),
        )
        .unwrap();
        for d in diffs {
            writeln!(
                out.listing,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}",
                d.rule,
                d.key,
                d.file,
                d.line,
                cell(&d.input),
                cell(&d.origami),
                cell(&d.cleaner)
            )
            .unwrap();
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(text: &str, lang: Language) -> Scope {
        let s = scopes(text, lang).expect("lexes");
        assert_eq!(s.len(), 1, "{text}");
        s.into_iter().next().unwrap()
    }

    fn key(lang: Language, input: &str, origami: &str, cleaner: &str) -> Option<&'static str> {
        classify(
            lang,
            &one(input, lang),
            &one(origami, lang),
            &one(cleaner, lang),
        )
    }

    const V: &str = "\ndefine view entity v as select from t { a }\n";

    fn ddls(input: &str, origami: &str, cleaner: &str) -> Option<&'static str> {
        key(
            Language::Ddls,
            &format!("{input}{V}"),
            &format!("{origami}{V}"),
            &format!("{cleaner}{V}"),
        )
    }

    #[test]
    fn scopes_are_the_annotations_in_front_of_one_declaration() {
        let s = scopes(
            "@A.b: 1\n@C.d: { e: 1, f: [ 1, 2 ] }\ndefine view entity v as select from t {\n @X.y: 1 @<Z.z: -1E-5\n a,\n b }\n",
            Language::Ddls,
        )
        .unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].line, 1);
        assert_eq!(s[0].text, "@A.b:1@C.d:{e:1,f:[1,2]}");
        assert_eq!(s[1].line, 4);
        assert_eq!(s[1].text, "@X.y:1@<Z.z:-1E-5");
        assert!(!s[0].comment);
        let c = scopes("@A.b: 1\n// c\n@A.c: 2\nentity e { a }\n", Language::Ddls).unwrap();
        assert_eq!(c.len(), 1);
        assert!(c[0].comment);
    }

    #[test]
    fn leaves_are_flattened_with_the_arrays_expanded_or_kept() {
        let s = one(
            "@A: { b: 1, c: { d: [ { e: 2 }, 3 ] } }\nentity e { a }\n",
            Language::Ddls,
        );
        let l = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
        assert_eq!(
            s.flat.unwrap(),
            vec![
                l("@", "A.b", "1"),
                l("@", "A.c.d.[0].e", "2"),
                l("@", "A.c.d.[1]", "3")
            ]
        );
        assert_eq!(s.outer, "@A:{b:1,c:{d:[...]}}");
    }

    #[test]
    fn equal_outputs_have_no_key_and_layout_is_not_seen() {
        // `blank-line`: ABAP Cleaner's blank lines between annotations are layout
        assert_eq!(
            ddls(
                "@A.b.c: 1\n@A.b.d: 2",
                "@A.b: { c: 1, d: 2 }",
                "@A.b: {\n  c: 1,\n  d: 2 }\n"
            ),
            None
        );
        assert_eq!(
            ddls("@A.b: 1\n@C.d: 2", "@A.b: 1\n@C.d: 2", "@A.b: 1\n\n@C.d: 2"),
            None
        );
    }

    #[test]
    fn sort_is_the_same_leaves_in_another_order() {
        assert_eq!(
            ddls(
                "@Z.a.x: 1\n@A.b.c: 1\n@A.b.d: 2",
                "@Z.a.x: 1\n@A.b: { c: 1, d: 2 }",
                "@A.b: { c: 1, d: 2 }\n@Z.a.x: 1"
            ),
            Some("sort")
        );
        // origami leaves the scope, ABAP Cleaner only reorders it
        assert_eq!(
            ddls("@Z.a: 1\n@A.b: 2", "@Z.a: 1\n@A.b: 2", "@A.b: 2\n@Z.a: 1"),
            Some("sort")
        );
        // other leaves are no sort
        assert_eq!(
            ddls("@Z.a: 1\n@A.b: 2", "@Z.a: 1\n@A.b: 2", "@A.b: 3\n@Z.a: 1"),
            Some(UNEXPLAINED)
        );
    }

    #[test]
    fn array_element_is_a_difference_inside_an_array() {
        assert_eq!(
            ddls(
                "@C.v: [ { e.name: 'x', e.element: 'y' } ]",
                "@C.v: [ { e.name: 'x', e.element: 'y' } ]",
                "@C.v: [ { e: { name: 'x', element: 'y' } } ]"
            ),
            Some("array-element")
        );
        // a different value inside is not
        assert_eq!(
            ddls(
                "@C.v: [ { e.name: 'x' } ]",
                "@C.v: [ { e.name: 'x' } ]",
                "@C.v: [ { e: { name: 'z' } } ]"
            ),
            Some(UNEXPLAINED)
        );
    }

    #[test]
    fn file_kind_is_a_scope_of_a_kind_the_rule_does_not_take() {
        let srvd = |i: &str, o: &str, c: &str| {
            key(
                Language::Srvd,
                &format!("{i}\ndefine service s {{ expose x; }}\n"),
                &format!("{o}\ndefine service s {{ expose x; }}\n"),
                &format!("{c}\ndefine service s {{ expose x; }}\n"),
            )
        };
        assert_eq!(
            srvd(
                "@A.b.c: 1\n@A.b.d: 2",
                "@A.b.c: 1\n@A.b.d: 2",
                "@A.b: { c: 1, d: 2 }"
            ),
            Some("file-kind")
        );
        // in DDLS the same difference is none of the keys
        assert_eq!(
            ddls(
                "@A.b.c: 1\n@A.b.d: 2",
                "@A.b.c: 1\n@A.b.d: 2",
                "@A.b: { c: 1, d: 2 }"
            ),
            Some(UNEXPLAINED)
        );
    }

    #[test]
    fn comment_is_a_scope_with_a_comment_that_one_tool_nests_across() {
        assert_eq!(
            ddls(
                "@A.b.c: 1\n// c\n@A.b.d: 2",
                "@A.b.c: 1\n// c\n@A.b.d: 2",
                "@A.b: { c: 1, d: 2 }"
            ),
            Some("comment")
        );
        assert_eq!(
            ddls(
                "@A.b.c: 1\n@A.b.d: 2",
                "@A.b.c: 1\n@A.b.d: 2",
                "@A.b: { c: 1, d: 2 }"
            ),
            Some(UNEXPLAINED)
        );
    }

    #[test]
    fn a_scope_origami_changes_and_the_cleaner_leaves_is_unexplained() {
        assert_eq!(
            ddls(
                "@A.b.c: 1\n@A.b.d: 2",
                "@A.b: { c: 1, d: 2 }",
                "@A.b.c: 1\n@A.b.d: 2"
            ),
            Some(UNEXPLAINED)
        );
    }
}
