//! Config discovery and merging: defaults, then `origami.toml`, then flags.

use crate::args::{Args, CaseArg, StyleArg};
use origami_core::{
    AbapRelease, Case, CdsFixRule, Code, Edition, FixRule, FixSet, FixWarningRule, Options,
    Position, Style,
};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

pub const FILE_NAME: &str = "origami.toml";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileConfig {
    pub style_edition: Option<String>,
    pub required_version: Option<String>,
    /// `layout_revision`: the layout revision the file was formatted with.
    pub layout_revision: Option<u32>,
    pub line_width: Option<u16>,
    pub indent_width: Option<u8>,
    pub preview: Option<bool>,
    pub style: Option<String>,
    pub keyword_case: Option<String>,
    /// `fix.rules`: rule IDs, each once, in ID order. Read only for
    /// `origami fix`.
    pub fix_rules: Vec<String>,
    /// `fix.abap_release`. Read only for `origami fix`.
    pub abap_release: Option<AbapRelease>,
    pub unknown_keys: Vec<String>,
}

/// A config problem: E020 (aborts the run) or W101 (unknown key).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigIssue {
    pub code: Code,
    pub path: PathBuf,
    pub message: String,
    /// Where in the config file, if known (else line 1, column 1).
    pub at: Option<Position>,
    /// The config text, for a code frame.
    pub source: Option<String>,
}

/// Reads a config file. The `[fix]` section is read, checked and its unknown
/// keys reported only when `fix` is set (`origami fix`); the plain command
/// skips it whole, so a section it does not use is neither an error nor a
/// warning.
pub fn parse(text: &str, path: &Path, fix: bool) -> Result<FileConfig, ConfigIssue> {
    let issue = |m: String| ConfigIssue {
        code: Code::E020,
        path: path.to_path_buf(),
        message: m,
        at: None,
        source: None,
    };
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| ConfigIssue {
        at: e.span().map(|s| crate::report::position(text, s.start)),
        source: Some(text.to_string()),
        ..issue(format!("Invalid TOML: {}", e.message().trim_end()))
    })?;
    let mut c = FileConfig::default();
    for (k, v) in &table {
        let wrong = |t: &str| issue(format!("`{k}` must be {t}"));
        match k.as_str() {
            "style_edition" => {
                c.style_edition = Some(v.as_str().ok_or_else(|| wrong("a string"))?.into())
            }
            "required_version" => {
                c.required_version = Some(v.as_str().ok_or_else(|| wrong("a string"))?.into())
            }
            "layout_revision" => {
                let n = v.as_integer().ok_or_else(|| wrong("an integer"))?;
                c.layout_revision =
                    Some(u32::try_from(n).map_err(|_| wrong("an integer of 1 or more"))?);
            }
            "line_width" => {
                let n = v.as_integer().ok_or_else(|| wrong("an integer"))?;
                c.line_width = Some(u16::try_from(n).map_err(|_| wrong("40..=255"))?);
            }
            "indent_width" => {
                let n = v.as_integer().ok_or_else(|| wrong("an integer"))?;
                c.indent_width = Some(u8::try_from(n).map_err(|_| wrong("1..=8"))?);
            }
            "preview" => c.preview = Some(v.as_bool().ok_or_else(|| wrong("a boolean"))?),
            "style" => c.style = Some(v.as_str().ok_or_else(|| wrong("a string"))?.into()),
            "abap" => {
                let t = v.as_table().ok_or_else(|| wrong("a table"))?;
                for (ak, av) in t {
                    if ak == "keyword_case" {
                        let s = av
                            .as_str()
                            .ok_or_else(|| issue("`abap.keyword_case` must be a string".into()))?;
                        c.keyword_case = Some(s.into());
                    } else {
                        c.unknown_keys.push(format!("abap.{ak}"));
                    }
                }
            }
            "fix" if !fix => {}
            "fix" => {
                let t = v.as_table().ok_or_else(|| wrong("a table"))?;
                for (fk, fv) in t {
                    if fk == "rules" {
                        c.fix_rules = fix_rules(fv).map_err(issue)?;
                    } else if fk == "abap_release" {
                        let r = fv
                            .as_str()
                            .ok_or_else(|| issue("`fix.abap_release` must be a string".into()))?;
                        c.abap_release = Some(abap_release(r, "fix.abap_release").map_err(issue)?);
                    } else {
                        c.unknown_keys.push(format!("fix.{fk}"));
                    }
                }
            }
            _ => c.unknown_keys.push(k.clone()),
        }
    }
    Ok(c)
}

