// HTML for code, shared by the page (in the browser) and site/fill.mjs (in
// Node, at build time), so the page without scripting shows exactly what the
// page with scripting draws. Pure functions: strings in, strings out.

const ESC = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" };
export const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ESC[c]);

const STYLE = "https://github.com/nimble-123/origami/blob/main/docs/STYLE.md";
/** The rule's text fragment link in STYLE.md (or REWRITES.md for a rewrite rule). */
export const ruleHref = (rule) =>
  /-FIX-/.test(rule)
    ? `https://github.com/nimble-123/origami/blob/main/docs/REWRITES.md#:~:text=${encodeURIComponent(`${rule}:`)}`
    : `${STYLE}#:~:text=${encodeURIComponent(rule)}`;

/** Syntax classes for ABAP. Groups: 1 comment, 2 string, 3 number, 4 word. */
const ABAP_SYNTAX =
  /(^\*.*|".*)|('(?:[^'\n]|'')*'?|`(?:[^`\n]|``)*`?|\|(?:[^|\\\n]|\\.)*\|?)|\b(\d+)\b|(?<![-~>\w/%$])([A-Za-z_/%$][\w/%$]*(?:-[A-Za-z_][\w]*)*)/gm;

/** The page's own classes (style.css) and the UI fragments' (assets/ui). */
const PAGE = { kw: "kw", str: "str", num: "num", com: "com" };
const FRAGMENT = { kw: "k", str: "s", num: "n", com: "c" };

/** `keywords`: the upper-case words origami's ABAP parser knows (from
 * keywords.js). A word is colored as a keyword when it is in the list. */
export function paintHtml(text, keywords, cls = PAGE) {
  let out = "";
  let pos = 0;
  for (const m of text.matchAll(ABAP_SYNTAX)) {
    let c = m[1] ? cls.com : m[2] ? cls.str : m[3] ? cls.num : null;
    if (!c) {
      if (!keywords.has(m[4].toUpperCase())) continue;
      c = cls.kw;
    }
    out += esc(text.slice(pos, m.index)) + `<span class="${c}">${esc(m[0])}</span>`;
    pos = m.index + m[0].length;
  }
  return out + esc(text.slice(pos));
}

const linesOf = (text) => text.replace(/\n$/, "").split("\n");

/** The lines of a review result as rows: gutter number, code, and the `↳`
 * notes under the construct they explain. Lines origami broke get `.add`. */
export function codeRows(text, keywords, { notes = [], numbers = true } = {}) {
  const broken = new Set();
  const after = new Map();
  for (const n of notes) {
    for (let l = n.first; l <= n.last; l++) broken.add(l);
    if (!after.has(n.last)) after.set(n.last, []);
    after.get(n.last).push(n);
  }
  let html = "";
  linesOf(text).forEach((line, i) => {
    const n = i + 1;
    const cls = broken.has(n) ? "ln add" : "ln";
    html += `<span class="${cls}">${numbers ? `<span class="gut">${n}</span>` : ""}<span class="src">${paintHtml(line, keywords) || " "}</span></span>`;
    for (const note of after.get(n) ?? []) {
      const rule = note.rule ? `<a class="note-rule" href="${ruleHref(note.rule)}">${esc(note.rule)}</a>` : "";
      const rest = note.rule ? note.text.slice(note.rule.length) : note.text;
      html += `<span class="ln note">${numbers ? '<span class="gut"></span>' : ""}<span class="src"><span class="note-mark" aria-hidden="true">↳ </span>${rule}${esc(rest)}</span></span>`;
    }
  });
  return html;
}

/** The input's lines as rows; a line that does not appear in the output as
 * it is gets `.del`: origami changes it. */
export function inputRows(text, output, keywords) {
  const out = new Set(linesOf(output));
  return linesOf(text)
    .map((line, i) => `<span class="${out.has(line) ? "ln" : "ln del"}"><span class="gut">${i + 1}</span><span class="src">${paintHtml(line, keywords) || " "}</span></span>`)
    .join("");
}

/** The playground's output as app.js draws it: a row per line, the notes
 * under the line that ends their construct. */
export function outputRows(text, keywords, notes = []) {
  const broken = new Set();
  const after = new Map();
  for (const n of notes) {
    for (let l = n.first; l <= n.last; l++) broken.add(l);
    if (!after.has(n.last)) after.set(n.last, []);
    after.get(n.last).push(n);
  }
  let html = "";
  linesOf(text).forEach((line, i) => {
    const n = i + 1;
    html += `<div class="${broken.has(n) ? "ln broken" : "ln"}" data-n="${n}"><span>${paintHtml(line, keywords) || " "}</span></div>`;
    for (const note of after.get(n) ?? []) {
      const rest = note.rule ? note.text.slice(note.rule.length) : note.text;
      const rule = note.rule ? `<a href="${ruleHref(note.rule)}" target="_blank" rel="noopener">${esc(note.rule)}</a>` : "";
      html += `<p class="note ln-note"><span class="note-mark" aria-hidden="true">↳ </span><span>${rule}${esc(rest)}</span></p>`;
    }
  });
  return html;
}

/** A line diff (longest common subsequence): `=` a line kept, `-` a line of
 * `a` removed, `+` a line of `b` added; `i` and `j` are 1-based numbers. */
export function lineDiff(a, b) {
  const n = a.length;
  const m = b.length;
  const L = Array.from({ length: n + 1 }, () => new Array(m + 1).fill(0));
  for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--) L[i][j] = a[i] === b[j] ? L[i + 1][j + 1] + 1 : Math.max(L[i + 1][j], L[i][j + 1]);
  const ops = [];
  let i = 0;
  let j = 0;
  while (i < n || j < m) {
    if (i < n && j < m && a[i] === b[j]) ops.push({ t: "=", i: ++i, j: ++j });
    else if (j < m && (i === n || L[i][j + 1] >= L[i + 1][j])) ops.push({ t: "+", j: ++j });
    else ops.push({ t: "-", i: ++i });
  }
  return ops;
}

