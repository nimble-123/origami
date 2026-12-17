// origami website, the entry module: entrances, the light on the tiles, copy
// buttons, tabs, the playground, the install tabs, the live speed
// measurement and the closing crane; the hero (hero.js) and the chapters
// (chapters.js). One worker formats for all of them (format.js, worker.js).

import {
  $,
  REPO,
  RUN_TIMEOUT_MS,
  announce,
  cancelAnnounce,
  formatMs,
  formatter,
  paint,
  reduceMotion,
  request,
  startWorker,
  submit,
} from "./format.js";
import { hero } from "./hero.js";
import { chapters } from "./chapters.js";
import { FIX_EXAMPLES } from "./samples.js";

for (const a of document.querySelectorAll("[data-repo-path]")) {
  a.href = `${REPO}/blob/main/${a.dataset.repoPath}`;
}

// ---- copy buttons ---------------------------------------------------------

for (const b of document.querySelectorAll("[data-copy]")) {
  const label = b.getAttribute("aria-label");
  let reset = 0;
  b.addEventListener("click", async () => {
    const src = document.querySelector(b.dataset.copy);
    const isText = b.classList.contains("text");
    let ok = true;
    try {
      await navigator.clipboard.writeText(src.textContent);
    } catch {
      ok = false;
    }
    clearTimeout(reset);
    b.classList.toggle("done", ok);
    b.classList.toggle("failed", !ok);
    if (isText) {
      b.textContent = ok ? "Copied" : "Copy failed";
      b.setAttribute("aria-label", ok ? "Copied" : "Copy failed");
    }
    announce(ok ? "Copied to the clipboard." : "Copying failed. Select the text and copy it by hand.");
    reset = setTimeout(() => {
      b.classList.remove("done", "failed");
      if (isText) {
        b.textContent = "Copy";
        b.setAttribute("aria-label", label);
      }
    }, 1600);
  });
}

// ---- tabs (playground panes, install) -----------------------------------------

/** Arrow keys, Home and End move between the tabs and select them. */
function tabKeys(tabs, select) {
  tabs.forEach((tab, i) => {
    tab.addEventListener("click", () => select(i));
    tab.addEventListener("keydown", (e) => {
      const n = tabs.length;
      const j = { ArrowRight: (i + 1) % n, ArrowLeft: (i - 1 + n) % n, Home: 0, End: n - 1 }[e.key];
      if (j == null) return;
      e.preventDefault();
      select(j);
      tabs[j].focus();
    });
  });
}

// ---- playground -------------------------------------------------------------

const EXAMPLES = {
  call: {
    lang: "abap",
    text: `CLASS zcl_flight_check DEFINITION PUBLIC FINAL CREATE PUBLIC.
  PUBLIC SECTION.
    METHODS check IMPORTING is_flight TYPE sflight iv_mode TYPE c DEFAULT 'A' iv_strict TYPE abap_bool DEFAULT abap_false RETURNING VALUE(rv_ok) TYPE abap_bool.
ENDCLASS.

CLASS zcl_flight_check IMPLEMENTATION.
  METHOD check.
    DATA(ls_rule) = zcl_flight_rules=>get( iv_carrier = is_flight-carrid iv_connection = is_flight-connid iv_date = sy-datum iv_mode = iv_mode ).
    data lv_count type i. lv_count = lines( ls_rule-exceptions ).
    if ls_rule-active = abap_true and lv_count = 0 and is_flight-seatsmax > is_flight-seatsocc and ( iv_mode <> 'X' or iv_strict = abap_false ).
      rv_ok = abap_true.
    endif.
  ENDMETHOD.
ENDCLASS.
`,
  },
  sql: {
    lang: "abap",
    text: `REPORT zflights.
SELECT carrid, connid, fldate, price, currency FROM sflight WHERE carrid = @p_carr AND fldate >= @sy-datum ORDER BY fldate INTO TABLE @DATA(lt_flights).
UPDATE zflight_stats SET last_run = @sy-datum, flights = @( lines( lt_flights ) ) WHERE carrid = @p_carr AND connid = @p_conn.
LOOP AT lt_flights INTO DATA(ls_flight) WHERE price > 1000. WRITE: / ls_flight-carrid, ls_flight-connid, ls_flight-price. ENDLOOP.
`,
  },
  cds: {
    lang: "cds",
    text: `@AbapCatalog.viewEnhancementCategory: [#NONE] @AccessControl.authorizationCheck: #CHECK
@EndUserText.label: 'Flights with price class'
define view entity ZI_FlightPrice as select from sflight association [0..1] to ZI_Carrier as _Carrier on $projection.carrid = _Carrier.carrid {
key carrid, key connid, key fldate,
price, currency,
case when price > 1000 then 'expensive' when price > 500 then 'medium' else 'cheap' end as price_class,
_Carrier
}
`,
  },
  ...FIX_EXAMPLES,
};

