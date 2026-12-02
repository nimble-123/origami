import { test } from "node:test";
import * as assert from "node:assert/strict";
import { classifyFix, cliArgs, documentRun, MIN_FIX_VERSION } from "../src/fix";
import { JsonDiagnostic, JsonFile, JsonRun } from "../src/diagnosticsModel";
import { classifyFixSupport } from "../src/probe";

const ORIGINAL = "IF a EQ b.\nENDIF.\nCHECK NOT a IS INITIAL.\n";
const FIXED = "IF a = b.\nENDIF.\nCHECK a IS NOT INITIAL.\n";

function diag(code: string, severity: JsonDiagnostic["severity"], message: string): JsonDiagnostic {
  const p = { line: 1, column: 1, offset: 0 };
  return { code, severity, message, range: { start: p, end: p } };
}

function file(path: string, language: string | null, diagnostics: JsonDiagnostic[] = []): JsonFile {
  return { path, language, changed: false, status: "unchanged", diagnostics };
}

function run(...files: JsonFile[]): JsonRun {
  return { schema: 1, version: "0.6.0", style_edition: "2026", truncated: false, files };
}

test("the formatting command line is the one of 0.5", () => {
  assert.deepEqual(
    cliArgs({ name: "/w/z.prog.abap", useConfig: true, configPath: "/w/origami.toml", lines: ["--lines", "2:4"] }),
    ["--stdin", "--stdin-filepath", "/w/z.prog.abap", "--diagnostics=json", "--lines", "2:4", "--config", "/w/origami.toml"],
  );
  assert.deepEqual(cliArgs({ name: "z.prog.abap", language: "abap", useConfig: false }), [
    "--stdin",
    "--stdin-filepath",
    "z.prog.abap",
    "--diagnostics=json",
    "--language",
    "abap",
    "--no-config",
  ]);
});

test("the fix command line starts with fix and has no --lines", () => {
  assert.deepEqual(
    cliArgs({
      command: "fix",
      name: "/w/z.prog.abap",
      useConfig: true,
      configPath: "/w/origami.toml",
      lines: ["--lines", "2:4"],
    }),
    ["fix", "--stdin", "--stdin-filepath", "/w/z.prog.abap", "--diagnostics=json", "--config", "/w/origami.toml"],
  );
  assert.deepEqual(cliArgs({ command: "fix", name: "zi.asddls", language: "cds", useConfig: false }), [
    "fix",
    "--stdin",
    "--stdin-filepath",
    "zi.asddls",
    "--diagnostics=json",
    "--language",
    "cds",
    "--no-config",
  ]);
});

test("a rewrite is a change", () => {
  assert.deepEqual(classifyFix({ status: "ok", code: 0, text: FIXED, run: run(file("z", "abap")) }, ORIGINAL, ORIGINAL), {
    kind: "changed",
    text: FIXED,
  });
});

test("a rewrite is a change when the formatter could not be asked", () => {
  assert.deepEqual(classifyFix({ status: "ok", code: 0, text: FIXED }, ORIGINAL, undefined), {
    kind: "changed",
    text: FIXED,
  });
});

test("clean code is unchanged", () => {
  assert.deepEqual(classifyFix({ status: "ok", code: 0 }, FIXED, undefined), { kind: "unchanged" });
});

test("no rule enabled: the result is the formatted text, without a rewrite", () => {
  // The plain formatter leaves the text as it is, and so does `origami fix`.
  assert.deepEqual(classifyFix({ status: "ok", code: 0 }, ORIGINAL, ORIGINAL), { kind: "no-rewrite", notes: [] });
  // Formatting only: both runs return the same text, which is not the input.
  const formatted = "IF a EQ b.\n\nENDIF.\n";
  assert.deepEqual(classifyFix({ status: "ok", code: 0, text: formatted }, ORIGINAL, formatted), {
    kind: "no-rewrite",
    notes: [],
  });
});

test("W102 and W005 are reported with their texts when nothing was rewritten", () => {
  const w102 = diag("W102", "warning", "`ABAP-FIX-006` in `fix.rules` does not run: it needs `abap_release` 7.54 or later");
  const w005 = diag("W005", "warning", "Rewrites of this statement discarded: ABAP-FIX-001 failed check F.3");
  const r = run(file("origami.toml", null, [w102]), file("z.prog.abap", "abap", [w005]));
  assert.deepEqual(classifyFix({ status: "ok", code: 0, run: r }, ORIGINAL, ORIGINAL), {
    kind: "no-rewrite",
    notes: [`W102: ${w102.message}`, `W005: ${w005.message}`],
  });
});

test("W102 and W005 do not hide other rewrites", () => {
  const r = run(file("origami.toml", null, [diag("W102", "warning", "x")]), file("z", "abap"));
  assert.equal(classifyFix({ status: "ok", code: 0, text: FIXED, run: r }, ORIGINAL, ORIGINAL).kind, "changed");
});