/// The IDs of `fix.rules`, each once and in ID order, which is the order
/// the rules run in: a list of rule IDs, presets and exclusions, or one
/// preset as a string (`rules = "all"`).
fn fix_rules(v: &toml::Value) -> Result<Vec<String>, String> {
    if let Some(name) = v.as_str() {
        if origami_fix::catalog::preset(name).is_none() {
            return Err(format!(
                "`fix.rules` must be a preset ({}) or a list of strings, got `{name}`",
                origami_fix::catalog::PRESETS.join(", ")
            ));
        }
        return known_rules(&[name], "fix.rules");
    }
    let ids = v
        .as_array()
        .and_then(|a| {
            a.iter()
                .map(toml::Value::as_str)
                .collect::<Option<Vec<_>>>()
        })
        .ok_or("`fix.rules` must be a list of strings, or a preset such as \"all\"")?;
    known_rules(&ids, "fix.rules")
}

/// `ids` each once and in ID order. An entry is a registered rule ID, a
/// preset (`all`, `cleaner-default`), which stands for its rules, or a rule
/// ID after `-`, which takes that rule out again wherever it stands in the
/// list. Anything else is an error naming `key`, the setting or argument it
/// came from.
pub(crate) fn known_rules(ids: &[&str], key: &str) -> Result<Vec<String>, String> {
    let known = |id: &str| {
        origami_fix::rule(id).is_some()
            || origami_fix::cds::rule(id).is_some()
            || origami_fix::warning_rule(id).is_some()
    };
    let unknown = |id: &str| {
        let mut known: Vec<&str> = origami_fix::rule_ids()
            .chain(origami_fix::cds::rule_ids())
            .chain(origami_fix::warning_rule_ids())
            .collect();
        known.sort_unstable();
        if known.is_empty() {
            format!("Unknown rule `{id}` in `{key}`; this version has no rules")
        } else {
            format!(
                "Unknown rule `{id}` in `{key}`; known rules: {}; presets: {}",
                known.join(", "),
                origami_fix::catalog::PRESETS.join(", ")
            )
        }
    };
    let mut set = BTreeSet::new();
    let mut out = BTreeSet::new();
    for id in ids {
        if let Some(rest) = id.strip_prefix('-') {
            if !known(rest) {
                return Err(unknown(rest));
            }
            out.insert(rest.to_string());
        } else if let Some(preset) = origami_fix::catalog::preset(id) {
            set.extend(preset.into_iter().map(String::from));
        } else if known(id) {
            set.insert(id.to_string());
        } else {
            return Err(unknown(id));
        }
    }
    Ok(set.difference(&out).cloned().collect())
}

/// An `abap_release` value; an invalid one is an error naming `key`.
pub(crate) fn abap_release(s: &str, key: &str) -> Result<AbapRelease, String> {
    AbapRelease::parse(s).ok_or_else(|| {
        format!("`{key}` must be an ABAP release such as \"7.54\" or \"754\", got `{s}`")
    })
}

/// What `origami fix` runs with: the rules of `fix.rules`, ABAP and CDS
/// (engine stage E4) and the warning rules, and `fix.abap_release`.
#[derive(Debug, Clone, Default)]
pub struct FixConfig {
    /// The ABAP rules, in ID order.
    pub rules: Vec<FixRule>,
    /// The CDS rules, in ID order.
    pub cds: Vec<CdsFixRule>,
    /// The warning rules (W006, W007), in ID order.
    pub warnings: Vec<FixWarningRule>,
    pub release: Option<AbapRelease>,
}

impl FixConfig {
    /// The rules of the registered IDs `ids`, and `release`.
    pub(crate) fn of(ids: &[String], release: Option<AbapRelease>) -> FixConfig {
        FixConfig {
            rules: ids.iter().filter_map(|id| origami_fix::rule(id)).collect(),
            cds: ids
                .iter()
                .filter_map(|id| origami_fix::cds::rule(id))
                .collect(),
            warnings: ids
                .iter()
                .filter_map(|id| origami_fix::warning_rule(id))
                .collect(),
            release,
        }
    }