const input = $("pg-input");
const highlight = $("pg-highlight");
const output = $("pg-output");
const outputText = $("pg-output-text");
const status = $("pg-status");
const copyButton = $("pg-copy");

// A finished run is announced to screen readers only after this pause, so
// typing is not interrupted by a message per keystroke.
const ANNOUNCE_PAUSE_MS = 1500;
const LOAD_ERROR = "The playground could not load origami.wasm. Install origami to try it locally.";
// Files larger than this are not opened: the playground is for trying origami.
const FILE_MAX = 5_000_000;

let timedOut = null; // the request that hit the timeout; not run again until it changes

function ruleLink(text, rule) {
  const span = document.createElement("span");
  if (!rule) {
    span.textContent = text;
    return span;
  }
  const a = document.createElement("a");
  // A rewrite rule is specified in REWRITES.md, under the heading "ID: title".
  a.href = /-FIX-/.test(rule)
    ? `${REPO}/blob/main/docs/REWRITES.md#:~:text=${encodeURIComponent(`${rule}:`)}`
    : `${REPO}/blob/main/docs/STYLE.md#:~:text=${encodeURIComponent(rule)}`;
  a.textContent = rule;
  a.target = "_blank";
  a.rel = "noopener";
  span.append(a, text.slice(rule.length));
  return span;
}

/** Empties the output, so a stale result is neither visible nor copyable. */
function clearOutput(message) {
  output.replaceChildren();
  output.classList.remove("plain");
  outputText.textContent = "";
  copyButton.disabled = true;
  const p = document.createElement("p");
  p.className = "empty";
  p.textContent = message;
  output.append(p);
}

// Set when origami-fix.wasm could not load: said under the next result.
let fixUnavailable = "";

/** `opts`: the options the result was made with, not the current ones.
 * `rulesOn`: in Fix mode, how many rules the result was made with. */
function render(r, opts, rulesOn = null) {
  output.replaceChildren();
  output.classList.remove("plain");
  if (r.status === "error" || r.output == null) {
    const d = r.diagnostics.find((x) => x.severity !== "warning") ?? r.diagnostics[0];
    clearOutput("Nothing formatted: the code has a structural error, so origami leaves it as it is.");
    status.classList.add("error");
    status.textContent = d
      ? `${d.code} at line ${d.line}, column ${d.column}: ${d.message}`
      : "origami could not format this code.";
    announce(status.textContent);
    panes.changed();
    return;
  }
  status.classList.remove("error");
  outputText.textContent = r.output;
  copyButton.disabled = false;
  const warnings = r.diagnostics.filter((d) => d.code !== "W003").length;
  const num = (n) => `<span class="num">${n}</span>`;
  // In Fix mode the result has the rewrites too; the diagnostics that belong
  // to it (W005, W006, W007, W102) are listed under the summary.
  const fixed = Array.isArray(r.rewrites);
  const rewrites = r.rewrites ?? [];
  let parts;
  if (fixed) {
    parts = [`${num(rewrites.length)} ${rewrites.length === 1 ? "rewrite" : "rewrites"}`];
    parts.push(`${num(r.notes.length)} line ${r.notes.length === 1 ? "break" : "breaks"} with a note`);
    parts.push(`${r.changed ? "in" : "none needed, checked in"} ${num(formatMs(r.ms))} ms`);
  } else {
    parts = [`${r.changed ? "Formatted" : "Already formatted, checked"} in ${num(formatMs(r.ms))} ms`];
    parts.push(`${num(r.notes.length)} line ${r.notes.length === 1 ? "break" : "breaks"} with a note`);
  }
  if (warnings) parts.push(`${num(warnings)} ${warnings === 1 ? "warning" : "warnings"}`);
  const summary = (tail = "") => {
    status.innerHTML = `${parts.join(", ")}.${tail}`;
    if (fixed) listDiagnostics(r.diagnostics, rulesOn === 0);
    else if (fixUnavailable) status.append(Object.assign(document.createElement("p"), { className: "diags", textContent: fixUnavailable }));
    announce(status.textContent, ANNOUNCE_PAUSE_MS);
    panes.changed();
  };
  // A row and highlight spans per line would freeze the tab on a huge paste.
  if (r.output.length > HIGHLIGHT_MAX) {
    output.classList.add("plain");
    output.textContent = r.output;
    summary(" Shown as plain text because the output is large.");
    return;
  }
  const lines = r.output.replace(/\n$/, "").split("\n");
  const broken = new Set();
  const rewritten = new Set();
  const after = new Map();
  const put = (n) => {
    if (!after.has(n.last)) after.set(n.last, []);
    after.get(n.last).push(n);
  };
  // The notes of rewrites come first below a line: they happened first.
  for (const w of rewrites) {
    for (let l = w.line; l <= w.last; l++) rewritten.add(l);
    put(w);
  }
  for (const n of r.notes) {
    for (let l = n.first; l <= n.last; l++) broken.add(l);
    put(n);
  }
  const frag = document.createDocumentFragment();
  lines.forEach((text, i) => {
    const n = i + 1;
    const row = document.createElement("div");
    row.className = rewritten.has(n) ? "ln rewritten" : broken.has(n) ? "ln broken" : "ln";
    row.dataset.n = n;
    const code = document.createElement("span");
    code.append(...(text ? paint(text, { cds: opts.cds, upper: !opts.lower }) : [" "]));
    row.append(code);
    frag.append(row);
    for (const note of after.get(n) ?? []) {
      const p = document.createElement("p");
      p.className = "note ln-note";
      const mark = document.createElement("span");
      mark.className = "note-mark";
      mark.setAttribute("aria-hidden", "true");
      mark.textContent = "↳ ";
      p.append(mark, ruleLink(note.text, note.rule));
      frag.append(p);
    }
  });
  output.append(frag);
  summary();
}

