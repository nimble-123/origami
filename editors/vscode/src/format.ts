// One formatting request: spawn origami with a text on stdin.
//
// Exit 0 or 5: the formatted text (or none if nothing changes). Exit 2: structural error, no edits, show the
// diagnostics. Any other exit, a timeout or a cancellation: no edits.

import * as vscode from "vscode";
import { spawn } from "node:child_process";
import * as os from "node:os";
import { computeEdits } from "./edits";
import { JsonRun, parseRun } from "./diagnosticsModel";
import { Resolved } from "./binary";
import { cliArgs } from "./fix";
import { targetFor } from "./uri";

/** Logs a line to the Output channel; `verbose` lines only with `origami.trace`. */
export type Log = (message: string, verbose?: boolean) => void;

/** `cancelled`: the request was cancelled (also by VS Code's own format-on-save
 * timeout); it says nothing about the document, so status bar and Problems
 * stay as they are. */
export type Status = "ok" | "error" | "timeout" | "failed" | "cancelled";

export interface Outcome {
  edits: vscode.TextEdit[];
  run?: JsonRun;
  status: Status;
}

export interface TextOutcome {
  /** The formatted text; undefined if nothing changes or on failure. */
  text?: string;
  run?: JsonRun;
  status: Status;
  /** Exit code, if the process ran to its end. */
  code?: number | null;
}

/** Timeout of a formatting request from the editor. */
export const FORMAT_TIMEOUT_MS = 2000;

/** 1-based inclusive line ranges for `--lines`; a range that ends at
 * column 0 of a later line does not include that line. */
export function linesArgs(ranges: readonly vscode.Range[]): string[] {
  return ranges.flatMap((r) => {
    const start = r.start.line + 1;
    let end = r.end.line + 1;
    if (r.end.character === 0 && r.end.line > r.start.line) {
      end -= 1;
    }
    return ["--lines", `${start}:${end}`];
  });
}

export async function formatDocument(
  document: vscode.TextDocument,
  resolved: Resolved,
  token: vscode.CancellationToken,
  log: Log,
  ranges: readonly vscode.Range[] = [],
): Promise<Outcome> {
  const original = document.getText();
  const o = await formatText(original, document, resolved, token, log, ranges, FORMAT_TIMEOUT_MS);
  const edits =
    o.text === undefined
      ? []
      : computeEdits(original, o.text).map(
          (e) =>
            new vscode.TextEdit(
              new vscode.Range(e.start.line, e.start.character, e.end.line, e.end.character),
              e.text,
            ),
        );
  return { edits, run: o.run, status: o.status };
}

/** Formats `text` as the content of `document` (its name, language and
 * configuration); with `command` "fix" it runs `origami fix`, which also
 * rewrites, and never takes `ranges`. */
export function formatText(
  text: string,
  document: vscode.TextDocument,
  resolved: Resolved,
  token: vscode.CancellationToken,
  log: Log,
  ranges: readonly vscode.Range[],
  timeoutMs: number,
  command?: "fix",
): Promise<TextOutcome> {
  const target = targetFor(document);
  const args = cliArgs({
    command,
    name: target.name,
    language: target.language,
    useConfig: target.useConfig,
    configPath: resolved.configPath,
    lines: linesArgs(ranges),
  });
  const folder = vscode.workspace.getWorkspaceFolder(document.uri);
  const cwd = folder?.uri.scheme === "file" ? folder.uri.fsPath : os.tmpdir();
  log(`${resolved.binary} ${args.join(" ")}`, true);

  return new Promise((resolve) => {
    const child = spawn(resolved.binary, args, { cwd });
    let stdout = "";
    let stderr = "";
    let settled = false;
    const finish = (o: TextOutcome) => {
      if (!settled) {
        settled = true;
        clearTimeout(timer);
        cancellation.dispose();
        resolve(o);
      }
    };
    const timer = setTimeout(() => {
      child.kill("SIGKILL");
      finish({ status: "timeout" });
    }, timeoutMs);
    const cancellation = token.onCancellationRequested(() => {
      child.kill("SIGKILL");
      finish({ status: "cancelled" });
    });
    child.stdout.setEncoding("utf8");
    child.stderr.setEncoding("utf8");
    child.stdout.on("data", (d: string) => (stdout += d));
    child.stderr.on("data", (d: string) => (stderr += d));
    child.on("error", (err) => {
      log(`origami: cannot start ${resolved.binary}: ${err.message}`);
      finish({ status: "failed" });
    });
    child.on("close", (code) => {
      const run = parseRun(stderr);
      if (stderr) {
        // Routine diagnostics of a finished run only with `origami.trace`;
        // the stderr of a failed run is the only record of why.
        log(stderr.trim(), code === 0 || code === 2 || code === 5);
      }
      if (code === 0 || code === 5) {
        // A run with a warning about origami.toml (W101, W102) lists the
        // configuration file first, so `fix` compares the texts instead.
        const changed = command === "fix" ? stdout !== text : (run?.files[0]?.changed ?? stdout !== text);
        if (!changed || stdout.length === 0) {
          finish({ run, status: "ok", code });
          return;
        }
        finish({ text: stdout, run, status: "ok", code });
      } else if (code === 2) {
        finish({ run, status: "error", code });
      } else {
        finish({ run, status: "failed", code });
      }
    });
    // The binary can exit before it has read all of stdin (an unknown flag, a
    // crash); the write then fails with EPIPE. 'close' decides the outcome.
    child.stdin.on("error", (err: NodeJS.ErrnoException) => {
      if (err.code !== "EPIPE") {
        log(`origami: cannot write to ${resolved.binary}: ${err.message}`);
      }
    });
    child.stdin.end(text, "utf8");
  });
}
