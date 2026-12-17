//! What `origami fix --list-rules` prints and what the presets of
//! `fix.rules` stand for: one entry per rule of docs/REWRITES.md, with the
//! title of its section and the ABAP Cleaner rule it corresponds to.
//!
//! A rule that is added to a registry ([`crate::rules::RULES`],
//! [`crate::rules::WARNING_RULES`], [`crate::cds`]) gets a line in
//! [`CATALOG`]; the tests below fail until it has one, and until its title
//! is the heading of its section in docs/REWRITES.md.

use crate::Release;

/// Which sources a rule runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleLanguage {
    Abap,
    Cds,
}

impl RuleLanguage {
    pub fn as_str(self) -> &'static str {
        match self {
            RuleLanguage::Abap => "abap",
            RuleLanguage::Cds => "cds",
        }
    }
}

/// What a rule does with what it finds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleKind {
    /// It changes code (an edit, checked by F.1 to F.7).
    Rewrite,
    /// It changes nothing and reports W006 or W007 ("Warnings without a
    /// change").
    Warning,
}

impl RuleKind {
    pub fn as_str(self) -> &'static str {
        match self {
            RuleKind::Rewrite => "rewrite",
            RuleKind::Warning => "warning",
        }
    }
}

/// Whether a rule's output is promised to stay as it is (docs/REWRITES.md,
/// "Stability of the rules").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleStatus {
    /// Its output may still change in a minor version.
    Experimental,
    /// It met the criteria for leaving experimental; its output changes only
    /// to fix a bug, as formatted output does.
    Stable,
}

impl RuleStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            RuleStatus::Experimental => "experimental",
            RuleStatus::Stable => "stable",
        }
    }
}

/// One rule as `--list-rules` describes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuleInfo {
    pub id: &'static str,
    /// The heading of its section in docs/REWRITES.md, after the ID.
    pub title: &'static str,
    pub language: RuleLanguage,
    pub kind: RuleKind,
    /// The lowest `abap_release` it runs at, if it has one.
    pub min_release: Option<Release>,
    pub status: RuleStatus,
    /// The ID of the ABAP Cleaner rule it corresponds to.
    pub cleaner_rule: &'static str,
}

