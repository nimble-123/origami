//! `fix` for the browser: `origami fix` over the C ABI of `lib.rs`, in a
//! module that the build without the `fix` feature leaves out, so that the
//! page's first WebAssembly module stays as small as it was. The second
//! module, `origami-fix.wasm`, has everything of the first and these two
//! exports; the page loads it when a visitor switches to Fix.

use crate::{diagnostic_json, hint_of, into_result, options_of, result_json, take_buffer};
use origami_core::{
    AbapRelease, CdsFixRule, Code, FixRule, FixSet, FixWarningRule, Reported, fix_set_explained,
};
use origami_syntax::SourceText;
use serde_json::{Value, json};

/// The line of `output` that ends the statement a rewrite at byte `offset`
/// belongs to (the next period of an ABAP output), so that the page can put
/// the note of the rewrite below the whole statement. For CDS, and when the
/// output does not lex, the line of `offset` itself.
fn rewrite_end_line(output: &str, offset: u32, cds: bool) -> u32 {
    let line_of = |at: u32| {
        let upto = &output.as_bytes()[..(at as usize).min(output.len())];
        1 + upto.iter().filter(|&&b| b == b'\n').count() as u32
    };
    let at = offset;
    if cds {
        return line_of(at);
    }
    let end = origami_abap::lex(&SourceText::from_normalized(output))
        .ok()
        .and_then(|s| {
            s.tokens
                .iter()
                .find(|t| t.kind == origami_abap::kinds::PERIOD && t.start >= at)
                .map(|t| t.start)
        });
    line_of(end.unwrap_or(at))
}

/// Rewrites `source` with `rules` (rule IDs, the warning rules among them;
/// unknown ones are skipped) at
/// `release` (`"7.58"` or `"758"`; `None`, or one that does not parse: not
/// set), formats the result, and returns it as JSON like [`review_json`]
/// plus `rewrites: [{rule, line, last, column, text}]`, one for each rewrite
/// (lines of the output; `last` is the line that ends its statement).
/// `diagnostics` starts with the W102 of each rule that does not run at the
/// release, with `line` and `column` null: they belong to the settings, not
/// to a place in the source.
pub fn fix_json(
    source: &str,
    cds: bool,
    (width, indent, lower, compact): (u16, u8, bool, bool),
    rules: &[&str],
    release: Option<&str>,
) -> String {
    let opts = options_of(width, indent, lower, compact);
    let release = release.and_then(AbapRelease::parse);
    let abap: Vec<FixRule> = rules
        .iter()
        .filter_map(|id| origami_fix::rule(id))
        .collect();
    let cds_rules: Vec<CdsFixRule> = rules
        .iter()
        .filter_map(|id| origami_fix::cds::rule(id))
        .collect();
    let warnings: Vec<FixWarningRule> = rules
        .iter()
        .filter_map(|id| origami_fix::warning_rule(id))
        .collect();
    let set = FixSet {
        rules: &abap,
        cds: &cds_rules,
        warnings: &warnings,
        release,
    };
    let (fixed, notes) = fix_set_explained(source.as_bytes(), &hint_of(cds), &opts, &set);
    let mut doc = result_json(&fixed.result, &notes);
    // W102 is the CLI's business, not the core's: the same messages, from
    // the same function, as `origami fix` prints for a [fix] section.
    let mut diagnostics: Vec<Value> = abap
        .iter()
        .filter_map(|r| r.not_running("fix.rules", release))
        .map(|m| {
            let mut v = diagnostic_json(&Reported::at_start(Code::W102, m));
            v["line"] = Value::Null;
            v["column"] = Value::Null;
            v
        })
        .collect();
    diagnostics.append(doc["diagnostics"].as_array_mut().unwrap_or(&mut Vec::new()));
    doc["diagnostics"] = Value::Array(diagnostics);
    let text = doc["output"].as_str().unwrap_or("").to_owned();
    doc["rewrites"] = fixed
        .rewrites
        .iter()
        .map(|r| {
            json!({
                "rule": r.rule,
                "line": r.at.line,
                "last": rewrite_end_line(&text, r.at.offset, cds).max(r.at.line),
                "column": r.at.column,
                "text": origami_fix::rewrite_note(r.rule),
            })
        })
        .collect();
    doc.to_string()
}

