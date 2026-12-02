//! Converts ABAP Cleaner's name tables (`data/abap_cleaner_field_names.txt`,
//! `data/abap_cleaner_view_names.txt`; docs/REWRITES.md, ABAP-FIX-038,
//! "Data") into the form ABAP-FIX-038 and its check read, when the feature
//! `cds-names` is on: one file per table in `OUT_DIR`, of the same name with
//! the extension `.bin`, that holds the table's values as 64-bit numbers in
//! little-endian byte order, 8 bytes each, sorted in ascending order. A
//! value's upper 32 bits are the hash of a name, its lower 32 bits the case
//! bits; the hashes are unique, so the values are sorted by hash (as an
//! unsigned number) and a lookup is a binary search. Without the feature
//! nothing is written, and the tables are not in the build (the
//! WebAssembly playground).

use std::path::Path;

/// The tables and the number of values each holds (the third header line
/// of the resource, which the committed file replaces by its `#` line).
const TABLES: &[(&str, usize)] = &[
    ("abap_cleaner_field_names", 219_442),
    ("abap_cleaner_view_names", 159_191),
];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_FEATURE_CDS_NAMES").is_none() {
        return;
    }
    let out = std::env::var_os("OUT_DIR").expect("OUT_DIR is set for build scripts");
    for &(name, count) in TABLES {
        let path = Path::new("data").join(format!("{name}.txt"));
        println!("cargo::rerun-if-changed={}", path.display());
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
        let values = values(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(
            values.len(),
            count,
            "{}: the number of values",
            path.display()
        );
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        let bin = Path::new(&out).join(format!("{name}.bin"));
        std::fs::write(&bin, bytes)
            .unwrap_or_else(|e| panic!("cannot write {}: {e}", bin.display()));
    }
}

/// The values of a table file, sorted: a first line that starts with `#`,
/// then one value per line in 1 to 16 lower-case hexadecimal digits (ABAP
/// Cleaner writes them with Java's `Long.toHexString`, without leading
/// zeros). Each hash once; the case bits, approval bit 31 cleared, have
/// their highest set bit (the length of the name) at 1 to 30.
fn values(text: &str) -> Result<Vec<u64>, String> {
    let mut lines = text.lines();
    if !lines.next().is_some_and(|l| l.starts_with('#')) {
        return Err("the first line does not start with `#`".into());
    }
    let mut values = Vec::new();
    for (k, line) in lines.enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let hex = !line.is_empty()
            && line.len() <= 16
            && line.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if !hex {
            return Err(format!("line {}: `{line}` is no value", k + 2));
        }
        let v = u64::from_str_radix(line, 16).map_err(|e| format!("line {}: {e}", k + 2))?;
        let length = (v as u32 & 0x7fff_ffff).checked_ilog2();
        if !length.is_some_and(|n| (1..=30).contains(&n)) {
            return Err(format!("line {}: no length bit between 1 and 30", k + 2));
        }
        values.push(v);
    }
    values.sort_unstable();
    if let Some(w) = values.windows(2).find(|w| w[0] >> 32 == w[1] >> 32) {
        return Err(format!("the hash {:08x} is listed twice", w[0] >> 32));
    }
    Ok(values)
}