/// Every rule of docs/REWRITES.md that is implemented, whether or not this
/// build registers it (ABAP-FIX-038 needs the feature `cds-names`): its ID,
/// title and ABAP Cleaner rule. Every rule is experimental today.
static CATALOG: &[(&str, &str, &str)] = &[
    (
        "ABAP-FIX-001",
        "Comparison operators as symbols",
        "COMPARISON_OPERATOR",
    ),
    ("ABAP-FIX-002", "`IS NOT` instead of `NOT … IS`", "NOT_IS"),
    (
        "ABAP-FIX-003",
        "Chain of one without the colon",
        "CHAIN_OF_ONE",
    ),
    (
        "ABAP-FIX-004",
        "Assignment instead of `MOVE … TO`",
        "MOVE_TO",
    ),
    (
        "ABAP-FIX-005",
        "Calculation assignment instead of `ADD`, `SUBTRACT`, `MULTIPLY`, `DIVIDE`",
        "ADD_TO_ETC",
    ),
    (
        "ABAP-FIX-006",
        "Calculation assignment instead of `a = a + b`",
        "CALCULATION_ASSIGNMENT",
    ),
    (
        "ABAP-FIX-007",
        "No brackets around a whole logical expression",
        "NEEDLESS_PARENTHESES",
    ),
    (
        "ABAP-FIX-008",
        "No `EXPORTING` in a call that only passes inputs",
        "EXPORTING_KEYWORD",
    ),
    (
        "ABAP-FIX-009",
        "No `!` before parameter names that cannot be ABAP words",
        "ESCAPE_CHAR_FOR_PARAMS",
    ),
    (
        "ABAP-FIX-010",
        "`NEW` instead of `CREATE OBJECT`",
        "CREATE_OBJECT",
    ),
    (
        "ABAP-FIX-011",
        "`RAISE … NEW` instead of `RAISE … TYPE`",
        "RAISE_TYPE",
    ),
    (
        "ABAP-FIX-012",
        "Method call without `CALL METHOD`",
        "CALL_METHOD",
    ),
    (
        "ABAP-FIX-013",
        "Assignment instead of `RECEIVING`",
        "RECEIVING_KEYWORD",
    ),
    (
        "ABAP-FIX-014",
        "`lines( )` instead of `DESCRIBE TABLE … LINES`",
        "DESCRIBE_TABLE",
    ),
    (
        "ABAP-FIX-015",
        "Explicit type, length and decimals in declarations",
        "IMPLICIT_TYPE",
    ),
    (
        "ABAP-FIX-016",
        "Additions of `CLASS … DEFINITION` in the documented order",
        "CLASS_DEFINITION",
    ),
    (
        "ABAP-FIX-017",
        "Expectation in front of the actual value in `cl_abap_unit_assert` calls",
        "ASSERT_PARAMETER_ORDER",
    ),
    (
        "ABAP-FIX-018",
        "`assert_true` and `assert_false` instead of `assert_equals`",
        "ASSERT_EQUALS_BOOLEAN",
    ),
    (
        "ABAP-FIX-019",
        "`assert_subrc` instead of `assert_equals`",
        "ASSERT_EQUALS_SUBRC",
    ),
    (
        "ABAP-FIX-020",
        "String template instead of a concatenation with `&&`",
        "STRING_TEMPLATE",
    ),
    (
        "ABAP-FIX-021",
        "Component values common to all rows of `VALUE` in front of the rows",
        "VALUE_STATEMENT",
    ),
    ("ABAP-FIX-022", "No empty statements", "EMPTY_COMMAND"),
    (
        "ABAP-FIX-023",
        "No empty visibility sections",
        "EMPTY_SECTIONS",
    ),
    (
        "ABAP-FIX-024",
        "No `CLEAR` of a local variable at the start of a procedure",
        "NEEDLESS_CLEAR",
    ),
    (
        "ABAP-FIX-025",
        "One declaration per statement",
        "DECLARATION_CHAIN",
    ),
    (
        "ABAP-FIX-026",
        "One assignment per statement",
        "EQUALS_SIGN_CHAIN",
    ),
    (
        "ABAP-FIX-027",
        "`IF … CONTINUE` instead of `CHECK` in a loop",
        "CHECK_IN_LOOP",
    ),
    (
        "ABAP-FIX-028",
        "`IF … RETURN` instead of `CHECK` in a procedure",
        "CHECK_OUTSIDE_LOOP",
    ),
    (
        "ABAP-FIX-029",
        "`RETURN` instead of `EXIT` outside loops",
        "EXIT_OUTSIDE_LOOP",
    ),
    (
        "ABAP-FIX-030",
        "`IF … CONTINUE` instead of a long `IF` block at the end of a loop",
        "IF_BLOCK_AT_LOOP_END",
    ),
    (
        "ABAP-FIX-031",
        "`IF … RETURN` instead of a long `IF` block at the end of a procedure",
        "IF_BLOCK_AT_METHOD_END",
    ),
    (
        "ABAP-FIX-032",
        "`\"` instead of `*` for comment lines of text",
        "COMMENT_TYPE",
    ),
    (
        "ABAP-FIX-033",
        "No end-of comments that repeat the opener",
        "END_OF_COMMENT",
    ),
    (
        "ABAP-FIX-034",
        "Pragma instead of pseudo comment",
        "PSEUDO_COMMENT",
    ),
    (
        "ABAP-FIX-038",
        "Known CDS names in CamelCase",
        "CAMEL_CASE_NAME",
    ),
    ("ABAP-FIX-039", "Typos in comments", "TYPO"),
    (
        "ABAP-FIX-040",
        "`condense( )` instead of `CONDENSE` for a text of known type",
        "CONDENSE",
    ),
    (
        "ABAP-FIX-041",
        "`to_upper( )`, `to_lower( )` and `translate( )` instead of `TRANSLATE`",
        "TRANSLATE",
    ),
    (
        "ABAP-FIX-042",
        "No `me->` where no local name hides the member",
        "SELF_REFERENCE_ME",
    ),
    (
        "ABAP-FIX-043",
        "Warning for parameters a method never uses",
        "UNUSED_PARAMETERS",
    ),
    (
        "ABAP-FIX-044",
        "Warning for local data a procedure never uses",
        "UNUSED_VARIABLES",
    ),
    (
        "ABAP-FIX-045",
        "`ASSIGN itab[ … ]` instead of `READ TABLE … ASSIGNING`",
        "READ_TABLE",
    ),
    (
        "CDS-FIX-001",
        "Structured annotations from the third level on",
        "DDL_ANNO_NESTING",
    ),
];

