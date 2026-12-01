//! origami for the browser: a small C ABI over `origami_core::explain`, used
//! by the website playground (`site/`). No wasm-bindgen; JavaScript calls:
//!
//! 1. `alloc(len)` and writes the UTF-8 source into that buffer;
//! 2. `review(ptr, len, cds, width, indent, lower, compact)`; the source buffer is
//!    freed by this call;
//! 3. reads `result_len()` bytes at the returned pointer: a JSON document
//!    (see [`review_json`]); then `dealloc(result, result_len())`.
//!
//! `lex(ptr, len, cds)` works the same way and returns the tokens of a source
//! (see [`lex_json`]), so the page can show them and compare them the way the
//! self-check does.
//!
//! `fix(ptr, len, cds, width, indent, lower, compact, cfg_ptr, cfg_len)` is
//! `review` for `origami fix` (see [`fix_json`]): `cfg` is a second buffer
//! from `alloc` with the UTF-8 JSON `{"rules": ["ABAP-FIX-001", ...],
//! "release": "7.58" | null}`. `rules()` takes no input and returns the
//! rewrite rules (see [`rules_json`]).
//!
//! The core does no I/O, so nothing else is needed. A panic aborts the
//! instance (wasm32 has no unwinding); the page then starts a new one.

use origami_core::{
    Case, FormatResult, LanguageHint, Note, Options, Reported, Status, Style, explain,
};
use origami_syntax::{Language, SourceText};
use serde_json::{Value, json};
use std::cell::Cell;

#[cfg(feature = "fix")]
pub mod rewrite;

thread_local! {
    static RESULT_LEN: Cell<usize> = const { Cell::new(0) };
}

pub(crate) fn hint_of(cds: bool) -> LanguageHint {
    if cds {
        LanguageHint::CdsFamily
    } else {
        LanguageHint::StdinPath("playground.prog.abap".into())
    }
}

pub(crate) fn options_of(width: u16, indent: u8, lower: bool, compact: bool) -> Options {
    let mut opts = Options::default();
    opts.lang.line_width = width;
    opts.lang.indent_width = indent;
    opts.lang.abap_keyword_case = if lower { Case::Lower } else { Case::Upper };
    opts.lang.style = if compact {
        Style::Compact
    } else {
        Style::Aligned
    };
    opts
}

pub(crate) fn diagnostic_json(d: &Reported) -> Value {
    json!({
        "code": d.code.as_str(),
        "severity": format!("{:?}", d.severity).to_lowercase(),
        "message": d.message,
        "line": d.range.start.line,
        "column": d.range.start.column,
    })
}

/// The JSON of a result, for `review` and `fix` alike.
pub(crate) fn result_json(result: &FormatResult, notes: &[Note]) -> Value {
    let status = match result.status {
        Status::Formatted => "formatted",
        Status::Unchanged => "unchanged",
        Status::Error => "error",
        Status::Skipped => "skipped",
    };
    let diagnostics: Vec<_> = result.diagnostics.iter().map(diagnostic_json).collect();
    let notes: Vec<_> = notes
        .iter()
        .map(|n| {
            json!({
                "first": n.lines.start(),
                "last": n.lines.end(),
                "rule": n.rule,
                "text": n.text,
            })
        })
        .collect();
    json!({
        "status": status,
        "changed": result.changed,
        "output": result.output.as_deref().map(|o| String::from_utf8_lossy(o).into_owned()),
        "language": result.language.map(|l| l.as_str()),
        "diagnostics": diagnostics,
        "notes": notes,
    })
}

/// Formats `source` and returns the result with its line-break notes as JSON:
/// `{status, changed, output, language, diagnostics: [{code, severity,
/// message, line, column}], notes: [{first, last, rule, text}]}`.
pub fn review_json(
    source: &str,
    cds: bool,
    width: u16,
    indent: u8,
    lower: bool,
    compact: bool,
) -> String {
    let opts = options_of(width, indent, lower, compact);
    let e = explain(source.as_bytes(), &hint_of(cds), &opts, &[]);
    result_json(&e.result, &e.notes).to_string()
}

