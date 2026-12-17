//! `style = "cleaner"` (STYLE.md, "The cleaner style"): the files in
//! `tests/cleaner_style/` pair an input with the output of ABAP Cleaner
//! 1.29.2 (`abap_cleaner*.abap`, its layout profile, run with the comparison
//! harness of `scripts/abap-cleaner-compare`). The cleaner style must print
//! exactly that, and leave it unchanged.

use origami_core::{LanguageHint, Options, Style, format};
use std::path::Path;

fn cleaner(src: &[u8], name: &str) -> String {
    let mut o = Options::default();
    o.lang.style = Style::Cleaner;
    let r = format(src, &LanguageHint::Path(name.into()), &o);
    String::from_utf8(r.output.expect("output")).unwrap()
}

#[test]
fn cleaner_style_matches_abap_cleaner() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cleaner_style");
    for (input, expected) in [
        ("input.clas.abap", "abap_cleaner.clas.abap"),
        ("input2.clas.abap", "abap_cleaner2.clas.abap"),
    ] {
        let src = std::fs::read(dir.join(input)).unwrap();
        let want = std::fs::read_to_string(dir.join(expected)).unwrap();
        assert_eq!(cleaner(&src, input), want, "{input}");
        assert_eq!(cleaner(want.as_bytes(), expected), want, "{expected}");
    }
}

/// The aligned style keeps its own layout of the same input.
#[test]
fn aligned_style_differs_from_abap_cleaner_there() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cleaner_style");
    let src = std::fs::read(dir.join("input.clas.abap")).unwrap();
    let r = format(
        &src,
        &LanguageHint::Path("input.clas.abap".into()),
        &Options::default(),
    );
    // A checkout with CRLF line endings (Windows) gives CRLF output.
    let out = String::from_utf8(r.output.unwrap())
        .unwrap()
        .replace("\r\n", "\n");
    assert!(out.contains("    METHODS read_all\n      RETURNING VALUE(rt_all) TYPE ty_all.\n"));
    assert!(out.contains("      ENTITY demo\n        UPDATE FIELDS ( status )\n"));
    assert!(out.contains("         WHERE     status   = 'A'\n"));
}