/** The lines of the review card (assets/ui/diff-review): the diff of the
 * sample against origami's output. The first statement that origami splits
 * from one line into several is the reviewed line, written as it was, with
 * origami's folded lines as the suggestion and its note as the comment; the
 * other changes are plain removed and added lines. Returns the HTML and the
 * counts before and after the suggestion is applied. */
export function reviewDiff(input, output, notes, keywords) {
  const a = linesOf(input);
  const b = linesOf(output);
  // Runs of changes, each split into statements: a removed line and the
  // added lines that hold the same words (origami only changes the layout).
  const flat = (s) => s.trim().replace(/\s+/g, " ").toLowerCase();
  const parts = [];
  let run = [];
  const flush = () => {
    const dels = run.filter((o) => o.t === "-");
    const adds = run.filter((o) => o.t === "+");
    let k = 0;
    for (const d of dels) {
      const want = flat(a[d.i - 1]);
      let e = k;
      let got = "";
      while (e < adds.length && got.length < want.length) got = flat(`${got} ${b[adds[e++].j - 1]}`);
      if (got === want) {
        parts.push({ del: d, adds: adds.slice(k, e) });
        k = e;
      } else parts.push({ del: d, adds: [] });
    }
    if (k < adds.length) parts.push({ del: null, adds: adds.slice(k) });
    run = [];
  };
  for (const op of lineDiff(a, b)) {
    if (op.t === "=") {
      flush();
      parts.push({ same: op });
    } else run.push(op);
  }
  flush();
  const target = parts.find((p) => p.del && p.adds.length > 1);
  if (!target) throw new Error("render.js: the sample has no line that origami splits");
  const ind = (s) => s.match(/^ */)[0];
  const code = (s) => {
    const sp = ind(s);
    const level = Math.min(3, Math.floor(sp.length / 2));
    return `<span class="ui-diff__code" data-i="${level}"><span class="ui-diff__ind">${sp}</span>${paintHtml(s.slice(sp.length), keywords, FRAGMENT)}</span>`;
  };
  const row = (cls, o, n, text) => `<div class="ui-diff__ln${cls ? ` ${cls}` : ""}"><i>${o ?? ""}</i><i>${n ?? ""}</i>${code(text)}</div>`;
  const first = target.adds[0].j;
  const note = notes.find((x) => x.first >= first && x.last <= target.adds.at(-1).j);
  let html = "";
  let add = 0;
  let del = 0;
  for (const p of parts) {
    if (p.same) {
      html += row("", p.same.i, p.same.j, a[p.same.i - 1]);
    } else if (p === target) {
      html += `<div class="ui-diff__ln is-target" data-diff-target><i>${p.del.i}</i><i>${first}</i>${code(a[p.del.i - 1])}</div>`;
      html += `<div class="ui-diff__sug" data-diff-sug>${p.adds.map((x) => row("is-add", null, x.j, b[x.j - 1])).join("")}</div>`;
      const msg = note ? `<code>${esc(note.rule)}</code>${esc(note.text.slice(note.rule.length))}` : "";
      html += `<div class="ui-diff__thread"><div class="ui-diff__by"><span class="ui-avatar" data-tone="4">or</span><span class="ui-diff__name">origami --review</span><span class="ui-spacer"></span><span class="ui-diff__act" data-diff-act><button class="ui-btn ui-btn--sm ui-diff__apply" type="button" tabindex="-1" data-diff-apply><span class="ui-diff__lbl">Apply</span><i class="ui-diff__spin" aria-hidden="true"></i></button><span class="ui-chip ui-diff__done"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="m4 8.4 2.6 2.6L12 5.4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>Applied</span></span></div><div class="ui-diff__msg">${msg}</div></div>`;
    } else {
      if (p.del) {
        del++;
        html += row("is-del", p.del.i, null, a[p.del.i - 1]);
      }
      for (const x of p.adds) {
        add++;
        html += row("is-add", null, x.j, b[x.j - 1]);
      }
    }
  }
  return {
    html,
    was: { add, del },
    now: { add: add + target.adds.length, del: del + 1 },
    hunk: `@@ -1,${a.length} +1,${b.length} @@`,
  };
}

/** The lines of a UI code fragment (assets/ui/code): `marks` maps a line
 * number to its note; the first one is the marked line. */
export function fragmentLines(text, keywords, marks = new Map()) {
  const first = [...marks.keys()][0];
  return linesOf(text)
    .map((line, i) => {
      const n = i + 1;
      const note = marks.get(n);
      const cls = n === first ? "ui-code__ln is-mark" : "ui-code__ln";
      const data = note && n !== first ? ` data-note="${esc(note)}"` : "";
      return `<span class="${cls}" data-n="${n}"${data}>${paintHtml(line, keywords, FRAGMENT)}</span>`;
    })
    .join("\n");
}