/** The warnings of a Fix run under the summary, plainly: the code, the line
 * when it has one, the message (W005: a rewrite failed its check and the
 * statement stays as written; W102: a rule needs a later release; W006 and
 * W007: a warning rule found a parameter or local data that is never used,
 * and changed nothing). */
function listDiagnostics(diagnostics, noRule) {
  const shown = diagnostics.filter((d) => d.code !== "W003" && d.severity !== "info");
  const MAX = 5;
  const items = shown.slice(0, MAX).map((d) => {
    const li = document.createElement("li");
    const code = document.createElement("span");
    code.className = "diag-code";
    code.textContent = d.code;
    li.append(code, ` ${d.line ? `line ${d.line}: ` : ""}${d.message}`);
    return li;
  });
  if (shown.length > MAX) {
    const li = document.createElement("li");
    li.textContent = `${shown.length - MAX} more warnings not shown.`;
    items.push(li);
  }
  if (noRule) {
    const li = document.createElement("li");
    li.textContent = "No rule is switched on, so Fix only formatted. Open Rules to choose some.";
    items.push(li);
  }
  if (!items.length) return;
  const ul = document.createElement("ul");
  ul.className = "diags";
  ul.append(...items);
  status.append(ul);
}

// Inputs and outputs larger than this are shown without colors, so typing
// stays fast and a huge paste cannot freeze the tab.
const HIGHLIGHT_MAX = 200_000;

/** Colors the copy of the input behind the textarea. */
function paintInput() {
  const text = input.value;
  // The trailing line keeps the last line reachable when the textarea scrolls.
  highlight.replaceChildren(
    ...(text.length > HIGHLIGHT_MAX ? [text] : paint(text, { cds: options().cds })),
    "\n",
  );
  syncScroll();
}

function syncScroll() {
  highlight.scrollTop = input.scrollTop;
  highlight.scrollLeft = input.scrollLeft;
}

const radio = (name) => document.querySelector(`input[name="${name}"]:checked`)?.value;
function setRadio(name, value) {
  const r = document.querySelector(`input[name="${name}"][value="${value}"]`);
  if (r) r.checked = true;
}

function options() {
  return {
    cds: radio("pg-lang") === "cds",
    width: Number(radio("pg-width")),
    lower: radio("pg-case") === "lower",
    compact: radio("pg-style") === "compact",
  };
}

let timer = 0;
function schedule() {
  clearTimeout(timer);
  cancelAnnounce();
  timer = setTimeout(run, 120);
}

function showError(message) {
  clearOutput("Nothing to show: origami did not format this code.");
  status.classList.add("error");
  status.textContent = message;
  announce(message);
}

// ---- Fix mode ------------------------------------------------------------------

// The rules, as the picker groups them. The texts, the minimum releases and
// the file kinds of the rules come from origami itself (the `rules` export of
// origami-fix.wasm); a rule that is in no group here is listed under "More".
const RULE_GROUPS = [
  ["Statements and operators", "001 002 003 004 005 006 007 014 020 021 022 026 045"],
  ["Declarations", "009 015 016 023 024 025"],
  ["Calls", "008 010 011 012 013 017"],
  ["Control flow", "027 028 029 030 031"],
  ["Comments and pragmas", "032 033 034"],
  ["Strings and members", "040 041 042"],
  ["Released SAP class", "018 019"],
  ["Warnings, no change", "043 044"],
  ["CDS", "CDS-001"],
].map(([name, ids]) => [name, ids.split(" ").map((n) => (n.startsWith("CDS") ? `CDS-FIX-${n.slice(4)}` : `ABAP-FIX-${n}`))]);
const DEFAULT_RULES = ["ABAP-FIX-001", "ABAP-FIX-002", "ABAP-FIX-003", "CDS-FIX-001"];
/** The newest release of the selector: what the code is written for, unless
 * the visitor says otherwise. */
