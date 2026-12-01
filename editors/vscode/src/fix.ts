// `origami fix` in the editor: the command line, and the reading of what the
// command did. No VS Code imports, so the node test runner can load it.
//
// The CLI has no signal for "no rule is enabled": it exits 0, writes the
// input formatted, and reports nothing. Since a rule changes tokens and the
// formatter never does, a fix result equal to the plain formatted text means
// no rewrite happened (no rule listed, none applies to this language or file,
// or all were discarded). That is what `classifyFix` looks at.

import { JsonDiagnostic, JsonFile, JsonRun } from "./diagnosticsModel";

export const FIX_DOCS_URL = "https://github.com/nimble-123/origami/blob/main/docs/REWRITES.md";

/** `origami fix` exists from this version on. */
export const MIN_FIX_VERSION = "0.6.0";

export interface CliOptions {
  /** `fix` runs `origami fix`; undefined runs the formatter. */
  command?: "fix";
  /** `--stdin-filepath`. */
  name: string;
  language?: "abap" | "cds";
  useConfig: boolean;
  configPath?: string;
  /** `--lines` arguments; `origami fix` rejects them, so they are dropped for it. */
  lines?: readonly string[];
}

export function cliArgs(o: CliOptions): string[] {
  const args = o.command === "fix" ? ["fix"] : [];
  args.push("--stdin", "--stdin-filepath", o.name, "--diagnostics=json");
  if (o.command !== "fix") {
    args.push(...(o.lines ?? []));
  }
  if (o.language) {
    args.push("--language", o.language);
  }
  if (!o.useConfig) {
    args.push("--no-config");
  } else if (o.configPath) {
    args.push("--config", o.configPath);
  }
  return args;
}

export interface FixInput {
  /** Status of the run: `ok`, `error`, `timeout`, `failed` or `cancelled`. */
  status: string;
  /** Exit code of the process, if it ran to its end. */
  code?: number | null;
  /** The text on stdout; undefined if it equals the input or on failure. */
  text?: string;
  run?: JsonRun;
}

export type FixClass =
  /** Rewrites (and formatting) to preview. */
  | { kind: "changed"; text: string }
  /** No rewrite: no rule listed, none applies, or all were discarded.
   * `notes`: the texts of W005 and W102, which say why. */
  | { kind: "no-rewrite"; notes: string[] }
  /** Nothing changes (when the formatted text is not known). */
  | { kind: "unchanged" }
  /** Structural error in the document (E001 to E005, exit 2). */
  | { kind: "structural" }
  /** Configuration or usage error (E020, E021; exit 3), with its text. */
  | { kind: "config"; message: string }
  | { kind: "failed" };

/** The entry of a run for the document: the last one (entries for the
 * configuration file come first). */
function documentFile(run: JsonRun | undefined): JsonFile | undefined {
  return run?.files[run.files.length - 1];
}

function warnings(run: JsonRun | undefined): JsonDiagnostic[] {
  return (run?.files ?? [])
    .flatMap((f) => f.diagnostics)
    .filter((d) => d.code === "W005" || d.code === "W102");
}

/** The run as formatting reports it (one file): the diagnostics of the
 * document, and W102, which the CLI attaches to `origami.toml`. */
export function documentRun(run: JsonRun | undefined): JsonRun | undefined {
  const doc = documentFile(run);
  if (!run || !doc) {
    return run;
  }
  const w102 = run.files.filter((f) => f !== doc).flatMap((f) => f.diagnostics.filter((d) => d.code === "W102"));
  return { ...run, files: [{ ...doc, diagnostics: [...doc.diagnostics, ...w102] }] };
}

/** `original`: the document text; `formatted`: its text from the plain
 * formatter, undefined if that run failed. */
export function classifyFix(fix: FixInput, original: string, formatted: string | undefined): FixClass {
  switch (fix.status) {
    case "ok":
      break;
    case "error":
      return { kind: "structural" };
    case "failed": {
      const e = (fix.run?.files ?? [])
        .flatMap((f) => f.diagnostics)
        .find((d) => d.severity === "error" && (d.code === "E020" || d.code === "E021"));
      return fix.code === 3 && e ? { kind: "config", message: e.message } : { kind: "failed" };
    }
    default:
      return { kind: "failed" };
  }
  const after = fix.text ?? original;
  if (formatted !== undefined && after === formatted) {
    return { kind: "no-rewrite", notes: warnings(fix.run).map((d) => `${d.code}: ${d.message}`) };
  }
  return fix.text === undefined ? { kind: "unchanged" } : { kind: "changed", text: fix.text };
}