/// The tokens of `source` as the self-check sees them, as JSON:
/// `{status: "ok", tokens: [{start, end, class, glued}], comments: [{start,
/// end}]}` with byte offsets into the UTF-8 source, or `{status: "error",
/// message, offset}` when it does not lex. `class` is `word`, `literal`,
/// `pragma`, `verbatim` (AMDP, native SQL, macro bodies) or `punct`. ABAP,
/// or with `cds` the CDS family (lexed as a data definition).
pub fn lex_json(source: &str, cds: bool) -> String {
    let src = SourceText::from_normalized(source);
    let lexed = if cds {
        origami_cds::lex(&src, Language::Ddls)
    } else {
        origami_abap::lex(&src)
    };
    let stream = match lexed {
        Ok(s) => s,
        Err(d) => {
            return json!({
                "status": "error",
                "message": d.message,
                "offset": d.start,
            })
            .to_string();
        }
    };
    let class = |kind: u16| -> &'static str {
        if cds {
            use origami_cds::kinds as k;
            match kind {
                k::STRING => "literal",
                k::IDENT | k::DOLLAR_IDENT | k::ENUM_VALUE | k::NUMBER => "word",
                _ => "punct",
            }
        } else {
            use origami_abap::kinds as k;
            match kind {
                k::WORD => "word",
                k::CHAR_LITERAL
                | k::STRING_LITERAL
                | k::TEMPLATE_FULL
                | k::TEMPLATE_HEAD
                | k::TEMPLATE_MIDDLE
                | k::TEMPLATE_TAIL => "literal",
                k::PRAGMA => "pragma",
                k::OPAQUE => "verbatim",
                _ => "punct",
            }
        }
    };
    let tokens: Vec<_> = stream
        .tokens
        .iter()
        .map(|t| json!({"start": t.start, "end": t.end, "class": class(t.kind), "glued": t.glued}))
        .collect();
    let comments: Vec<_> = stream
        .trivia
        .iter()
        .filter(|t| t.is_comment())
        .map(|t| json!({"start": t.start, "end": t.end}))
        .collect();
    json!({"status": "ok", "tokens": tokens, "comments": comments}).to_string()
}

/// Hands a JSON result to JavaScript as a boxed slice: capacity == length,
/// which `dealloc(ptr, result_len())` relies on.
pub(crate) fn into_result(json: String) -> *mut u8 {
    let mut out = json.into_bytes();
    if out.is_empty() {
        // Not reachable (the JSON is never empty); keeps `alloc_len` honest.
        out.push(b' ');
    }
    let out = out.into_boxed_slice();
    RESULT_LEN.with(|l| l.set(out.len()));
    Box::into_raw(out).cast::<u8>()
}

/// The size of the allocation behind a buffer of `len` bytes: at least one
/// byte, so that every buffer has a real allocation.
fn alloc_len(len: usize) -> usize {
    len.max(1)
}

/// A zeroed buffer of `len` bytes for JavaScript to fill. Buffers are boxed
/// slices, so the allocation is exactly `len.max(1)` bytes and [`dealloc`]
/// can rebuild it from the pointer and length alone.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; alloc_len(len)].into_boxed_slice()).cast::<u8>()
}

/// Takes ownership of a buffer from [`alloc`] or [`review`] again.
///
/// # Safety
/// `ptr` and `len` must come from `alloc(len)` or from `review` /
/// `result_len`, and the buffer must not be used afterwards.
pub(crate) unsafe fn take_buffer(ptr: *mut u8, len: usize) -> Box<[u8]> {
    // SAFETY: the caller passes a pointer and length from `alloc` or
    // `review`; both leak a `Box<[u8]>` of exactly `alloc_len(len)` bytes.
    unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, alloc_len(len))) }
}

/// Frees a buffer from [`alloc`] or [`review`].
///
/// # Safety
/// `ptr` and `len` must come from `alloc(len)` or from `review` /
/// `result_len`, and the buffer must not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    // SAFETY: forwarded from the caller.
    drop(unsafe { take_buffer(ptr, len) });
}

/// Length of the last result of [`review`].
#[unsafe(no_mangle)]
pub extern "C" fn result_len() -> usize {
    RESULT_LEN.with(Cell::get)
}

/// Formats the `len` bytes at `ptr` (frees them) and returns a pointer to the
/// JSON result; its length is `result_len()`.
///
/// # Safety
/// `ptr` must come from `alloc(len)` and hold `len` initialized bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn review(
    ptr: *mut u8,
    len: usize,
    cds: u32,
    width: u32,
    indent: u32,
    lower: u32,
    compact: u32,
) -> *mut u8 {
    // SAFETY: `ptr` comes from `alloc(len)` and JavaScript wrote `len` bytes.
    let input = unsafe { take_buffer(ptr, len) };
    let source = String::from_utf8_lossy(&input[..len]);
    let width = u16::try_from(width).unwrap_or(120);
    let indent = u8::try_from(indent).unwrap_or(2);
    into_result(review_json(
        &source,
        cds != 0,
        width,
        indent,
        lower != 0,
        compact != 0,
    ))
}

/// Lexes the `len` bytes at `ptr` (frees them) and returns a pointer to the
/// JSON result of [`lex_json`]; its length is `result_len()`.
///
/// # Safety
/// `ptr` must come from `alloc(len)` and hold `len` initialized bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lex(ptr: *mut u8, len: usize, cds: u32) -> *mut u8 {
    // SAFETY: `ptr` comes from `alloc(len)` and JavaScript wrote `len` bytes.
    let input = unsafe { take_buffer(ptr, len) };
    let source = String::from_utf8_lossy(&input[..len]);
    into_result(lex_json(&source, cds != 0))
}

#[cfg(test)]
mod tests {
    use super::{alloc, dealloc, lex, lex_json, result_len, review, review_json};