const NEWEST_RELEASE = "7.58";

const fix = {
  on: false,
  rules: new Set(DEFAULT_RULES), // all the rules switched on, ABAP and CDS
  release: NEWEST_RELEASE, // "" is "not set"
  catalog: null, // [{ id, text, min_release, kinds }] once origami-fix.wasm has loaded
};
const modeBox = $("pg-window");
const picker = $("pg-picker");
const pickButton = $("pg-pick");
const releaseSelect = $("pg-release");

/** The rules of the file kind the Language setting says. */
const familyRules = () => (fix.catalog ?? []).filter((r) => r.kinds.includes("abap") === !options().cds);
/** Whether a rule needs a later release than the one chosen. */
const needsRelease = (r) => r.min_release && (!fix.release || fix.release < r.min_release);

function ruleGroups() {
  const byId = new Map(fix.catalog.map((r) => [r.id, r]));
  const groups = RULE_GROUPS.map(([name, ids]) => [name, ids.map((id) => byId.get(id)).filter(Boolean)]);
  const placed = new Set(groups.flatMap(([, rules]) => rules.map((r) => r.id)));
  const more = fix.catalog.filter((r) => !placed.has(r.id));
  if (more.length) groups.push(["More", more]);
  return groups.filter(([, rules]) => rules.length);
}

/** Builds the picker once the rules are known: a group per heading, with
 * "All" and "None", and a checkbox per rule. */
function buildPicker() {
  const releases = [...new Set(fix.catalog.map((r) => r.min_release).filter(Boolean).concat(NEWEST_RELEASE))].sort();
  releaseSelect.replaceChildren(
    new Option("not set", ""),
    ...releases.map((v) => new Option(v === NEWEST_RELEASE ? `${v} (newest)` : v, v)),
  );
  releaseSelect.value = fix.release;
  const frag = document.createDocumentFragment();
  ruleGroups().forEach(([name, rules], g) => {
    const group = document.createElement("div");
    group.className = "rg";
    group.dataset.family = rules[0].kinds.includes("abap") ? "abap" : "cds";
    group.setAttribute("role", "group");
    group.setAttribute("aria-labelledby", `rg-${g}-name`);
    const head = document.createElement("div");
    head.className = "rg-head";
    const toggle = document.createElement("button");
    toggle.type = "button";
    toggle.className = "rg-toggle";
    toggle.setAttribute("aria-controls", `rg-${g}-list`);
    toggle.innerHTML = '<span class="chev" aria-hidden="true"></span><span class="rg-name"></span><span class="rg-count"></span>';
    toggle.querySelector(".rg-name").id = `rg-${g}-name`;
    toggle.querySelector(".rg-name").textContent = name;
    const list = document.createElement("ul");
    list.className = "rg-list";
    list.id = `rg-${g}-list`;
    const expand = (open) => {
      toggle.setAttribute("aria-expanded", String(open));
      list.hidden = !open;
    };
    toggle.addEventListener("click", () => expand(list.hidden));
    head.append(toggle);
    for (const [label, on] of [["All", true], ["None", false]]) {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "rg-btn";
      b.textContent = label;
      b.setAttribute("aria-label", `${label === "All" ? "Switch on all" : "Switch off all"} rules of ${name}`);
      b.addEventListener("click", () => {
        for (const r of rules) on ? fix.rules.add(r.id) : fix.rules.delete(r.id);
        refreshPicker();
        schedule();
      });
      head.append(b);
    }
    for (const r of rules) {
      const li = document.createElement("li");
      const label = document.createElement("label");
      label.className = "rule";
      const box = document.createElement("input");
      box.type = "checkbox";
      box.value = r.id;
      box.addEventListener("change", () => {
        box.checked ? fix.rules.add(r.id) : fix.rules.delete(r.id);
        refreshPicker();
        schedule();
      });
      const id = document.createElement("code");
      id.textContent = r.id;
      const text = document.createElement("span");
      text.className = "rule-text";
      text.textContent = r.text;
      label.append(box, id, text);
      if (r.min_release) {
        const rel = document.createElement("span");
        rel.className = "rule-rel";
        rel.id = `rule-rel-${r.id}`;
        box.setAttribute("aria-describedby", rel.id);
        label.append(rel);
      }
      li.append(label);
      list.append(li);
    }
    group.append(head, list);
    frag.append(group);
    group.dataset.open = rules.some((r) => fix.rules.has(r.id)) ? "1" : "";
    expand(!!group.dataset.open);
  });
  $("pg-groups").replaceChildren(frag);
  refreshPicker();
}