/// The rewrite rules and the warning rules as JSON: `[{id, text,
/// min_release, kinds}]`, in ID order (the warning rules after ABAP-FIX-042,
/// in the ABAP rules). `text` is the one-line note `origami fix --review` shows for the
/// rule, `min_release` the lowest `abap_release` it runs at (`"7.54"`) or
/// null, `kinds` the file kinds it is for (`["abap"]`, `["ddls", "ddlx"]`).
pub fn rules_json() -> String {
    let mut abap_ids: Vec<&str> = origami_fix::rule_ids()
        .chain(origami_fix::warning_rule_ids())
        .collect();
    abap_ids.sort_unstable();
    let abap = abap_ids.into_iter().map(|id| {
        let min = origami_fix::rule(id).and_then(|r| r.min_release);
        (id, min, vec!["abap"])
    });
    let cds = origami_fix::cds::rule_ids().map(|id| {
        let kinds = origami_fix::cds::rule(id)
            .map_or_else(Vec::new, |r| r.kinds.iter().map(|k| k.as_str()).collect());
        (id, None, kinds)
    });
    let rules: Vec<Value> = abap
        .chain(cds)
        .map(|(id, min, kinds)| {
            json!({
                "id": id,
                "text": origami_fix::rule_note(id),
                "min_release": min.map(|r| r.to_string()),
                "kinds": kinds,
            })
        })
        .collect();
    Value::Array(rules).to_string()
}

