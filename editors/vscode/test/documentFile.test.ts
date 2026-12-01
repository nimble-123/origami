import { test } from "node:test";
import * as assert from "node:assert/strict";
import { documentFile, parseRun } from "../src/diagnosticsModel";

// What `origami --stdin --stdin-filepath <dir>/z.prog.abap --diagnostics=json
// --config <dir>/origami.toml` wrote to stderr for an origami.toml with the
// unknown key `foo` and the text `data a type i.`, which it formatted.
const NAME = "/w/z.prog.abap";
const STDERR =
  '{"schema":1,"version":"0.6.0","style_edition":"2026","truncated":false,"files":[' +
  '{"path":"/w/origami.toml","language":null,"changed":false,"status":"skipped","diagnostics":[{"code":"W101","severity":"warning","message":"Unknown config key `foo`","range":{"start":{"line":1,"column":1,"offset":0},"end":{"line":1,"column":1,"offset":0}}}]},' +
  '{"path":"/w/z.prog.abap","language":"abap","changed":true,"status":"formatted","diagnostics":[]}]}\n';

test("with a warning about origami.toml, the document is the second entry", () => {
  const run = parseRun(STDERR);
  assert.equal(run?.files[0].changed, false);
  const doc = documentFile(run, NAME);
  assert.equal(doc?.path, NAME);
  assert.equal(doc?.changed, true);
  assert.equal(doc?.status, "formatted");
});

test("a run without config entry has only the document", () => {
  const run = parseRun(
    '{"schema":1,"version":"0.6.0","style_edition":"2026","truncated":false,"files":[{"path":"<stdin>","language":"abap","changed":false,"status":"unchanged","diagnostics":[]}]}',
  );
  assert.equal(documentFile(run, "Z.abap")?.path, "<stdin>");
});

test("a path that differs from the name (separators) still finds the last entry", () => {
  const run = parseRun(STDERR);
  assert.equal(documentFile(run, "C:\\w\\z.prog.abap")?.changed, true);
});

test("no run, no entry", () => {
  assert.equal(documentFile(undefined, NAME), undefined);
});
