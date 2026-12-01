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
// For a DDLS or DDLX file (`.asddls`, `.asddlxs`), "cds" holds the leaves
// of its annotations as abaplint's CDS parser reads them, in order:
// [introducer, path, value tokens] (docs/REWRITES.md, "CDS sources (E4)"),
// or null when the parser fails.

import { readFileSync } from "node:fs";
import { basename } from "node:path";
import { CDSParser, MemoryFile, Registry, Statements, Structures } from "@abaplint/core";

const kind = (n) => n.get().constructor.name;
const isToken = (n) => n.constructor.name.includes("Token");
const texts = (n) => (isToken(n) ? [n.getFirstToken().getStr()] : n.getChildren().flatMap(texts));

// The leaves of the items of `nodes` (the children of an annotation after
// its first token, or of an object between its braces), under `path`;
// `name` holds the identifiers read so far of the first item's name.
function leaves(nodes, intro, path, out, name = []) {
  for (const n of nodes) {
    const k = isToken(n) ? null : kind(n);
    if (k === "CDSName") {
      name.push(texts(n).join(""));
    } else if (k === "CDSAnnotationObject") {
      leaves(n.getChildren().slice(1, -1), intro, path.concat(name), out);
      name = [];
    } else if (k === "CDSAnnotationArray" || k === "CDSAnnotationSimple") {
      out.push([intro, path.concat(name), texts(n)]);
      name = [];
    } else if (isToken(n) && n.getFirstToken().getStr() === "," && name.length > 0) {
      out.push([intro, path.concat(name), []]);
      name = [];
    } else if (isToken(n) && !["." , ":", ","].includes(n.getFirstToken().getStr())) {
      name.push(n.getFirstToken().getStr());
    }
  }
  if (name.length > 0) {
    out.push([intro, path.concat(name), []]);
  }
}

// The leaves of the annotations of a CDS file, or null.
function cds(name, text) {
  if (!/\.(asddls|asddlxs)$/.test(name)) {
    return undefined;
  }
  const tree = new CDSParser().parse(new MemoryFile(name, text));
  if (!tree) {
    return null;
  }
  const out = [];
  const walk = (n) => {
    if (isToken(n)) {
      return;
    }
    if (kind(n) === "CDSAnnotation") {
      const [first, ...rest] = n.getChildren();
      const head = first.getFirstToken().getStr();
      const intro = head.startsWith("@<") ? "@<" : "@";
      leaves(rest, intro, [], out, [head.slice(intro.length)]);
      return;
    }
    n.getChildren().forEach(walk);
  };
  walk(tree);
  return out;
}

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
  process.stdout.write(JSON.stringify({ path, tokens, statements, ifs, cds: cds(name, text) }) + "\n");
}
