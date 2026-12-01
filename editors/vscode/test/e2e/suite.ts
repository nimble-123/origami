// End-to-end tests inside a real VS Code: the extension formats a file
// through the standard format-document API, and reports structural errors
// as diagnostics without changing the file.

import * as assert from "node:assert/strict";
import * as fs from "node:fs";
import * as path from "node:path";
import * as vscode from "vscode";

type Test = [name: string, body: () => Promise<void>];

async function openAndFormat(name: string, text: string, folder?: string): Promise<vscode.TextDocument> {
  const dir = process.env.ORIGAMI_E2E_WORKSPACE;
  assert.ok(dir, "ORIGAMI_E2E_WORKSPACE not set");
  const file = path.join(dir, folder ?? "", name);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text);
  const doc = await vscode.workspace.openTextDocument(file);
  await vscode.window.showTextDocument(doc);
  const edits = await vscode.commands.executeCommand<vscode.TextEdit[]>(
    "vscode.executeFormatDocumentProvider",
    doc.uri,
    { tabSize: 2, insertSpaces: true },
  );
  if (edits && edits.length > 0) {
    const we = new vscode.WorkspaceEdit();
    we.set(doc.uri, edits);
    assert.ok(await vscode.workspace.applyEdit(we), "applyEdit failed");
  }
  return doc;
}

async function waitFor<T>(get: () => T | undefined, ms = 5000): Promise<T> {
  const end = Date.now() + ms;
  for (;;) {
    const v = get();
    if (v !== undefined) {
      return v;
    }
    if (Date.now() > end) {
      throw new Error("timed out");
    }
    await new Promise((r) => setTimeout(r, 50));
  }
}

async function openFile(name: string, text: string, folder?: string): Promise<vscode.TextDocument> {
  const dir = process.env.ORIGAMI_E2E_WORKSPACE;
  assert.ok(dir, "ORIGAMI_E2E_WORKSPACE not set");
  const file = path.join(dir, folder ?? "", name);
  fs.writeFileSync(file, text);
  const doc = await vscode.workspace.openTextDocument(file);
  await vscode.window.showTextDocument(doc);
  return doc;
}

function activeDiff(): vscode.TabInputTextDiff | undefined {
  const input = vscode.window.tabGroups.activeTabGroup.activeTab?.input;
  return input instanceof vscode.TabInputTextDiff && input.modified.scheme === "origami-preview"
    ? input
    : undefined;
}

function previewTabs(): number {
  return vscode.window.tabGroups.all
    .flatMap((g) => g.tabs)
    .filter((t) => t.input instanceof vscode.TabInputTextDiff && t.input.modified.scheme === "origami-preview")
    .length;
}

/** A folder with an origami.toml; its documents get that configuration. */
function folderWith(name: string, toml: string): string {
  const dir = process.env.ORIGAMI_E2E_WORKSPACE;
  assert.ok(dir, "ORIGAMI_E2E_WORKSPACE not set");
  fs.mkdirSync(path.join(dir, name), { recursive: true });
  fs.writeFileSync(path.join(dir, name, "origami.toml"), toml);
  return name;
}

const FIX_SOURCE = "IF a EQ b.\nENDIF.\nCHECK NOT a IS INITIAL.\n";
const FIX_RESULT = "IF a = b.\nENDIF.\nCHECK a IS NOT INITIAL.\n";
const FIX_RULES = '[fix]\nrules = ["ABAP-FIX-001", "ABAP-FIX-002"]\n';