/// The presets `fix.rules` accepts besides rule IDs.
pub const PRESETS: &[&str] = &["all", "cleaner-default"];

/// The registered rules, in ID order, with what is known about them.
pub fn rules() -> Vec<RuleInfo> {
    let mut out: Vec<RuleInfo> = crate::rule_ids()
        .map(|id| (id, RuleKind::Rewrite, RuleLanguage::Abap))
        .chain(crate::warning_rule_ids().map(|id| (id, RuleKind::Warning, RuleLanguage::Abap)))
        .chain(crate::cds::rule_ids().map(|id| (id, RuleKind::Rewrite, RuleLanguage::Cds)))
        .map(|(id, kind, language)| {
            let &(_, title, cleaner_rule) = CATALOG
                .iter()
                .find(|(c, ..)| *c == id)
                .unwrap_or(&(id, "", ""));
            RuleInfo {
                id,
                title,
                language,
                kind,
                min_release: crate::rule(id).and_then(|r| r.min_release),
                status: RuleStatus::Experimental,
                cleaner_rule,
            }
        })
        .collect();
    out.sort_unstable_by_key(|r| r.id);
    out
}

/// The IDs a preset stands for, in ID order; `None` for a name that is no
/// preset.
///
/// * `all`: every registered rule, the warning rules included.
/// * `cleaner-default`: the rules whose ABAP Cleaner rule is active in ABAP
///   Cleaner's default profile (1.29.2). That is every rule today: each
///   corresponding ABAP Cleaner rule is active by default.
pub fn preset(name: &str) -> Option<Vec<&'static str>> {
    match name {
        "all" | "cleaner-default" => Some(rules().iter().map(|r| r.id).collect()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{CATALOG, rules};
    use std::collections::BTreeMap;

    /// `### ID: title` of every implemented rule in docs/REWRITES.md.
    fn documented() -> BTreeMap<String, String> {
        let text = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/REWRITES.md"),
        )
        .unwrap();
        let mut out = BTreeMap::new();
        for line in text.lines() {
            let Some(rest) = line.strip_prefix("### ") else {
                continue;
            };
            let Some((id, title)) = rest.split_once(": ") else {
                continue;
            };
            let is_id = (id.starts_with("ABAP-FIX-") || id.starts_with("CDS-FIX-"))
                && id
                    .rsplit('-')
                    .next()
                    .is_some_and(|n| n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit()));
            if is_id && !title.ends_with("(not planned)") && title != "ABAP Cleaner side" {
                out.entry(id.to_string())
                    .or_insert_with(|| title.to_string());
            }
        }
        out
    }

    #[test]
    fn the_catalog_is_the_documented_rules() {
        let documented = documented();
        let catalog: BTreeMap<String, String> = CATALOG
            .iter()
            .map(|(id, title, _)| (id.to_string(), title.to_string()))
            .collect();
        assert_eq!(
            catalog, documented,
            "CATALOG and the headings of docs/REWRITES.md differ"
        );
        assert!(
            CATALOG.windows(2).all(|w| w[0].0 < w[1].0),
            "CATALOG is not in ID order"
        );
    }

    #[test]
    fn every_registered_rule_is_in_the_catalog() {
        for r in rules() {
            assert!(!r.title.is_empty(), "{} has no line in CATALOG", r.id);
            assert!(!r.cleaner_rule.is_empty(), "{}", r.id);
        }
        let registered: Vec<&str> = rules().iter().map(|r| r.id).collect();
        for &(id, ..) in CATALOG {
            assert!(
                registered.contains(&id) || (id == "ABAP-FIX-038" && !cfg!(feature = "cds-names")),
                "{id} is in CATALOG but not registered"
            );
        }
    }

    #[test]
    fn presets() {
        let all = super::preset("all").unwrap();
        assert_eq!(all.len(), rules().len());
        assert!(all.contains(&"ABAP-FIX-043") && all.contains(&"CDS-FIX-001"));
        assert_eq!(super::preset("cleaner-default").unwrap(), all);
        assert!(super::preset("ABAP-FIX-001").is_none());
        assert!(super::preset("safe").is_none());
    }
}