/** Brings the picker in line with the state: ticks, counts, the rules that a
 * release keeps from running, and the groups of the file kind in use. */
function refreshPicker() {
  if (!fix.catalog) return;
  const family = options().cds ? "cds" : "abap";
  for (const group of $("pg-groups").children) {
    group.hidden = group.dataset.family !== family;
    let on = 0;
    const boxes = group.querySelectorAll("input");
    for (const box of boxes) {
      const r = fix.catalog.find((x) => x.id === box.value);
      box.checked = fix.rules.has(r.id);
      on += box.checked;
      const idle = needsRelease(r);
      box.closest("label").classList.toggle("idle", !!(idle && box.checked));
      const rel = document.getElementById(`rule-rel-${r.id}`);
      if (rel) rel.textContent = idle ? `needs ${r.min_release} or later: not running` : `from ${r.min_release}`;
    }
    group.querySelector(".rg-count").textContent = `${on} of ${boxes.length}`;
  }
  const all = familyRules();
  const on = all.filter((r) => fix.rules.has(r.id)).length;
  $("pg-pick-count").textContent = `${on} of ${all.length}`;
}

function setPicker(open) {
  pickButton.setAttribute("aria-expanded", String(open));
  picker.hidden = !open;
}

/** Switches between Format and Fix. Fix loads the second WebAssembly module
 * (origami-fix.wasm) the first time. */
async function setMode(mode) {
  const on = mode === "fix";
  setRadio("pg-mode", mode);
  if (on === fix.on) return;
  fix.on = on;
  modeBox.dataset.mode = mode;
  $("pg-out-label").textContent = on ? "Rewritten and formatted" : "Formatted";
  $("pg-tab-out").firstChild.nodeValue = on ? "Rewritten" : "Formatted";
  if (!on) {
    setPicker(false);
    run();
    return;
  }
  // Fix on an unchanged Format example would show nothing: take the first
  // Fix example, which turns its rules on.
  const current = EXAMPLES[$("pg-example").value];
  if (!current.rules && input.value === current.text) {
    $("pg-example").value = "fix-obsolete";
    loadExample("fix-obsolete");
  }
  if (!fix.catalog) {
    clearOutput("Loading the rewrite rules…");
    status.classList.remove("error");
    status.textContent = "Loading the rewrite rules (a second WebAssembly module, loaded once)…";
    let result;
    try {
      result = await request("pg-rules", { op: "rules", timeout: 60000 });
    } catch {
      result = { loadError: true };
    }
    if (result.loadError) {
      fixUnavailable = "The rewrite rules could not load, so Fix is not available. Format still works; reload the page to try again.";
      setMode("format");
      return;
    }
    fixUnavailable = "";
    fix.catalog = result.rules;
    pickButton.disabled = false;
    releaseSelect.disabled = false;
    buildPicker();
  }
  if (fix.on) run();
}

function run() {
  paintInput();
  if (!formatter.ready) return;
  const opts = options();
  const job = { source: input.value, opts };
  if (fix.on) {
    // Only the rules of the file kind: an ABAP rule on CDS is no business of the run.
    const ids = new Set(familyRules().map((r) => r.id));
    if (!fix.catalog) return;
    job.op = "fix";
    job.fix = { rules: [...fix.rules].filter((id) => ids.has(id)).sort(), release: fix.release };
  }
  // The restarted worker would hang on the same request again.
  const same = (a, b) => a.source === b.source && JSON.stringify([a.opts, a.fix]) === JSON.stringify([b.opts, b.fix]);
  if (timedOut && same(timedOut, job)) return;
  submit("pg", {
    ...job,
    latestOnly: true,
    onResult: (data) => {
      if (data.type === "panic") {
        showError("origami stopped on this input (internal error). Please report it with the code.");
      } else if (data.result.loadError) {
        showError("The rewrite rules could not load. Switch to Format, or reload the page to try again.");
      } else {
        render(data.result, opts, job.fix?.rules.length ?? null);
      }
    },
    onTimeout: () => {
      timedOut = job;
      showError(
        `origami took longer than ${RUN_TIMEOUT_MS / 1000} seconds on this input and was stopped. Try a smaller input.`,
      );
    },
  });
}

