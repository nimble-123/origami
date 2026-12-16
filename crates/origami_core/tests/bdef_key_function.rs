//! CDS-KEY-001 in behavior definitions: a RAP key function (`key function
//! name …;`, release 8.16) is an operation, not a `key` element, so the
//! other lines of its block keep their indentation.

use origami_core::{LanguageHint, Options, format};

fn fmt(path: &str, src: &str) -> String {
    let r = format(
        src.as_bytes(),
        &LanguageHint::Path(path.into()),
        &Options::default(),
    );
    String::from_utf8(r.output.expect("output")).unwrap()
}

#[test]
fn key_function_is_no_key_element() {
    let src = "managed implementation in class zbp unique;\n\
               strict ( 2 );\n\
               define behavior for zi_root alias root\n\
               persistent table ztab\n\
               lock master\n\
               authorization master ( instance )\n\
               {\n\
               create;\n\
               update;\n\
               key function GetByKey result [0..*] $self;\n\
               }\n";
    let expected = "managed implementation in class zbp unique;\n\
                    strict ( 2 );\n\
                    define behavior for zi_root alias root\n\
                    \x20 persistent table ztab\n\
                    \x20 lock master\n\
                    \x20 authorization master ( instance )\n\
                    {\n\
                    \x20 create;\n\
                    \x20 update;\n\
                    \x20 key function GetByKey result [0..*] $self;\n\
                    }\n";
    assert_eq!(fmt("z.bdef.asbdef", src), expected);
    assert_eq!(fmt("z.bdef.asbdef", expected), expected);
}

#[test]
fn element_named_function_stays_a_key_element() {
    let src = "define view entity zv as select from zt\n{\n  key function,\n  name\n}\n";
    let out = fmt("z.ddls.asddls", src);
    assert!(out.contains("\n  key function,\n"), "{out}");
    assert!(out.contains("\n      name\n"), "{out}");
}