/// Rewrites and formats the `len` bytes at `ptr` (frees them) with the rules
/// and release in the JSON of the `cfg_len` bytes at `cfg_ptr` (frees them),
/// and returns a pointer to the JSON result of [`fix_json`]; its length is
/// `result_len()`.
///
/// # Safety
/// `ptr` and `cfg_ptr` must come from `alloc` with the given lengths and
/// hold that many initialized bytes.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn fix(
    ptr: *mut u8,
    len: usize,
    cds: u32,
    width: u32,
    indent: u32,
    lower: u32,
    compact: u32,
    cfg_ptr: *mut u8,
    cfg_len: usize,
) -> *mut u8 {
    // SAFETY: both pointers come from `alloc` and JavaScript wrote the bytes.
    let (input, cfg) = unsafe { (take_buffer(ptr, len), take_buffer(cfg_ptr, cfg_len)) };
    let source = String::from_utf8_lossy(&input[..len]);
    // korsai-ignore[silent-error]: the page writes this JSON itself; without it no rule runs
    let cfg: Value = serde_json::from_slice(&cfg[..cfg_len]).unwrap_or(Value::Null);
    let rules: Vec<&str> = cfg["rules"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let width = u16::try_from(width).unwrap_or(120);
    let indent = u8::try_from(indent).unwrap_or(2);
    into_result(fix_json(
        &source,
        cds != 0,
        (width, indent, lower != 0, compact != 0),
        &rules,
        cfg["release"].as_str(),
    ))
}

/// The rewrite rules as JSON (see [`rules_json`]); its length is
/// `result_len()`.
#[unsafe(no_mangle)]
pub extern "C" fn rules() -> *mut u8 {
    into_result(rules_json())
}

#[cfg(test)]
mod tests {
    use super::{fix, fix_json, rules, rules_json};
    use crate::{alloc, dealloc, result_len};

    fn fix_doc(source: &str, rules: &[&str], release: Option<&str>) -> serde_json::Value {
        serde_json::from_str(&fix_json(
            source,
            false,
            (120, 2, false, false),
            rules,
            release,
        ))
        .unwrap()
    }

    #[test]
    fn fix_reports_the_findings_of_warning_rules_as_diagnostics() {
        let src = "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS get IMPORTING iv_id TYPE i.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD get.\n    DATA lv_count TYPE i.\n    x = 1.\n  ENDMETHOD.\nENDCLASS.\n";
        let v = fix_doc(src, &["ABAP-FIX-043", "ABAP-FIX-044"], None);
        let d = v["diagnostics"].as_array().unwrap();
        let list: Vec<(&str, u64, &str)> = d
            .iter()
            .map(|d| {
                (
                    d["code"].as_str().unwrap(),
                    d["line"].as_u64().unwrap(),
                    d["message"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            list,
            [
                (
                    "W006",
                    3,
                    "ABAP-FIX-043: parameter `IV_ID` is never used in method `GET`"
                ),
                ("W007", 7, "ABAP-FIX-044: variable `LV_COUNT` is never used"),
            ]
        );
        // they are no rewrites
        assert_eq!(v["rewrites"].as_array().unwrap().len(), 0);
        // without the rules nothing is reported
        let v = fix_doc(src, &[], None);
        assert_eq!(v["diagnostics"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn fix_rewrites_and_says_where() {
        let v = fix_doc(
            "IF a EQ b.\n  x = 1.\nENDIF.\nDATA: lv_a TYPE i.\n",
            &["ABAP-FIX-001", "ABAP-FIX-003"],
            None,
        );
        assert_eq!(v["status"], "formatted");
        assert_eq!(
            v["output"],
            "IF a = b.\n  x = 1.\nENDIF.\nDATA lv_a TYPE i.\n"
        );
        let rewrites = v["rewrites"].as_array().unwrap();
        let ids: Vec<_> = rewrites
            .iter()
            .map(|r| r["rule"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["ABAP-FIX-001", "ABAP-FIX-003"]);
        assert_eq!(rewrites[0]["line"], 1);
        assert_eq!(
            rewrites[0]["text"],
            "ABAP-FIX-001: comparison operator replaced"
        );
        assert_eq!(rewrites[1]["line"], 4);
    }

    #[test]
    fn fix_without_rules_only_formats() {
        let v = fix_doc("IF a EQ b.\nENDIF.\n", &[], None);
        assert_eq!(v["output"], "IF a EQ b.\nENDIF.\n");
        assert_eq!(v["rewrites"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn fix_says_what_does_not_run_at_the_release() {
        let src = "a = a + 1.\n";
        for (release, runs) in [(None, false), (Some("7.52"), false), (Some("7.54"), true)] {
            let v = fix_doc(src, &["ABAP-FIX-006"], release);
            let w102: Vec<_> = v["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|d| d["code"] == "W102")
                .collect();
            assert_eq!(w102.len(), usize::from(!runs), "{release:?}");
            assert_eq!(v["output"], if runs { "a += 1.\n" } else { src });
        }
        let v = fix_doc(src, &["ABAP-FIX-006"], None);
        assert_eq!(
            v["diagnostics"][0]["message"],
            "`ABAP-FIX-006` in `fix.rules` does not run: it needs `abap_release` 7.54 or later, and `abap_release` is not set"
        );
        assert!(v["diagnostics"][0]["line"].is_null());
    }

    #[test]
    fn the_note_of_a_rewrite_goes_below_its_whole_statement() {
        let v = fix_doc(
            "IF lv_first_condition_name EQ lv_second_condition_name AND lv_third_condition_name EQ lv_fourth_condition_name AND lv_fifth_one EQ lv_sixth_one.\n  x = 1.\nENDIF.\n",
            &["ABAP-FIX-001"],
            None,
        );
        let out = v["output"].as_str().unwrap();
        assert!(out.lines().count() > 3, "{out}");
        let first = &v["rewrites"][0];
        assert_eq!(first["line"], 1);
        let last = first["last"].as_u64().unwrap() as usize;
        assert!(
            last > 1 && out.lines().nth(last - 1).unwrap().ends_with('.'),
            "{out}"
        );
    }

    #[test]
    fn fix_rewrites_cds_annotations() {
        let v: serde_json::Value = serde_json::from_str(&fix_json(
            "@A.b.c: 1\n@A.b.d: 2\ndefine view entity Z as select from t { key a }\n",
            true,
            (120, 2, false, false),
            &["CDS-FIX-001", "ABAP-FIX-001"],
            None,
        ))
        .unwrap();
        assert_eq!(v["rewrites"][0]["rule"], "CDS-FIX-001");
        assert!(v["output"].as_str().unwrap().contains("@A.b: {"));
    }

    #[test]
    fn rules_come_from_the_registry_with_their_texts_and_releases() {
        let v: serde_json::Value = serde_json::from_str(&rules_json()).unwrap();
        let rules = v.as_array().unwrap();
        // ABAP-FIX-038 is in the registry only with the feature `cds-names`
        // of `origami_fix`, which the playground's build does not turn on
        // (docs/REWRITES.md, "ABAP-FIX-038 and ABAP-FIX-039: ABAP Cleaner
        // side"); the count is the one of the registry, 42 without it.
        let with_names = origami_fix::rule("ABAP-FIX-038").is_some();
        assert_eq!(rules.len(), 42 + usize::from(with_names));
        assert_eq!(rules.iter().any(|r| r["id"] == "ABAP-FIX-038"), with_names);
        assert!(
            rules
                .iter()
                .all(|r| r["text"].as_str().is_some_and(|t| !t.is_empty()))
        );
        let find = |id: &str| rules.iter().find(|r| r["id"] == id).unwrap();
        assert_eq!(find("ABAP-FIX-006")["min_release"], "7.54");
        assert_eq!(find("ABAP-FIX-034")["min_release"], "7.02");
        assert_eq!(find("ABAP-FIX-040")["min_release"], "7.02");
        assert_eq!(find("ABAP-FIX-041")["min_release"], "7.02");
        assert!(find("ABAP-FIX-042")["min_release"].is_null());
        assert_eq!(find("ABAP-FIX-045")["min_release"], "7.40");
        // the warning rules are in the list, for ABAP files, with no release
        for id in ["ABAP-FIX-043", "ABAP-FIX-044"] {
            assert!(find(id)["min_release"].is_null());
            assert_eq!(find(id)["kinds"][0], "abap");
        }
        assert!(find("ABAP-FIX-001")["min_release"].is_null());
        assert_eq!(find("CDS-FIX-001")["kinds"][0], "ddls");
    }

    #[test]
    fn ffi_fix_round_trip() {
        let (source, cfg) = (
            b"IF a EQ b.\nENDIF.\n".as_slice(),
            br#"{"rules":["ABAP-FIX-001"],"release":null}"#.as_slice(),
        );
        let (p, c) = (alloc(source.len()), alloc(cfg.len()));
        // SAFETY: `alloc(len)` returns at least `len` writable bytes.
        unsafe {
            std::ptr::copy_nonoverlapping(source.as_ptr(), p, source.len());
            std::ptr::copy_nonoverlapping(cfg.as_ptr(), c, cfg.len());
        }
        // SAFETY: both come from `alloc` with these lengths and hold those bytes.
        let res = unsafe { fix(p, source.len(), 0, 120, 2, 0, 0, c, cfg.len()) };
        let len = result_len();
        // SAFETY: `fix` returns `result_len()` initialized bytes at `res`.
        let json = unsafe { std::slice::from_raw_parts(res, len) }.to_vec();
        // SAFETY: `res` and `len` come from `fix` / `result_len`.
        unsafe { dealloc(res, len) };
        let v: serde_json::Value = serde_json::from_slice(&json).unwrap();
        assert_eq!(v["output"], "IF a = b.\nENDIF.\n");
        let len_of_rules = {
            let res = rules();
            let len = result_len();
            // SAFETY: as above, for `rules`.
            unsafe { dealloc(res, len) };
            len
        };
        assert!(len_of_rules > 1000);
    }
}