function loadExample(key) {
  const ex = EXAMPLES[key];
  input.value = ex.text;
  setRadio("pg-lang", ex.lang);
  if (ex.rules) {
    // A Fix example turns on the rules it shows, in its file kind; the other
    // kind's choice stays.
    const kind = (id) => id.startsWith("CDS-");
    for (const id of [...fix.rules]) if (kind(id) === kind(ex.rules[0])) fix.rules.delete(id);
    for (const id of ex.rules) fix.rules.add(id);
    refreshPicker();
    if (!fix.on) setMode("fix");
  } else {
    refreshPicker();
  }
  run();
}

/** The language a file name says: ABAP for `.abap`, the CDS family for the
 * CDS, DDLX, DCL, BDEF and SRVD extensions; `null` when it says nothing. */
function langOf(name) {
  const n = name.toLowerCase();
  if (n.endsWith(".abap")) return "abap";
  if ([".asddls", ".asddlxs", ".asdcls", ".asbdef", ".srvdsrv", ".acds"].some((e) => n.endsWith(e))) return "cds";
  return null;
}

/** Reads a file in the browser; nothing is uploaded. */
async function openFile(file) {
  if (!file) return;
  if (file.size > FILE_MAX) {
    showError(`${file.name} is larger than 5 MB. Open a smaller file, or run origami on it locally.`);
    return;
  }
  let text;
  try {
    text = await file.text();
  } catch {
    showError(`${file.name} could not be read. Try again, or paste its contents.`);
    return;
  }
  input.value = text;
  const lang = langOf(file.name);
  if (lang) setRadio("pg-lang", lang);
  panes.select(0);
  announce(`Opened ${file.name}.`);
  run();
}

/** Below 56rem the panes are tabs: "Your code" and "Formatted". The tab of
 * the output gets a dot when a result arrives while the input is shown. */
const panes = {
  narrow: matchMedia("(max-width: 55.99rem)"),
  index: 0,
  seen: null,
  tabs: [],
  setup() {
    const list = $("pg-tabs");
    this.tabs = [$("pg-tab-in"), $("pg-tab-out")];
    this.panels = [$("pg-pane-in"), $("pg-pane-out")];
    tabKeys(this.tabs, (i) => this.select(i));
    const apply = () => {
      const on = this.narrow.matches;
      list.hidden = !on;
      $("pg").classList.toggle("tabbed", on);
      this.panels.forEach((p, i) => {
        if (on) {
          p.setAttribute("role", "tabpanel");
          p.setAttribute("aria-labelledby", this.tabs[i].id);
          p.hidden = i !== this.index;
        } else {
          p.removeAttribute("role");
          p.removeAttribute("aria-labelledby");
          p.hidden = false;
        }
      });
    };
    this.narrow.addEventListener("change", apply);
    apply();
  },
  select(i) {
    this.index = i;
    this.tabs.forEach((t, j) => {
      t.setAttribute("aria-selected", String(i === j));
      t.tabIndex = i === j ? 0 : -1;
    });
    if (this.narrow.matches) this.panels.forEach((p, j) => (p.hidden = i !== j));
    if (i === 1) {
      this.seen = outputText.textContent;
      this.badge(false);
    }
  },
  changed() {
    const now = outputText.textContent;
    // The first result (the example) is not news.
    if (this.seen === null) this.seen = now;
    if (this.narrow.matches && this.index === 0 && now !== this.seen) this.badge(true);
    if (this.index === 1 || !this.narrow.matches) this.seen = now;
  },
  badge(on) {
    $("pg-badge").classList.toggle("on", on);
    $("pg-badge-text").hidden = !on;
  },
};

