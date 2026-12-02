// Smoke test of the origami.wasm C ABI (alloc -> review -> dealloc), the way
// site/worker.js calls it, and of origami-fix.wasm (fix, rules), the second
// module the playground loads for Fix mode. Plain Node, no dependencies.
//   node crates/origami_wasm/tests/smoke.mjs [origami.wasm [origami-fix.wasm]]
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const wasmPath =
  process.argv[2] ??
  new URL("../../../target/wasm32-unknown-unknown/release/origami_wasm.wasm", import.meta.url);
const { instance } = await WebAssembly.instantiate(await readFile(wasmPath), {});
const wasm = instance.exports;
for (const name of ["memory", "alloc", "dealloc", "review", "lex", "result_len"]) {
  assert.ok(name in wasm, `missing export: ${name}`);
}

function review(source, { cds = false, width = 120, indent = 2, lower = false, compact = false } = {}) {
  const bytes = new TextEncoder().encode(source);
  const ptr = wasm.alloc(bytes.length);
  new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
  const res = wasm.review(ptr, bytes.length, cds ? 1 : 0, width, indent, lower ? 1 : 0, compact ? 1 : 0);
  const len = wasm.result_len();
  const json = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, res, len));
  wasm.dealloc(res, len);
  return JSON.parse(json);
}

// ABAP: two statements on one line are split, with a note naming the rule.
let r = review("lv_a = 1. lv_b = 2.\n");
assert.equal(r.status, "formatted");
assert.equal(r.output, "lv_a = 1.\nlv_b = 2.\n");
assert.equal(r.notes[0].rule, "ABAP-STMT-001");

// Structural error: no output, a diagnostic.
r = review("lv_a = 1\n");
assert.equal(r.status, "error");
assert.equal(r.output, null);
assert.equal(r.diagnostics[0].code, "E003");

// CDS.
r = review("define view entity Z as select from t { key a, b }\n", { cds: true });
assert.equal(r.language, "ddls");

// The tokens the self-check compares, with byte offsets and a class.
function lex(source, cds = false) {
  const bytes = new TextEncoder().encode(source);
  const ptr = wasm.alloc(bytes.length);
  new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
  const res = wasm.lex(ptr, bytes.length, cds ? 1 : 0);
  const len = wasm.result_len();
  const json = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, res, len));
  wasm.dealloc(res, len);
  return JSON.parse(json);
}
let t = lex("lv_a = 'x'. \"note\n");
assert.equal(t.status, "ok");
assert.deepEqual(t.tokens.map((x) => x.class), ["word", "word", "literal", "punct"]);
assert.deepEqual([t.tokens[0].start, t.tokens[0].end], [0, 4]);
assert.equal(t.comments.length, 1);
assert.equal(lex("define view entity Z as select from t { key a }\n", true).status, "ok");
assert.equal(lex("lv_a = 'x\n").status, "error");
const lexBefore = wasm.memory.buffer.byteLength;
for (let i = 0; i < 2000; i++) lex("lv_a = 1. lv_b = 2.\n");
assert.ok(wasm.memory.buffer.byteLength <= lexBefore + 65536 * 4, "lex leaks a buffer");

// Empty input, then many round trips: every buffer is freed, memory stays flat.
assert.equal(review("").status, "unchanged");
review("lv_a = 1. lv_b = 2.\n");
const before = wasm.memory.buffer.byteLength;
for (let i = 0; i < 2000; i++) review("lv_a = 1. lv_b = 2.\n");
const after = wasm.memory.buffer.byteLength;
assert.ok(after <= before + 65536 * 4, `memory grew from ${before} to ${after}: a buffer leaks`);

