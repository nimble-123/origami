import { test } from "node:test";
import * as assert from "node:assert/strict";
import { JsonDiagnostic, problemSeverity } from "../src/diagnosticsModel";

function diag(code: string, severity: JsonDiagnostic["severity"]): JsonDiagnostic {
  const p = { line: 1, column: 1, offset: 0 };
  return { code, severity, message: "m", range: { start: p, end: p } };
}

test("warnings are shown as warnings, W006 and W007 like the others", () => {
  for (const code of ["W001", "W002", "W004", "W005", "W006", "W007", "W101", "W102"]) {
    assert.equal(problemSeverity(diag(code, "warning")), "warning", code);
  }
});

test("W003 is left out of the Problems panel", () => {
  assert.equal(problemSeverity(diag("W003", "warning")), undefined);
});

test("errors and internal errors are errors, info is information", () => {
  assert.equal(problemSeverity(diag("E003", "error")), "error");
  assert.equal(problemSeverity(diag("X002", "internal")), "error");
  assert.equal(problemSeverity(diag("I001", "info")), "information");
});