function playground() {
  if (!input) return;
  input.value = EXAMPLES.call.text;
  panes.setup();
  $("pg-examples-fix").append(...Object.entries(FIX_EXAMPLES).map(([key, ex]) => new Option(ex.label, key)));
  $("pg-example").addEventListener("change", (e) => loadExample(e.target.value));
  for (const r of document.querySelectorAll(".pg-controls input[type=radio]")) {
    r.addEventListener("change", () => {
      refreshPicker();
      run();
    });
  }
  for (const r of document.querySelectorAll("input[name=pg-mode]")) {
    r.addEventListener("change", () => setMode(radio("pg-mode")));
  }
  releaseSelect.addEventListener("change", () => {
    fix.release = releaseSelect.value;
    refreshPicker();
    run();
  });
  // The picker is a disclosure over the editor, so that switching modes moves
  // nothing: Escape and a click outside close it, and Escape returns to its button.
  pickButton.addEventListener("click", () => setPicker(picker.hidden));
  $("pg-picker-close").addEventListener("click", () => {
    setPicker(false);
    pickButton.focus();
  });
  $("pg-modebar").addEventListener("keydown", (e) => {
    if (e.key !== "Escape" || picker.hidden) return;
    e.stopPropagation();
    setPicker(false);
    pickButton.focus();
  });
  document.addEventListener("pointerdown", (e) => {
    if (!picker.hidden && !picker.contains(e.target) && !pickButton.contains(e.target)) setPicker(false);
  });
  // Tab indents, which would trap keyboard users: Escape releases the trap
  // until the next input or focus.
  let tabIndents = true;
  input.addEventListener("input", () => {
    tabIndents = true;
    paintInput();
    schedule();
  });
  input.addEventListener("focus", () => {
    tabIndents = true;
  });
  input.addEventListener("scroll", syncScroll);
  input.addEventListener("keydown", (e) => {
    if (e.altKey || e.metaKey || e.ctrlKey) return;
    if (e.key === "Escape") {
      tabIndents = false;
    } else if (e.key === "Tab" && !e.shiftKey && tabIndents) {
      e.preventDefault();
      // insertText keeps the browser's undo history; it fires "input" itself.
      if (!document.execCommand("insertText", false, "  ")) {
        input.setRangeText("  ", input.selectionStart, input.selectionEnd, "end");
        paintInput();
        schedule();
      }
    }
  });

  // Files: "Open file" or dropped on the editor, read locally.
  const file = $("pg-file");
  $("pg-open").addEventListener("click", () => file.click());
  file.addEventListener("change", () => {
    openFile(file.files[0]);
    file.value = "";
  });
  const editor = $("pg-editor");
  let depth = 0;
  const hasFile = (e) => [...(e.dataTransfer?.types ?? [])].includes("Files");
  editor.addEventListener("dragenter", (e) => {
    if (!hasFile(e)) return;
    e.preventDefault();
    depth++;
    editor.classList.add("drop");
  });
  editor.addEventListener("dragover", (e) => {
    if (!hasFile(e)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "copy";
  });
  editor.addEventListener("dragleave", () => {
    if (--depth <= 0) {
      depth = 0;
      editor.classList.remove("drop");
    }
  });
  editor.addEventListener("drop", (e) => {
    if (!hasFile(e)) return;
    e.preventDefault();
    depth = 0;
    editor.classList.remove("drop");
    openFile(e.dataTransfer.files[0]);
  });

  formatter.readyHandlers.push(run);
  formatter.failHandlers.push(() => showError(LOAD_ERROR));
  paintInput();
}

// ---- install tabs -------------------------------------------------------------

/** One panel at a time, chosen by tabs that are built from the panel titles;
 * without scripting every panel is shown. Preselected: Homebrew on macOS and
 * Linux, Cargo elsewhere. */
function installTabs() {
  const box = $("inst");
  if (!box) return;
  const panels = [...box.querySelectorAll(".inst-panel")];
  const list = document.createElement("div");
  list.className = "inst-tabs";
  list.setAttribute("role", "tablist");
  list.setAttribute("aria-label", "Ways to install origami");
  const tabs = panels.map((p) => {
    const t = document.createElement("button");
    t.type = "button";
    t.id = `${p.id}-tab`;
    t.setAttribute("role", "tab");
    t.setAttribute("aria-controls", p.id);
    t.textContent = p.querySelector("h3").textContent;
    p.setAttribute("role", "tabpanel");
    p.setAttribute("aria-labelledby", t.id);
    list.append(t);
    return t;
  });
  const select = (i) => {
    tabs.forEach((t, j) => {
      t.setAttribute("aria-selected", String(i === j));
      t.tabIndex = i === j ? 0 : -1;
    });
    panels.forEach((p, j) => (p.hidden = i !== j));
  };
  tabKeys(tabs, select);
  const platform = (navigator.userAgentData?.platform || navigator.platform || "").toLowerCase();
  const ua = navigator.userAgent.toLowerCase();
  const unix = /mac|linux/.test(platform) && !/android|iphone|ipad/.test(ua);
  select(unix ? 0 : 1);
  box.prepend(list);
  box.classList.add("tabbed");
}

// ---- diagrams that scroll sideways get a tab stop -------------------------

function scrollers() {
  const ro = new ResizeObserver((entries) => {
    for (const { target } of entries) {
      const scrolls = target.scrollWidth > target.clientWidth + 1;
      if (scrolls) {
        target.tabIndex = 0;
        target.setAttribute("role", "region");
        target.setAttribute("aria-label", "Diagram");
      } else {
        target.removeAttribute("tabindex");
        target.removeAttribute("role");
        target.removeAttribute("aria-label");
      }
    }
  });
  for (const el of document.querySelectorAll("[data-scroll]")) ro.observe(el);
}

// ---- speed: measured here ------------------------------------------------------

/** Formats the playground's code 200 times in the worker and reports the
 * median of one call, next to the published numbers. */
function speed() {
  const box = $("measure");
  if (!box) return;
  const button = $("measure-button");
  const out = $("measure-out");
  box.hidden = false;
  button.disabled = true;
  formatter.readyHandlers.push(() => (button.disabled = false));
  button.addEventListener("click", async () => {
    button.disabled = true;
    const source = input.value;
    const lines = source.split("\n").length;
    out.textContent = "Measuring…";
    try {
      const r = await request("bench", { op: "bench", source, opts: options(), runs: 200, timeout: 30000 });
      const sorted = [...r.perCall].sort((a, b) => a - b);
      const median = sorted[Math.floor(sorted.length / 2)];
      out.innerHTML = "";
      const strong = document.createElement("strong");
      strong.textContent = `${formatMs(median)} ms`;
      out.append(
        "In this browser: ",
        strong,
        ` per call, the median of ${r.calls} calls on the playground's ${lines} lines, in WebAssembly.`,
      );
      mineRow(median);
      announce(out.textContent);
    } catch {
      out.textContent = "The measurement did not finish. Try again, or with less code in the playground.";
    }
    button.disabled = false;
  });
}

/** A row for this browser in the published table, on the same scale. */
function mineRow(ms) {
  const body = document.querySelector(".bars tbody");
  let row = body.querySelector(".mine");
  if (!row) {
    row = document.createElement("tr");
    row.className = "mine";
    row.innerHTML = '<th scope="row">This browser, playground code</th><td class="num"></td><td class="num">–</td><td class="bar" aria-hidden="true"><span class="b"></span></td>';
    body.insertBefore(row, body.querySelector(".other"));
  }
  row.querySelector(".num").textContent = formatMs(ms);
  // The scale of the published bars: log10 from 0.063 ms (0) to 315 ms (100%).
  const pct = Math.max(1, Math.min(100, ((Math.log10(Math.max(ms, 0.01)) + 1.2) / 3.7) * 100));
  row.querySelector(".b").style.width = `${pct}%`;
}

// ---- entrances: once, as a group comes into view --------------------------

function entrances() {
  if (reduceMotion || !("IntersectionObserver" in window)) return;
  const items = [...document.querySelectorAll("[data-rise]")];
  // Siblings in a group follow each other by 70 ms.
  for (const el of items) {
    const group = [...el.parentElement.children].filter((c) => c.hasAttribute("data-rise"));
    el.style.setProperty("--d", `${Math.min(5, group.indexOf(el)) * 70}ms`);
  }
  const io = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        e.target.classList.add("in");
        io.unobserve(e.target);
      }
    },
    { rootMargin: "0px 0px -8% 0px" },
  );
  // Whatever is already on screen comes in at once.
  document.documentElement.classList.add("rise");
  for (const el of items) io.observe(el);
}