// origami-fix.wasm: everything above, and origami fix. The first module has no
// `fix`: the page's first load stays small. (Without the second path, the
// default build of the crate is tested, which has it.)
if (process.argv[3]) {
  assert.ok(!("fix" in wasm) && !("rules" in wasm), "origami.wasm must not export fix or rules");
  const w = (await WebAssembly.instantiate(await readFile(process.argv[3]), {})).instance.exports;
  for (const name of ["memory", "alloc", "dealloc", "review", "lex", "fix", "rules", "result_len"]) {
    assert.ok(name in w, `origami-fix.wasm: missing export: ${name}`);
  }
  const take = (res) => {
    const len = w.result_len();
    const json = new TextDecoder().decode(new Uint8Array(w.memory.buffer, res, len));
    w.dealloc(res, len);
    return JSON.parse(json);
  };
  const put = (text) => {
    const bytes = new TextEncoder().encode(text);
    const ptr = w.alloc(bytes.length);
    new Uint8Array(w.memory.buffer, ptr, bytes.length).set(bytes);
    return [ptr, bytes.length];
  };
  const fix = (source, rules, release = null, cds = false) =>
    take(w.fix(...put(source), cds ? 1 : 0, 120, 2, 0, 0, ...put(JSON.stringify({ rules, release }))));

  const list = take(w.rules());
  assert.equal(list.length, 39);
  // ABAP-FIX-038 and its tables are behind the cargo feature `cds-names`, which the playground's build leaves off.
  assert.ok(!list.some((r) => r.id === "ABAP-FIX-038"), "the playground has no ABAP-FIX-038");
  assert.ok(list.every((r) => r.text && Array.isArray(r.kinds)), "every rule has a text and kinds");
  assert.equal(list.find((r) => r.id === "ABAP-FIX-006").min_release, "7.54");
  assert.equal(list.find((r) => r.id === "ABAP-FIX-001").min_release, null);

  // A rewrite, with its rule ID and line; the output is formatted.
  let f = fix("IF a EQ b.\n  x = 1.\nENDIF.\n", ["ABAP-FIX-001"]);
  assert.equal(f.output, "IF a = b.\n  x = 1.\nENDIF.\n");
  assert.equal(f.rewrites[0].rule, "ABAP-FIX-001");
  assert.equal(f.rewrites[0].line, 1);
  assert.equal(f.rewrites[0].text, "ABAP-FIX-001: comparison operator replaced");
  // No rule: only layout.
  f = fix("IF a EQ b.\nENDIF.\n", []);
  assert.equal(f.output, "IF a EQ b.\nENDIF.\n");
  assert.equal(f.rewrites.length, 0);
  // A rule that needs a later release does not run: W102.
  f = fix("a = a + 1.\n", ["ABAP-FIX-006"], "7.52");
  assert.equal(f.output, "a = a + 1.\n");
  assert.equal(f.diagnostics[0].code, "W102");
  assert.equal(fix("a = a + 1.\n", ["ABAP-FIX-006"], "7.54").output, "a += 1.\n");
  // A warning rule reports a diagnostic and changes nothing.
  const unused = "FORM f.\n  DATA lv_a TYPE i.\n  WRITE 1.\nENDFORM.\n";
  f = fix(unused, ["ABAP-FIX-044"]);
  assert.equal(f.output, fix(unused, []).output);
  assert.equal(f.rewrites.length, 0);
  assert.equal(f.diagnostics[0].code, "W007");
  assert.equal(f.diagnostics[0].line, 2);
  assert.equal(f.diagnostics[0].message, "ABAP-FIX-044: variable `LV_A` is never used");
  assert.equal(fix(unused, []).diagnostics.length, 0);
  // CDS.
  f = fix("@A.b.c: 1\n@A.b.d: 2\ndefine view entity Z as select from t { key a }\n", ["CDS-FIX-001"], null, true);
  assert.equal(f.rewrites[0].rule, "CDS-FIX-001");
  // Every buffer is freed.
  const fixBefore = w.memory.buffer.byteLength;
  for (let i = 0; i < 2000; i++) fix("IF a EQ b.\nENDIF.\n", ["ABAP-FIX-001"]);
  assert.ok(w.memory.buffer.byteLength <= fixBefore + 65536 * 4, "fix leaks a buffer");
}

console.log("origami.wasm smoke test passed");
