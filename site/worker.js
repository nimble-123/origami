// Web Worker for the website: runs origami (WebAssembly, see
// crates/origami_wasm) off the main thread, so a slow input cannot freeze the
// page. app.js sends the requests of the journey, the playground and the
// speed measurement, and terminates and restarts this worker when a run takes
// too long.
//
// Messages in:  { id, op, source, opts: { cds, width, lower, compact }, runs, fix: { rules, release } }
//   op "review" (default): format and explain, the playground's request
//   op "fix": the playground's request in Fix mode: rewrite with the rules of
//             `fix.rules` at the release `fix.release` (or none), then format
//   op "rules": the rewrite rules, with their texts and minimum releases
//               ("fix" and "rules" run in origami-fix.wasm, a second module
//               that is loaded on first use; the result is `{ loadError: true }`
//               when it cannot be loaded)
//   op "journey": format, then lex the input and the output (the self-check's
//                 tokens), and time the formatting
//   op "lex": the tokens of `source`
//   op "bench": format `source` `runs` times, in batches, and return the time
//               of one call per batch
// Messages out: { type: "ready" } | { type: "load-error" }
//               { type: "result", id, result } | { type: "panic", id }

let wasm = null;
// origami-fix.wasm: everything origami.wasm has, and `origami fix`. A promise,
// started by the first "fix" or "rules" request; null again after a failure or
// a panic, so that the next request starts it anew.
let fixWasm = null;

async function loadWasm(url = "origami.wasm") {
  const res = await fetch(url);
  if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
  const { instance } = await WebAssembly.instantiate(await res.arrayBuffer(), {});
  return instance.exports;
}

/** Copies `text` into a buffer of the module `w`: [pointer, length]. */
function put(w, text) {
  const bytes = new TextEncoder().encode(text);
  const ptr = w.alloc(bytes.length);
  new Uint8Array(w.memory.buffer, ptr, bytes.length).set(bytes);
  return [ptr, bytes.length];
}

/** Reads the JSON result of the export of `w` that just returned `res`. */
function take(w, res) {
  const len = w.result_len();
  const json = new TextDecoder().decode(new Uint8Array(w.memory.buffer, res, len));
  w.dealloc(res, len);
  return JSON.parse(json);
}

/** Calls an export that takes a source buffer and returns JSON. */
function call(fn, source, ...args) {
  const [ptr, len] = put(wasm, source);
  return take(wasm, wasm[fn](ptr, len, ...args));
}

/** The second module, loaded once; `null` when it cannot be loaded. */
function loadFix() {
  fixWasm ??= loadWasm("origami-fix.wasm").catch(() => null);
  return fixWasm.then((w) => {
    if (!w) fixWasm = null;
    return w;
  });
}

function review(source, opts) {
  return call("review", source, opts.cds ? 1 : 0, opts.width, 2, opts.lower ? 1 : 0, opts.compact ? 1 : 0);
}

function lex(source, cds) {
  return call("lex", source, cds ? 1 : 0);
}

const ops = {
  review({ source, opts }) {
    const t0 = performance.now();
    const result = review(source, opts);
    result.ms = performance.now() - t0;
    return result;
  },
  journey({ source, opts }) {
    const t0 = performance.now();
    const result = review(source, opts);
    const ms = performance.now() - t0;
    return {
      review: result,
      ms,
      lexIn: lex(source, opts.cds),
      lexOut: result.output == null ? null : lex(result.output, opts.cds),
    };
  },
  async fix({ source, opts, fix }) {
    const w = await loadFix();
    if (!w) return { loadError: true };
    const t0 = performance.now();
    const cfg = put(w, JSON.stringify({ rules: fix.rules, release: fix.release || null }));
    const [ptr, len] = put(w, source);
    const res = w.fix(ptr, len, opts.cds ? 1 : 0, opts.width, 2, opts.lower ? 1 : 0, opts.compact ? 1 : 0, ...cfg);
    const result = take(w, res);
    result.ms = performance.now() - t0;
    return result;
  },
  async rules() {
    const w = await loadFix();
    return w ? { rules: take(w, w.rules()) } : { loadError: true };
  },
  lex({ source, opts }) {
    return lex(source, opts?.cds);
  },
  bench({ source, opts, runs = 200 }) {
    // A few runs first, so the timing starts warm; then batches of 10 calls,
    // because the clock in a worker is coarse (0.1 ms).
    for (let i = 0; i < 5; i++) review(source, opts);
    const batch = 10;
    const perCall = [];
    for (let b = 0; b < Math.ceil(runs / batch); b++) {
      const t0 = performance.now();
      for (let i = 0; i < batch; i++) review(source, opts);
      perCall.push((performance.now() - t0) / batch);
    }
    return { perCall, calls: perCall.length * batch };
  },
};

const ready = loadWasm().then(
  (exports) => {
    wasm = exports;
    // A few runs first, so the times the page shows are of a warm formatter,
    // as in an editor that has formatted a file before.
    for (let i = 0; i < 3; i++) review("CLASS zcl_a IMPLEMENTATION.\n  METHOD a.\n    lv_a = 1.\n  ENDMETHOD.\nENDCLASS.\n", { cds: false, width: 120, lower: false, compact: false });
    postMessage({ type: "ready" });
  },
  () => postMessage({ type: "load-error" }),
);

onmessage = async ({ data }) => {
  await ready;
  if (!wasm) return;
  const { id } = data;
  try {
    const result = await (ops[data.op] ?? ops.review)(data);
    postMessage({ type: "result", id, result });
  } catch {
    // A panic aborts the instance; start a fresh one (the second module on
    // its next use).
    fixWasm = null;
    try {
      wasm = await loadWasm();
    } catch {
      wasm = null;
    }
    postMessage({ type: "panic", id });
  }
};
