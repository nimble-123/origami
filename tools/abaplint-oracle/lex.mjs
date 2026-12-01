// Independent lexer oracle for origami CI (not shipped).
//
// Reads file paths from stdin, one per line, and prints NDJSON to stdout, one
// line per file: {"path", "tokens": [{"type", "text", "row", "col"}],
// "statements": [{"type", "row", "col"}], "ifs": [[row, col, row, col]]}.
// abaplint's punctuation and operator token types encode adjacent whitespace
// (for example `WParenLeft` vs `ParenLeft`); word tokens do not. A statement's
// type is abaplint's statement class (`If`, `Data`, …); `Unknown` is a
// statement abaplint cannot parse. A chain counts once per element. "ifs"
// holds, for each `IF` block of abaplint's structure, where its `IF` and its
// `ENDIF` start; it is empty when abaplint builds no structure for the file.

import { readFileSync } from "node:fs";
import { basename } from "node:path";
import { MemoryFile, Registry, Statements, Structures } from "@abaplint/core";

const input = readFileSync(0, "utf8");
const paths = input.split(/\r?\n/).filter((l) => l.length > 0);

for (const path of paths) {
  const text = readFileSync(path, "utf8");
  // abaplint derives the object from the abapGit file name.
  const name = basename(path).replace(/^.*__/, "");
  const reg = new Registry();
  reg.addFile(new MemoryFile(name, text));
  reg.parse();
  const tokens = [];
  const statements = [];
  const ifs = [];
  for (const obj of reg.getObjects()) {
    for (const file of obj.getABAPFiles?.() ?? []) {
      for (const t of file.getTokens()) {
        tokens.push({
          type: t.constructor.name,
          text: t.getStr(),
          row: t.getRow(),
          col: t.getCol(),
        });
      }
      for (const s of file.getStatements()) {
        const start = s.getStart();
        statements.push({ type: s.get().constructor.name, row: start.getRow(), col: start.getCol() });
      }
      for (const block of file.getStructure()?.findAllStructures(Structures.If) ?? []) {
        const open = block.findDirectStatement(Statements.If)?.getStart();
        const close = block.findDirectStatement(Statements.EndIf)?.getStart();
        if (open && close) {
          ifs.push([open.getRow(), open.getCol(), close.getRow(), close.getCol()]);
        }
      }
    }
  }
  process.stdout.write(JSON.stringify({ path, tokens, statements, ifs }) + "\n");
}