    /// The rules as the core runs them.
    pub(crate) fn set(&self) -> FixSet<'_> {
        FixSet {
            rules: &self.rules,
            cds: &self.cds,
            warnings: &self.warnings,
            release: self.release,
        }
    }

    /// The IDs of all its rules, in ID order.
    pub(crate) fn ids(&self) -> Vec<&'static str> {
        let mut ids: Vec<&'static str> = self.rules.iter().map(|r| r.id).collect();
        ids.extend(self.cds.iter().map(|r| r.id));
        ids.extend(self.warnings.iter().map(|r| r.id));
        ids.sort_unstable();
        ids
    }

    /// The W102 messages: one for each rule that does not run at the
    /// release, naming `key`, the setting or argument the rules came from.
    pub(crate) fn not_running(&self, key: &str) -> Vec<String> {
        self.rules
            .iter()
            .filter_map(|r| r.not_running(key, self.release))
            .collect()
    }
}

impl FileConfig {
    /// The rules of `fix.rules`, in ID order, and `fix.abap_release`.
    pub fn fix(&self) -> FixConfig {
        FixConfig::of(&self.fix_rules, self.abap_release)
    }
}

/// Checks `required_version` against this binary.
pub fn satisfies(required: &str) -> Result<bool, String> {
    let req = semver::VersionReq::parse(required)
        .map_err(|e| format!("Invalid required_version: {e}"))?;
    let me = semver::Version::parse(env!("CARGO_PKG_VERSION")).expect("valid crate version");
    Ok(req.matches(&me))
}

/// Checks `layout_revision` against this binary: only the same revision
/// formats alike, so a higher or lower one is refused.
pub fn satisfies_layout(required: u32) -> bool {
    required == origami_core::LAYOUT_REVISION
}

/// Builds options from defaults, a config file and flags (flags win).
pub fn options(file: &FileConfig, args: &Args, path: &Path) -> Result<Options, ConfigIssue> {
    let issue = |m: String| ConfigIssue {
        code: Code::E020,
        path: path.to_path_buf(),
        message: m,
        at: None,
        source: None,
    };
    let mut o = Options::default();
    if let Some(e) = &file.style_edition {
        o.style_edition =
            Edition::parse(e).ok_or_else(|| issue(format!("Unknown style_edition `{e}`")))?;
    }
    if let Some(r) = &file.required_version
        && !satisfies(r).map_err(issue)?
    {
        return Err(issue(format!(
            "This is origami {}, but {} requires `{r}`",
            env!("CARGO_PKG_VERSION"),
            path.display()
        )));
    }
    if let Some(r) = file.layout_revision
        && !satisfies_layout(r)
    {
        return Err(issue(format!(
            "This is origami {} with layout revision {}, but {} requires layout revision {r}",
            env!("CARGO_PKG_VERSION"),
            origami_core::LAYOUT_REVISION,
            path.display()
        )));
    }
    if let Some(w) = file.line_width {
        o.lang.line_width = w;
    }
    if let Some(i) = file.indent_width {
        o.lang.indent_width = i;
    }
    if let Some(p) = file.preview {
        o.lang.preview = p;
    }
    if let Some(s) = &file.style {
        o.lang.style = Style::parse(s).ok_or_else(|| {
            issue(format!(
                "`style` must be \"aligned\", \"compact\" or \"cleaner\", got `{s}`"
            ))
        })?;
    }
    if let Some(k) = &file.keyword_case {
        o.lang.abap_keyword_case = match k.as_str() {
            "upper" => Case::Upper,
            "lower" => Case::Lower,
            _ => {
                return Err(issue(format!(
                    "`abap.keyword_case` must be \"upper\" or \"lower\", got `{k}`"
                )));
            }
        };
    }
    apply_flags(&mut o, args);
    o.validate().map_err(|d| issue(d.message))?;
    Ok(o)
}

/// Checks the option flags on their own, so that an error names the flag.
pub fn check_flags(args: &Args) -> Result<(), String> {
    let check = |flag: &str, value: String, set: &dyn Fn(&mut Options)| {
        let mut o = Options::default();
        set(&mut o);
        o.validate()
            .map_err(|d| format!("{flag} {value} is out of range ({})", d.message))
    };
    if let Some(w) = args.line_width {
        check("--line-width", w.to_string(), &|o| o.lang.line_width = w)?;
    }
    if let Some(i) = args.indent_width {
        check("--indent-width", i.to_string(), &|o| {
            o.lang.indent_width = i
        })?;
    }
    Ok(())
}