const tests: Test[] = [
  [
    "activates in an abapGit-style workspace",
    async () => {
      const ext = vscode.extensions.all.find((e) => e.packageJSON.name === "abap-origami");
      assert.ok(ext, "extension not installed");
      await waitFor(() => (ext.isActive ? true : undefined));
    },
  ],
  [
    "formats an ABAP file",
    async () => {
      const doc = await openAndFormat("z_e2e.prog.abap", "data lv_a type i.\nlv_a   =   1.\n");
      assert.equal(doc.getText(), "DATA lv_a TYPE i.\n\nlv_a = 1.\n");
    },
  ],
  [
    "formats a CDS view",
    async () => {
      const doc = await openAndFormat(
        "zi_e2e.ddls.asddls",
        "define view entity ZI_E2E as select from t {\nkey id,\nname\n}\n",
      );
      assert.equal(
        doc.getText(),
        "define view entity ZI_E2E\n  as select from t\n\n{\n  key id,\n\n      name\n}\n",
      );
    },
  ],
  [
    "leaves a file with a structural error unchanged and reports it",
    async () => {
      const text = "lv_a   =   1\n";
      const doc = await openAndFormat("z_e2e_err.prog.abap", text);
      assert.equal(doc.getText(), text);
      const diags = await waitFor(() => {
        const d = vscode.languages.getDiagnostics(doc.uri);
        return d.length > 0 ? d : undefined;
      });
      assert.equal(diags[0].source, "origami");
      assert.equal(String(diags[0].code), "E003");
    },
  ],
  [
    "formats a document although origami.toml has a warning",
    async () => {
      const dir = process.env.ORIGAMI_E2E_WORKSPACE;
      assert.ok(dir);
      // An unknown key is W101; the run then lists origami.toml before the document.
      fs.mkdirSync(path.join(dir, "w101"), { recursive: true });
      fs.writeFileSync(path.join(dir, "w101", "origami.toml"), "foo = 1\n");
      const doc = await openAndFormat("w101/z_e2e_w101.prog.abap", "data lv_a type i.\n");
      assert.equal(doc.getText(), "DATA lv_a TYPE i.\n");
      const diags = await waitFor(() => {
        const d = vscode.languages.getDiagnostics(doc.uri);
        return d.length > 0 ? d : undefined;
      });
      assert.equal(String(diags[0].code), "W101");
    },
  ],
  [
    "formats only the selected lines",
    async () => {
      const dir = process.env.ORIGAMI_E2E_WORKSPACE;
      assert.ok(dir);
      const file = path.join(dir, "z_e2e_range.prog.abap");
      fs.writeFileSync(file, "lv_a   =   1.\nlv_b   =   2.\nlv_c   =   3.\n");
      const doc = await vscode.workspace.openTextDocument(file);
      await vscode.window.showTextDocument(doc);
      const edits = await vscode.commands.executeCommand<vscode.TextEdit[]>(
        "vscode.executeFormatRangeProvider",
        doc.uri,
        new vscode.Range(1, 0, 1, 5),
        { tabSize: 2, insertSpaces: true },
      );
      const we = new vscode.WorkspaceEdit();
      we.set(doc.uri, edits ?? []);
      assert.ok(await vscode.workspace.applyEdit(we));
      assert.equal(doc.getText(), "lv_a   =   1.\nlv_b = 2.\nlv_c   =   3.\n");
    },
  ],
  [
    "is idempotent: a formatted file gets no edits",
    async () => {
      const doc = await openAndFormat("z_e2e_ok.prog.abap", "lv_a = 1.\n");
      const edits = await vscode.commands.executeCommand<vscode.TextEdit[]>(
        "vscode.executeFormatDocumentProvider",
        doc.uri,
        { tabSize: 2, insertSpaces: true },
      );
      assert.equal(edits?.length ?? 0, 0);
    },
  ],
  [
    "preview shows the formatted text, Apply makes the document equal to it",
    async () => {
      const doc = await openFile("z_e2e_prev.prog.abap", "data lv_a type i.\nlv_a   =   1.\n");
      const result = await vscode.commands.executeCommand<string>("origami.previewChanges");
      assert.equal(result, "opened");
      const diff = await waitFor(activeDiff);
      const left = await vscode.workspace.openTextDocument(diff.original);
      const right = await vscode.workspace.openTextDocument(diff.modified);
      assert.equal(left.getText(), "data lv_a type i.\nlv_a   =   1.\n");
      assert.equal(right.getText(), "DATA lv_a TYPE i.\n\nlv_a = 1.\n");
      assert.equal(doc.getText(), "data lv_a type i.\nlv_a   =   1.\n", "preview changed the document");
      assert.equal(await vscode.commands.executeCommand<string>("origami.applyPreview"), "applied");
      assert.equal(doc.getText(), "DATA lv_a TYPE i.\n\nlv_a = 1.\n");
      assert.ok(doc.isDirty, "document should stay unsaved");
      await waitFor(() => (previewTabs() === 0 ? true : undefined));
    },
  ],
  [
    "Apply after an edit keeps the edit",
    async () => {
      const doc = await openFile("z_e2e_prev_edit.prog.abap", "lv_a   =   1.\n");
      assert.equal(await vscode.commands.executeCommand<string>("origami.previewChanges"), "opened");
      const diff = await waitFor(activeDiff);
      const we = new vscode.WorkspaceEdit();
      we.insert(doc.uri, new vscode.Position(1, 0), "lv_b   =   2.\n");
      assert.ok(await vscode.workspace.applyEdit(we));
      assert.equal(await vscode.commands.executeCommand<string>("origami.applyPreview", diff.modified), "applied");
      assert.equal(doc.getText(), "lv_a = 1.\nlv_b = 2.\n");
    },
  ],
  [
    "preview of a structural error opens no diff and reports it",
    async () => {
      const doc = await openFile("z_e2e_prev_err.prog.abap", "lv_a   =   2\n");
      assert.equal(await vscode.commands.executeCommand<string>("origami.previewChanges"), "error");
      assert.equal(activeDiff(), undefined);
      const diags = await waitFor(() => {
        const d = vscode.languages.getDiagnostics(doc.uri);
        return d.length > 0 ? d : undefined;
      });
      assert.equal(String(diags[0].code), "E003");
    },
  ],
  [
    "preview of a formatted file says there is nothing to change",
    async () => {
      await openFile("z_e2e_prev_ok.prog.abap", "lv_a = 1.\n");
      assert.equal(await vscode.commands.executeCommand<string>("origami.previewChanges"), "unchanged");
      assert.equal(activeDiff(), undefined);
    },
  ],
  [
    "Preview Fix shows the rewritten text, Apply makes the document equal to it",
    async () => {
      const folder = folderWith("fix_on", FIX_RULES);
      const doc = await openFile("z_fix.prog.abap", FIX_SOURCE, folder);
      assert.equal(await vscode.commands.executeCommand<string>("origami.previewFix"), "opened");
      const diff = await waitFor(activeDiff);
      const left = await vscode.workspace.openTextDocument(diff.original);
      const right = await vscode.workspace.openTextDocument(diff.modified);
      assert.equal(left.getText(), FIX_SOURCE);
      assert.equal(right.getText(), FIX_RESULT);
      assert.equal(doc.getText(), FIX_SOURCE, "preview changed the document");
      assert.equal(await vscode.commands.executeCommand<string>("origami.applyPreview"), "applied");
      assert.equal(doc.getText(), FIX_RESULT);
      assert.ok(doc.isDirty, "document should stay unsaved");
      await waitFor(() => (previewTabs() === 0 ? true : undefined));
    },
  ],
  [
    "formatting never runs fix",
    async () => {
      const folder = folderWith("fix_on", FIX_RULES);
      const doc = await openAndFormat("z_fix_format.prog.abap", "if a EQ b.\nendif.\n", folder);
      assert.equal(doc.getText(), "IF a EQ b.\nENDIF.\n");
    },
  ],
  [
    "Apply refuses when the document changed after Preview Fix",
    async () => {
      const folder = folderWith("fix_on", FIX_RULES);
      const doc = await openFile("z_fix_stale.prog.abap", FIX_SOURCE, folder);
      assert.equal(await vscode.commands.executeCommand<string>("origami.previewFix"), "opened");
      const diff = await waitFor(activeDiff);
      const we = new vscode.WorkspaceEdit();
      we.insert(doc.uri, new vscode.Position(0, 0), "* edited\n");
      assert.ok(await vscode.workspace.applyEdit(we));
      assert.equal(await vscode.commands.executeCommand<string>("origami.applyPreview", diff.modified), "stale");
      assert.equal(doc.getText(), "* edited\n" + FIX_SOURCE);
    },
  ],
  [
    "Preview Fix without a rule in origami.toml opens no diff",
    async () => {
      const folder = folderWith("fix_off", "line_width = 100\n");
      const doc = await openFile("z_fix_off.prog.abap", FIX_SOURCE, folder);
      assert.equal(await vscode.commands.executeCommand<string>("origami.previewFix"), "no-rewrite");
      assert.equal(activeDiff(), undefined);
      assert.equal(doc.getText(), FIX_SOURCE);
    },
  ],
  [
    "Preview Fix with a rule that needs abap_release warns (W102) and opens no diff",
    async () => {
      const folder = folderWith("fix_rel", '[fix]\nrules = ["ABAP-FIX-006"]\n');
      const doc = await openFile("z_fix_rel.prog.abap", "a = a + 1.\n", folder);
      assert.equal(await vscode.commands.executeCommand<string>("origami.previewFix"), "no-rewrite");
      const diags = await waitFor(() => {
        const d = vscode.languages.getDiagnostics(doc.uri);
        return d.length > 0 ? d : undefined;
      });
      assert.equal(String(diags[0].code), "W102");
    },
  ],
  [
    "Preview Fix with an unknown rule in origami.toml reports it and opens no diff",
    async () => {
      const folder = folderWith("fix_bad", '[fix]\nrules = ["ABAP-FIX-099"]\n');
      await openFile("z_fix_bad.prog.abap", FIX_SOURCE, folder);
      assert.equal(await vscode.commands.executeCommand<string>("origami.previewFix"), "failed");
      assert.equal(activeDiff(), undefined);
    },
  ],
  [
    "Preview Fix of a structural error opens no diff and reports it",
    async () => {
      const folder = folderWith("fix_on", FIX_RULES);
      const doc = await openFile("z_fix_err.prog.abap", "lv_a   =   2\n", folder);
      assert.equal(await vscode.commands.executeCommand<string>("origami.previewFix"), "error");
      assert.equal(activeDiff(), undefined);
      const diags = await waitFor(() => {
        const d = vscode.languages.getDiagnostics(doc.uri);
        return d.length > 0 ? d : undefined;
      });
      assert.equal(String(diags[0].code), "E003");
    },
  ],
];

// Entry point called by the VS Code test host.
export async function run(): Promise<void> {
  let failed = 0;
  for (const [name, body] of tests) {
    try {
      await body();
      console.log(`ok   ${name}`);
    } catch (e) {
      failed += 1;
      console.log(`FAIL ${name}\n${e instanceof Error ? e.stack : String(e)}`);
    }
  }
  console.log(`e2e: ${tests.length - failed} passed, ${failed} failed`);
  if (failed > 0) {
    throw new Error(`${failed} e2e test(s) failed`);
  }
}