    #[test]
    fn formats_and_explains() {
        let v: serde_json::Value = serde_json::from_str(&review_json(
            "lv_a = 1. lv_b = 2.\n",
            false,
            120,
            2,
            false,
            false,
        ))
        .unwrap();
        assert_eq!(v["status"], "formatted");
        assert_eq!(v["output"], "lv_a = 1.\nlv_b = 2.\n");
        assert_eq!(v["notes"][0]["rule"], "ABAP-STMT-001");
    }

    #[test]
    fn reports_errors() {
        let v: serde_json::Value =
            serde_json::from_str(&review_json("lv_a = 1\n", false, 120, 2, false, false)).unwrap();
        assert_eq!(v["status"], "error");
        assert_eq!(v["diagnostics"][0]["code"], "E003");
        assert!(v["output"].is_null());
    }

    /// Runs the FFI the way the page does: alloc, write, review, read, dealloc.
    fn ffi_review(source: &[u8], cds: u32) -> serde_json::Value {
        let ptr = alloc(source.len());
        // SAFETY: `alloc(len)` returns at least `len` writable bytes.
        unsafe { std::ptr::copy_nonoverlapping(source.as_ptr(), ptr, source.len()) };
        // SAFETY: `ptr` comes from `alloc(source.len())` and holds those bytes.
        let res = unsafe { review(ptr, source.len(), cds, 120, 2, 0, 0) };
        let len = result_len();
        // SAFETY: `review` returns `result_len()` initialized bytes at `res`.
        let json = unsafe { std::slice::from_raw_parts(res, len) }.to_vec();
        // SAFETY: `res` and `len` come from `review` / `result_len`.
        unsafe { dealloc(res, len) };
        serde_json::from_slice(&json).unwrap()
    }

    #[test]
    fn ffi_round_trip() {
        let v = ffi_review(b"lv_a = 1. lv_b = 2.\n", 0);
        assert_eq!(v["status"], "formatted");
        assert_eq!(v["output"], "lv_a = 1.\nlv_b = 2.\n");
        let v = ffi_review(
            b"@EndUserText.label: 'x'\ndefine view entity Z as select from t { key a }\n",
            1,
        );
        assert_eq!(v["language"], "ddls");
    }

    #[test]
    fn ffi_empty_and_invalid_input() {
        // Zero bytes still get a real allocation; invalid UTF-8 is replaced.
        assert_eq!(ffi_review(b"", 0)["status"], "unchanged");
        let _ = ffi_review(b"lv_a = '\xff\xfe'.\n", 0);
    }

    #[test]
    fn lexes_tokens_and_comments() {
        let v: serde_json::Value =
            serde_json::from_str(&lex_json("lv_a = 'x'. \"note\nlv_b = 1 ##NEEDED.\n", false))
                .unwrap();
        assert_eq!(v["status"], "ok");
        let classes: Vec<_> = v["tokens"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["class"].as_str().unwrap())
            .collect();
        assert_eq!(
            classes,
            [
                "word", "word", "literal", "punct", "word", "word", "word", "pragma", "punct"
            ]
        );
        assert_eq!(v["tokens"][3]["glued"], true);
        assert_eq!(v["comments"][0]["start"], 12);
        let v: serde_json::Value = serde_json::from_str(&lex_json(
            "define view entity Z as select from t { key a }\n",
            true,
        ))
        .unwrap();
        assert_eq!(v["status"], "ok");
        let v: serde_json::Value = serde_json::from_str(&lex_json("lv_a = 'x\n", false)).unwrap();
        assert_eq!(v["status"], "error");
    }

    #[test]
    fn ffi_lex_round_trip() {
        let source = b"lv_a = 1.\n";
        let ptr = alloc(source.len());
        // SAFETY: `alloc(len)` returns at least `len` writable bytes.
        unsafe { std::ptr::copy_nonoverlapping(source.as_ptr(), ptr, source.len()) };
        // SAFETY: `ptr` comes from `alloc(source.len())` and holds those bytes.
        let res = unsafe { lex(ptr, source.len(), 0) };
        let len = result_len();
        // SAFETY: `lex` returns `result_len()` initialized bytes at `res`.
        let json = unsafe { std::slice::from_raw_parts(res, len) }.to_vec();
        // SAFETY: `res` and `len` come from `lex` / `result_len`.
        unsafe { dealloc(res, len) };
        let v: serde_json::Value = serde_json::from_slice(&json).unwrap();
        assert_eq!(v["tokens"].as_array().unwrap().len(), 4);
    }

    #[test]
    fn alloc_dealloc_match_for_many_sizes() {
        for len in [0, 1, 2, 7, 8, 63, 64, 65, 1000, 4096, 100_000] {
            let p = alloc(len);
            // SAFETY: the buffer has at least `len` bytes; freed with the same `len`.
            unsafe {
                std::ptr::write_bytes(p, 0xAB, len);
                dealloc(p, len);
            }
        }
    }
}