pub fn apply_flags(o: &mut Options, args: &Args) {
    if let Some(w) = args.line_width {
        o.lang.line_width = w;
    }
    if let Some(i) = args.indent_width {
        o.lang.indent_width = i;
    }
    if args.preview {
        o.lang.preview = true;
    }
    if let Some(s) = args.style {
        o.lang.style = match s {
            StyleArg::Aligned => Style::Aligned,
            StyleArg::Compact => Style::Compact,
            StyleArg::Cleaner => Style::Cleaner,
        };
    }
    if let Some(k) = args.keyword_case {
        o.lang.abap_keyword_case = match k {
            CaseArg::Upper => Case::Upper,
            CaseArg::Lower => Case::Lower,
        };
    }
}

/// `dir` as an absolute path without `..` where possible (a path that does
/// not exist keeps them: its parents are then walked as written).
fn absolute(dir: &Path) -> PathBuf {
    let abs = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    if abs
        .components()
        .any(|c| c == std::path::Component::ParentDir)
    {
        abs.canonicalize().unwrap_or(abs)
    } else {
        abs
    }
}

/// Finds and caches `origami.toml` files.
#[derive(Default)]
pub struct Resolver {
    by_dir: Mutex<HashMap<PathBuf, Option<PathBuf>>>,
}

impl Resolver {
    /// Walks up from `dir`, checking each directory including the one that
    /// contains `.git`, and stops after it. A relative `dir` is made absolute
    /// first, so the walk continues above the working directory.
    pub fn discover(&self, dir: &Path) -> Option<PathBuf> {
        let dir = absolute(dir);
        if let Some(hit) = self
            .by_dir
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&dir)
        {
            return hit.clone();
        }
        let mut found = None;
        let mut cur = Some(dir.as_path());
        while let Some(d) = cur {
            let candidate = d.join(FILE_NAME);
            if candidate.is_file() {
                found = Some(candidate);
                break;
            }
            if d.join(".git").exists() {
                break;
            }
            cur = d.parent();
        }
        self.by_dir
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(dir, found.clone());
        found
    }
}

#[cfg(test)]
mod tests {
    use super::{FixConfig, parse};
    use origami_core::{AbapRelease, FixRule};
    use std::path::Path;

    fn release(text: &str) -> Result<Option<AbapRelease>, String> {
        parse(text, Path::new("origami.toml"), true)
            .map(|c| c.abap_release)
            .map_err(|i| i.message)
    }

    #[test]
    fn abap_release_is_read_for_fix_only() {
        let r = |s: &str| release(&format!("[fix]\nabap_release = {s}\n"));
        assert_eq!(r("\"7.54\""), Ok(AbapRelease::parse("7.54")));
        assert_eq!(r("\"754\""), Ok(AbapRelease::parse("7.54")));
        assert_eq!(release("[fix]\nrules = []\n"), Ok(None));
        for bad in ["\"7.5\"", "\"latest\"", "\"\""] {
            let m = r(bad).unwrap_err();
            assert!(
                m.contains("`fix.abap_release` must be an ABAP release"),
                "{m}"
            );
        }
        assert_eq!(
            r("7.54").unwrap_err(),
            "`fix.abap_release` must be a string"
        );
        // The plain command does not read the section.
        let plain = parse("[fix]\nabap_release = 7\n", Path::new("o.toml"), false);
        assert_eq!(plain.map(|c| c.abap_release).ok(), Some(None));
    }

    #[test]
    fn a_rule_below_its_minimum_release_is_named() {
        const NEEDS_754: FixRule = FixRule {
            id: "ABAP-FIX-900",
            edits: |_| Vec::new(),
            check: None,
            min_release: Some(AbapRelease::new(7, 54)),
        };
        let mut rules = vec![origami_fix::rule("ABAP-FIX-001").unwrap(), NEEDS_754];
        let at = |rules: &Vec<FixRule>, release| {
            FixConfig {
                rules: rules.clone(),
                release: AbapRelease::parse(release),
                ..FixConfig::default()
            }
            .not_running("fix.rules")
        };
        let needs = "`ABAP-FIX-900` in `fix.rules` does not run: it needs `abap_release` 7.54 or later, and `abap_release`";
        assert_eq!(at(&rules, ""), [format!("{needs} is not set")]);
        assert_eq!(at(&rules, "7.50"), [format!("{needs} is 7.50")]);
        assert!(at(&rules, "7.54").is_empty());
        assert!(at(&rules, "816").is_empty());
        rules.remove(1);
        assert!(at(&rules, "").is_empty());
    }
}