test("W006 and W007 are no reason for a missing rewrite; a withdrawn finding (W005) is named", () => {
  const w006 = diag("W006", "warning", "ABAP-FIX-043: parameter `IV_ID` is never used in method `GET`");
  const w007 = diag("W007", "warning", "ABAP-FIX-044: variable `LV_COUNT` is never used");
  const w005 = diag("W005", "warning", "Warning of ABAP-FIX-044 withdrawn: failed check 044.5 (x)");
  const r = run(file("z.prog.abap", "abap", [w006, w007, w005]));
  assert.deepEqual(classifyFix({ status: "ok", code: 0, run: r }, ORIGINAL, ORIGINAL), {
    kind: "no-rewrite",
    notes: [`W005: ${w005.message}`],
  });
  // With a rewrite, the findings do not change the class.
  assert.equal(classifyFix({ status: "ok", code: 0, text: FIXED, run: r }, ORIGINAL, ORIGINAL).kind, "changed");
});

test("exit 2 is a structural error", () => {
  assert.deepEqual(classifyFix({ status: "error", code: 2 }, ORIGINAL, undefined), { kind: "structural" });
});

test("exit 3 with E020 or E021 carries the text of the diagnostic", () => {
  const message = "Unknown rule `ABAP-FIX-099` in `fix.rules`; known rules: ABAP-FIX-001";
  const r = run(file("/w/origami.toml", null, [diag("E020", "error", message)]));
  assert.deepEqual(classifyFix({ status: "failed", code: 3, run: r }, ORIGINAL, ORIGINAL), { kind: "config", message });
  const usage = run(file("<args>", null, [diag("E021", "error", "Paths cannot be combined with --stdin")]));
  assert.deepEqual(classifyFix({ status: "failed", code: 3, run: usage }, ORIGINAL, ORIGINAL), {
    kind: "config",
    message: "Paths cannot be combined with --stdin",
  });
});

test("another exit, a timeout or a cancellation is a failure", () => {
  assert.deepEqual(classifyFix({ status: "failed", code: 1 }, ORIGINAL, ORIGINAL), { kind: "failed" });
  assert.deepEqual(classifyFix({ status: "failed", code: 3 }, ORIGINAL, ORIGINAL), { kind: "failed" });
  assert.deepEqual(classifyFix({ status: "timeout" }, ORIGINAL, ORIGINAL), { kind: "failed" });
  assert.deepEqual(classifyFix({ status: "cancelled" }, ORIGINAL, ORIGINAL), { kind: "failed" });
});

test("documentRun keeps the document and takes W102 from the configuration entry", () => {
  const w102 = diag("W102", "warning", "x");
  const w101 = diag("W101", "warning", "Unknown config key `foo`");
  const w005 = diag("W005", "warning", "y");
  const r = documentRun(run(file("origami.toml", null, [w101, w102]), file("z.prog.abap", "abap", [w005])));
  assert.equal(r?.files.length, 1);
  assert.equal(r?.files[0].path, "z.prog.abap");
  assert.deepEqual(r?.files[0].diagnostics, [w005, w102]);
  assert.equal(documentRun(undefined), undefined);
});

test("documentRun keeps the findings of warning rules (W006, W007) with the document", () => {
  const w006 = diag("W006", "warning", "ABAP-FIX-043: parameter `IV_ID` is never used in method `GET`");
  const w007 = diag("W007", "warning", "ABAP-FIX-044: variable `LV_COUNT` is never used");
  const w102 = diag("W102", "warning", "x");
  const r = documentRun(run(file("origami.toml", null, [w102]), file("zcl_a.clas.abap", "abap", [w006, w007])));
  assert.deepEqual(r?.files[0].diagnostics, [w006, w007, w102]);
});

test("the binary needs 0.6.0 for fix", () => {
  assert.equal(MIN_FIX_VERSION, "0.6.0");
  const json = (v: string) => JSON.stringify({ json_schema: 1, version: v });
  assert.deepEqual(classifyFixSupport(json("0.6.0"), MIN_FIX_VERSION), { kind: "yes" });
  assert.deepEqual(classifyFixSupport(json("0.6.1"), MIN_FIX_VERSION), { kind: "yes" });
  assert.deepEqual(classifyFixSupport(json("0.10.0"), MIN_FIX_VERSION), { kind: "yes" });
  assert.deepEqual(classifyFixSupport(json("1.0.0"), MIN_FIX_VERSION), { kind: "yes" });
  assert.deepEqual(classifyFixSupport(json("0.5.9"), MIN_FIX_VERSION), { kind: "no", version: "0.5.9" });
  assert.deepEqual(classifyFixSupport(json("0.4.2"), MIN_FIX_VERSION), { kind: "no", version: "0.4.2" });
});

test("an old binary without --json is read from its version line", () => {
  assert.deepEqual(classifyFixSupport("origami 0.4.2 (style edition 2026)\n", MIN_FIX_VERSION), {
    kind: "no",
    version: "0.4.2",
  });
  assert.deepEqual(classifyFixSupport("origami 0.6.0 (style edition 2026)\n", MIN_FIX_VERSION), { kind: "yes" });
});

test("an unreadable version is unknown, not too old", () => {
  assert.deepEqual(classifyFixSupport("", MIN_FIX_VERSION), { kind: "unknown" });
  assert.deepEqual(classifyFixSupport("something else", MIN_FIX_VERSION), { kind: "unknown" });
  assert.deepEqual(classifyFixSupport("{}", MIN_FIX_VERSION), { kind: "unknown" });
});
