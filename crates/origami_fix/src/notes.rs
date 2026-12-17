//! What each rewrite rule says in a note: one line, as `origami fix --review`
//! prints it below a rewrite and as the website playground shows it. One
//! table, so that the two cannot drift apart.

/// What each rewrite rule says in a note; a rule that is not here is shown by
/// its ID alone.
pub const REWRITE_NOTES: &[(&str, &str)] = &[
    ("ABAP-FIX-001", "comparison operator replaced"),
    ("ABAP-FIX-002", "NOT moved behind IS"),
    ("ABAP-FIX-003", "colon of a chain of one removed"),
    ("ABAP-FIX-004", "MOVE ... TO replaced by an assignment"),
    (
        "ABAP-FIX-005",
        "ADD, SUBTRACT, MULTIPLY or DIVIDE replaced by an assignment",
    ),
    (
        "ABAP-FIX-006",
        "a = a + b replaced by a calculation assignment",
    ),
    (
        "ABAP-FIX-007",
        "brackets around the whole condition removed",
    ),
    (
        "ABAP-FIX-008",
        "EXPORTING omitted in a call that only passes inputs",
    ),
    (
        "ABAP-FIX-009",
        "! removed before a parameter name that is no ABAP word",
    ),
    ("ABAP-FIX-010", "CREATE OBJECT replaced by NEW"),
    ("ABAP-FIX-011", "RAISE ... TYPE replaced by RAISE ... NEW"),
    ("ABAP-FIX-012", "CALL METHOD removed from a method call"),
    (
        "ABAP-FIX-013",
        "RECEIVING replaced by an assignment of the call",
    ),
    (
        "ABAP-FIX-014",
        "DESCRIBE TABLE ... LINES replaced by lines( )",
    ),
    (
        "ABAP-FIX-015",
        "implicit type, length or decimals written out",
    ),
    (
        "ABAP-FIX-016",
        "additions of CLASS ... DEFINITION put in the documented order",
    ),
    (
        "ABAP-FIX-017",
        "expectation put in front of the actual value in a cl_abap_unit_assert call",
    ),
    (
        "ABAP-FIX-018",
        "assert_equals with abap_true or abap_false replaced by assert_true or assert_false",
    ),
    (
        "ABAP-FIX-019",
        "assert_equals on sy-subrc replaced by assert_subrc",
    ),
    (
        "ABAP-FIX-020",
        "concatenation with && replaced by a string template",
    ),
    (
        "ABAP-FIX-021",
        "component values common to all rows of VALUE moved in front of the rows",
    ),
    ("ABAP-FIX-022", "empty statement removed"),
    ("ABAP-FIX-023", "empty visibility section removed"),
    ("ABAP-FIX-024", "needless CLEAR of a local variable removed"),
    (
        "ABAP-FIX-025",
        "chained declaration split into one statement per declaration",
    ),
    (
        "ABAP-FIX-026",
        "multiple assignment split into one assignment per statement",
    ),
    (
        "ABAP-FIX-027",
        "CHECK in a loop replaced by IF ... CONTINUE",
    ),
    (
        "ABAP-FIX-028",
        "CHECK in a procedure replaced by IF ... RETURN",
    ),
    ("ABAP-FIX-029", "EXIT outside loops replaced by RETURN"),
    (
        "ABAP-FIX-030",
        "long IF block at the end of a loop replaced by IF ... CONTINUE",
    ),
    (
        "ABAP-FIX-031",
        "long IF block at the end of a procedure replaced by IF ... RETURN",
    ),
    ("ABAP-FIX-032", "comment lines of text changed from * to \""),
    (
        "ABAP-FIX-033",
        "end-of comment that repeats its opener removed",
    ),
    ("ABAP-FIX-034", "pseudo comment replaced by a pragma"),
    ("ABAP-FIX-038", "known CDS name written in CamelCase"),
    ("ABAP-FIX-039", "typo corrected in a comment"),
    ("ABAP-FIX-040", "CONDENSE replaced by condense( )"),
    (
        "ABAP-FIX-041",
        "TRANSLATE replaced by to_upper( ), to_lower( ) or translate( )",
    ),
    ("ABAP-FIX-042", "needless me-> removed"),
    (
        "ABAP-FIX-043",
        "warning: parameter that the method never uses",
    ),
    (
        "ABAP-FIX-044",
        "warning: local data that the procedure never uses",
    ),
    (
        "ABAP-FIX-045",
        "READ TABLE … ASSIGNING replaced by ASSIGN itab[ … ]",
    ),
    (
        "CDS-FIX-001",
        "annotations of the third level on written as one structured annotation",
    ),
];

/// What the rule `id` says in a note, without the ID.
pub fn rule_note(id: &str) -> Option<&'static str> {
    REWRITE_NOTES
        .iter()
        .find(|(rule, _)| *rule == id)
        .map(|(_, text)| *text)
}

/// The note of one rewrite by the rule `id`: `ABAP-FIX-001: comparison
/// operator replaced`, or the bare ID for a rule without a text.
pub fn rewrite_note(id: &str) -> String {
    match rule_note(id) {
        Some(text) => format!("{id}: {text}"),
        None => id.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rewrite_note_has_the_text_of_its_rule_or_the_bare_id() {
        assert_eq!(
            rewrite_note("ABAP-FIX-001"),
            "ABAP-FIX-001: comparison operator replaced"
        );
        assert_eq!(rewrite_note("ABAP-FIX-999"), "ABAP-FIX-999");
    }

    #[test]
    fn every_registered_rule_has_a_note_text() {
        let ids: Vec<_> = crate::rule_ids()
            .chain(crate::warning_rule_ids())
            .chain(crate::cds::rule_ids())
            .collect();
        for id in &ids {
            assert!(rule_note(id).is_some(), "{id}");
        }
        assert_eq!(REWRITE_NOTES.len(), ids.len());
    }
}