// ---- a light that follows the pointer over a tile ---------------------------

function tileLight() {
  if (!matchMedia("(hover: hover) and (pointer: fine)").matches) return;
  let raf = 0;
  let last = null;
  addEventListener(
    "pointermove",
    (e) => {
      last = e;
      if (raf) return;
      raf = requestAnimationFrame(() => {
        raf = 0;
        const tile = last.target.closest?.(".tile");
        if (!tile) return;
        const r = tile.getBoundingClientRect();
        tile.style.setProperty("--mx", `${Math.round(last.clientX - r.left)}px`);
        tile.style.setProperty("--my", `${Math.round(last.clientY - r.top)}px`);
      });
    },
    { passive: true },
  );
}

// ---- the version in the badge: from the release-please line ----------------

function version() {
  const m = $("inst-actions-code")?.textContent.match(/origami@v(\d+\.\d+\.\d+)/);
  const tag = $("version");
  if (!m || !tag) return;
  tag.textContent = m[1];
  tag.hidden = false;
}

// ---- the closing crane: loaded as its section comes near --------------------

function closingCrane() {
  const box = $("crane-box");
  if (!box) return;
  const still = () => box.classList.add("still");
  const conn = navigator.connection;
  if (conn?.saveData || (navigator.deviceMemory && navigator.deviceMemory < 2)) return still();
  const probe = document.createElement("canvas");
  // three.js r170 needs WebGL 2.
  const gl = probe.getContext("webgl2");
  if (!gl) return still();
  gl.getExtension("WEBGL_lose_context")?.loseContext();
  const io = new IntersectionObserver(
    ([e]) => {
      if (!e.isIntersecting) return;
      io.disconnect();
      import("./crane.js")
        .then((m) => m.mount(box, { reduceMotion, onFail: still }))
        .catch(still);
    },
    { rootMargin: "600px 0px" },
  );
  io.observe(box);
}

version();
entrances();
tileLight();
hero();
chapters();
playground();
installTabs();
scrollers();
speed();
closingCrane();
startWorker();
