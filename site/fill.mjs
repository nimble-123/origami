// Fills the code the website shows without scripting into site/dist: every
// formatted line comes from origami itself, never from hand. site/build.sh
// runs it after building origami.wasm:
//   node site/fill.mjs site/dist
// The inputs: the sample class site/samples/zcl_flight_check.clas.abap (with
// its origami.toml) and the playground's first example (samples.js). With
// scripting, the page computes the hero and the playground live from the same
// samples and origami.wasm.
// Markers in index.html: <!-- fill:NAME --> … <!-- /fill -->, and the
// playground's <textarea id="pg-input">, whose text cannot hold a marker.

import { readFile, writeFile } from "node:fs/promises";
import { codeRows, esc, fragmentLines, inputRows, lineDiff, outputRows, paintHtml, reviewDiff } from "./render.js";
import { CHANGED_LINE, FORMAT_EXAMPLES, PHONE_WIDTH, SAMPLE_WIDTH } from "./samples.js";

const dist = process.argv[2] ?? "site/dist";
const here = new URL(".", import.meta.url);
const { instance } = await WebAssembly.instantiate(await readFile(`${dist}/origami.wasm`), {});
const w = instance.exports;
function call(fn, source, ...args) {
  const bytes = new TextEncoder().encode(source);
  const ptr = w.alloc(bytes.length);
  new Uint8Array(w.memory.buffer, ptr, bytes.length).set(bytes);
  const res = w[fn](ptr, bytes.length, ...args);
  const len = w.result_len();
  const json = new TextDecoder().decode(new Uint8Array(w.memory.buffer, res, len));
  w.dealloc(res, len);
  return JSON.parse(json);
}
// review(source, cds, width, indent, lower, compact)
const review = (source, width) => call("review", source, 0, width, 2, 0, 0);

const kwSrc = await readFile(`${dist}/keywords.js`, "utf8");
const keywords = new Set(kwSrc.match(/abap: "([^"]*)"/)[1].split(" ").filter(Boolean));

const sample = await readFile(new URL("samples/zcl_flight_check.clas.abap", here), "utf8");
const hero = review(sample, SAMPLE_WIDTH);
const heroPhone = review(sample, PHONE_WIDTH);
const example = FORMAT_EXAMPLES.call;
const pg = review(example.text, 120);
for (const [name, r] of [["sample", hero], ["sample at the phone's width", heroPhone], ["playground example", pg]]) {
  if (r.output == null) throw new Error(`fill.mjs: origami did not format the ${name}`);
}

// The review card: the sample against origami's output (as `origami --review`
// shows it), the first split statement as the reviewed line.
const diff = reviewDiff(sample, hero.output, hero.notes, keywords);
const reviewHtml = `<div class="ui ui-panel ui-diff" data-ui="diff-review">
  <div class="ui-diff__head">
    <span class="ui-diff__path"><b>zcl_flight_check.clas.abap</b></span>
    <span class="ui-spacer"></span>
    <span class="ui-diff__stat"><b class="is-add"><span class="ui-diff__was">+${diff.was.add}</span><span class="ui-diff__now">+${diff.now.add}</span></b><b class="is-del"><span class="ui-diff__was">&minus;${diff.was.del}</span><span class="ui-diff__now">&minus;${diff.now.del}</span></b></span>
  </div>
  <div class="ui-diff__hunk"><span>${diff.hunk}</span> <em class="ui-diff__sig">METHOD check</em></div>
  <div class="ui-diff__lines">${diff.html}</div>
</div>`;

// The "--changed main" card: what `origami --lines 5:5` prints. origami
// formats the whole file, then keeps only the changes that touch the line;
// a change is a run of removed and added lines.
const a = sample.replace(/\n$/, "").split("\n");
const b = hero.output.replace(/\n$/, "").split("\n");
const partial = [];
let run = [];
const flush = () => {
  const keep = run.some((op) => op.t === "-" && op.i === CHANGED_LINE);
  for (const op of run) {
    if (keep && op.t === "+") partial.push(b[op.j - 1]);
    if (!keep && op.t === "-") partial.push(a[op.i - 1]);
  }
  run = [];
};
for (const op of lineDiff(a, b)) {
  if (op.t === "=") {
    flush();
    partial.push(a[op.i - 1]);
  } else run.push(op);
}
flush();
const ifLine = partial.findIndex((l) => /^\s*IF\s/.test(l)) + 1;
const keptLine = partial.findIndex((l, i) => a.includes(l) && !b.includes(l) && i > ifLine - 1) + 1;
if (!ifLine || !keptLine) throw new Error("fill.mjs: the --changed card found no folded IF or no line left as written");
const ifNote = hero.notes.find((n) => n.rule === "ABAP-COND-001");
const changedHtml = fragmentLines(
  partial.join("\n"),
  keywords,
  new Map([
    [ifLine, `Changed since main: split before AND (${ifNote ? ifNote.rule : "ABAP-COND-001"})`],
    [keptLine, "Not changed since main: left as written"],
  ]),
);

const fills = {
  "hero-in": inputRows(sample, hero.output, keywords),
  "hero-out": codeRows(hero.output, keywords, { notes: hero.notes }),
  "hero-out-phone": codeRows(heroPhone.output, keywords, { notes: heroPhone.notes }),
  review: reviewHtml,
  "changed-code": changedHtml,
  "pg-highlight": `${paintHtml(example.text, keywords)}\n`,
  "pg-output": outputRows(pg.output, keywords, pg.notes),
  "pg-status": `Formatted by origami at width 120: ${pg.notes.length} line ${pg.notes.length === 1 ? "break" : "breaks"} with a note.`,
};

const file = `${dist}/index.html`;
let html = await readFile(file, "utf8");
for (const [name, value] of Object.entries(fills)) {
  const re = new RegExp(`(<!-- fill:${name} -->)[\\s\\S]*?(<!-- /fill -->)`, "g");
  if (!re.test(html)) throw new Error(`fill.mjs: no marker fill:${name} in index.html`);
  html = html.replace(re, (_, x, y) => x + value + y);
}
const area = /(<textarea id="pg-input"[^>]*>)(<\/textarea>)/;
if (!area.test(html)) throw new Error('fill.mjs: no empty <textarea id="pg-input"> in index.html');
html = html.replace(area, (_, x, y) => x + esc(example.text) + y);
await writeFile(file, html);
console.log(`fill.mjs: ${Object.keys(fills).length + 1} views filled from origami.wasm`);
