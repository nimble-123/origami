// The hero's window: the sample class as written on the left, folded by
// origami (origami.wasm, in the worker) on the right. The blue margin on the
// right pane is the line width: its loop moves it from 72 to 56 and back
// while the class folds again at every width; a drag, an arrow key or the
// focus on the margin stops the loop and hands the margin to the visitor.
// The loop runs through the design system's ui.loop (assets/ui/ui.js): it
// rests off screen, holds still under reduced motion and on a phone, and
// shares the frame's pause button with the hero's ground. On a phone (under
// 640px) the pane holds 40 columns, so the class is folded at 40 there, into
// the phone's own block (#hero-out-phone, filled at build time for a page
// without scripting).

import ui from "./assets/ui/ui.js";
import { $, clamp, formatMs, formatter, submit } from "./format.js";
import { codeRows, inputRows } from "./render.js";
import { PHONE_WIDTH, SAMPLE_WIDTH } from "./samples.js";

const MIN = 40;
const MAX = 120;
const LOW = 56; // the loop's narrow width

export function hero() {
  const win = $("hero-window");
  if (!win) return false;
  const keywords = new Set((self.KEYWORDS?.abap ?? "").split(" ").filter(Boolean));
  const phone = matchMedia("(max-width: 639px)");
  const outs = { wide: $("hero-out"), phone: $("hero-out-phone") };
  const home = () => (phone.matches ? PHONE_WIDTH : SAMPLE_WIDTH);
  const inn = $("hero-in");
  const margin = $("margin");
  const canvas = $("hero-canvas");
  const scroll = $("hero-scroll");
  const status = $("hero-status");
  const st = { w: SAMPLE_WIDTH, source: null, cache: new Map() };
  const label = win.getAttribute("aria-label").replace(/\d+$/, "");

  // ---- formatting ---------------------------------------------------------------
  function show(r, w) {
    if (r.output == null) return;
    (phone.matches ? outs.phone : outs.wide).innerHTML = codeRows(r.output, keywords, { notes: r.notes });
    inn.innerHTML = inputRows(st.source, r.output, keywords);
    status.textContent = `Formatted at width ${w} in ${formatMs(r.ms)} ms`;
  }
  function format(w = st.w, then) {
    const cached = st.cache.get(w);
    if (cached) {
      if (st.w === w) show(cached, w);
      return then?.();
    }
    if (!formatter.ready || st.source == null) return;
    submit(then ? `hero-${w}` : "hero", {
      op: "review",
      source: st.source,
      opts: { cds: false, lower: false, compact: false, width: w },
      latestOnly: true,
      onResult: (msg) => {
        if (msg.type !== "result") return;
        st.cache.set(w, msg.result);
        if (st.w === w) show(msg.result, w);
        then?.();
      },
    });
  }
  let pending = 0;
  function setWidth(w) {
    w = clamp(Math.round(w), MIN, MAX);
    if (w === st.w) return;
    st.w = w;
    canvas.style.setProperty("--w", w);
    $("margin-width").textContent = w;
    $("toml-width").textContent = w;
    margin.setAttribute("aria-valuenow", w);
    margin.setAttribute("aria-valuetext", `line width ${w}`);
    win.setAttribute("aria-label", label + w);
    // At most one request per frame while the margin moves.
    if (!pending) pending = requestAnimationFrame(() => ((pending = 0), format()));
  }

  // ---- the loop: 72, then 56, then 72 again (about 3.5 s a cycle) ---------------------
  let loop = null;
  const handOver = () => {
    if (!loop) return;
    loop.destroy();
    loop = null;
  };
  const startLoop = () => {
    if (phone.matches || st.w !== SAMPLE_WIDTH) return;
    loop = ui.loop(
      win,
      async (api) => {
        await api.wait(700);
        await api.tween(800, (k) => setWidth(SAMPLE_WIDTH - (SAMPLE_WIDTH - LOW) * k));
        await api.wait(900);
        await api.tween(800, (k) => setWidth(LOW + (SAMPLE_WIDTH - LOW) * k));
        await api.wait(300);
      },
      { still: () => setWidth(SAMPLE_WIDTH) },
    );
  };
  // Every width the loop passes is formatted once before it starts, so each
  // step shows a result at once.
  const warm = (w = LOW) => (w > SAMPLE_WIDTH ? startLoop() : format(w, () => warm(w + 1)));

  // ---- the margin -------------------------------------------------------------------
  const chOf = () => {
    const probe = document.createElement("span");
    probe.textContent = "0".repeat(20);
    probe.className = "code";
    probe.style.position = "absolute";
    probe.style.visibility = "hidden";
    canvas.append(probe);
    const ch = probe.getBoundingClientRect().width / 20;
    probe.remove();
    return ch || 7.5;
  };
  const pad = () => parseFloat(getComputedStyle(win).getPropertyValue("--pad")) || 16;
  margin.addEventListener("focus", handOver);
  margin.addEventListener("keydown", (e) => {
    if (margin.getAttribute("aria-disabled") === "true") return;
    const step = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1, PageUp: 10, PageDown: -10 }[e.key];
    let w = null;
    if (step) w = st.w + step;
    else if (e.key === "Home") w = MIN;
    else if (e.key === "End") w = MAX;
    if (w == null) return;
    e.preventDefault();
    handOver();
    setWidth(w);
    const m = margin.getBoundingClientRect();
    const s = scroll.getBoundingClientRect();
    if (m.right > s.right) scroll.scrollLeft += m.right - s.right + 8;
    else if (m.left < s.left) scroll.scrollLeft -= s.left - m.left + 8;
  });
  let drag = null;
  const fromPointer = () => {
    const left = canvas.getBoundingClientRect().left + pad() + 4 * drag.ch;
    setWidth((drag.x - left) / drag.ch);
  };
  const edge = () => {
    if (!drag) return;
    const s = scroll.getBoundingClientRect();
    const zone = 36;
    let dx = 0;
    if (drag.x > s.right - zone) dx = Math.min(1, (drag.x - (s.right - zone)) / zone) * 6;
    else if (drag.x < s.left + zone) dx = -Math.min(1, (s.left + zone - drag.x) / zone) * 6;
    if (dx) {
      scroll.scrollLeft += dx;
      fromPointer();
    }
    drag.edge = requestAnimationFrame(edge);
  };
  margin.addEventListener("pointerdown", (e) => {
    if (margin.getAttribute("aria-disabled") === "true" || (e.pointerType === "mouse" && e.button !== 0)) return;
    handOver();
    margin.setPointerCapture(e.pointerId);
    margin.classList.add("dragging");
    drag = { id: e.pointerId, x: e.clientX, ch: chOf(), edge: 0 };
    drag.edge = requestAnimationFrame(edge);
  });
  margin.addEventListener("pointermove", (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    drag.x = e.clientX;
    fromPointer();
  });
  const end = (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    cancelAnimationFrame(drag.edge);
    drag = null;
    margin.classList.remove("dragging");
  };
  margin.addEventListener("pointerup", end);
  margin.addEventListener("pointercancel", end);
  margin.addEventListener("lostpointercapture", end);

  // ---- start: the sample, then the margin and the loop once origami is ready ------
  setWidth(home());
  // a window turned or resized across 640px: back to that screen's width, and its block
  phone.addEventListener("change", () => {
    handOver();
    setWidth(home());
    format();
    if (!phone.matches) warm();
  });
  const activate = () => {
    margin.setAttribute("aria-disabled", "false");
    format(st.w, () => (phone.matches ? null : warm()));
  };
  fetch("samples/zcl_flight_check.clas.abap")
    .then((r) => (r.ok ? r.text() : Promise.reject(new Error(String(r.status)))))
    .then((text) => {
      st.source = text;
      if (formatter.ready) activate();
      else formatter.readyHandlers.push(activate);
    })
    .catch(() => {});
  return true;
}
