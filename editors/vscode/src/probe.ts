// Reading the result of `origami --version --json --config FILE`. No VS Code
// imports, so the node test runner can load it.

export type Probe =
  /** The binary satisfies required_version (or the file sets none). */
  | { kind: "satisfied" }
  /** The binary does not satisfy required_version or layout_revision, or cannot answer the question. */
  | { kind: "unsatisfied" }
  /** Timeout or spawn error: says nothing about the binary, so do not remember it. */
  | { kind: "transient" }
  /** Exit 3: origami.toml is invalid (or required_version is not a valid range). */
  | { kind: "config"; message: string };

/** The part of `execFile`'s error that matters here. */
export interface ProbeError {
  /** Exit status (number) or system error such as `ENOENT` (string). */
  code?: number | string | null;
  /** True if the process was killed, for example by the timeout. */
  killed?: boolean;
  message: string;
}

export function classifyProbe(err: ProbeError | null, stdout: string, stderr: string): Probe {
  if (err) {
    if (err.killed || typeof err.code === "string") {
      return { kind: "transient" };
    }
    if (err.code === 3) {
      const message = stderr.trim().replace(/^origami:\s*/, "");
      return { kind: "config", message: message || err.message };
    }
    return { kind: "unsatisfied" };
  }
  try {
    const v = JSON.parse(stdout) as {
      satisfies_required_version: boolean | null;
      /** From 0.9: `layout_revision` of origami.toml (absent in older binaries). */
      satisfies_layout_revision?: boolean | null;
    };
    const unsatisfied = v.satisfies_required_version === false || v.satisfies_layout_revision === false;
    return { kind: unsatisfied ? "unsatisfied" : "satisfied" };
  } catch {
    return { kind: "unsatisfied" };
  }
}

export type FixSupport =
  | { kind: "yes" }
  /** The binary predates `origami fix`. */
  | { kind: "no"; version: string }
  /** The version could not be read: try `origami fix` anyway. */
  | { kind: "unknown" };

/** Reads the output of `origami --version --json` (or the plain `origami
 * X.Y.Z …` line of a binary without `--json`) for `origami fix`, which exists
 * from `minimum` ("0.6.0") on. */
export function classifyFixSupport(stdout: string, minimum: string): FixSupport {
  let version: string | undefined;
  try {
    const v = (JSON.parse(stdout) as { version?: unknown }).version;
    version = typeof v === "string" ? v : undefined;
  } catch {
    version = /^origami (\S+)/.exec(stdout.trim())?.[1];
  }
  const found = /^(\d+)\.(\d+)\.(\d+)/.exec(version ?? "");
  const need = /^(\d+)\.(\d+)\.(\d+)$/.exec(minimum);
  if (!version || !found || !need) {
    return { kind: "unknown" };
  }
  for (let i = 1; i <= 3; i++) {
    if (Number(found[i]) !== Number(need[i])) {
      return Number(found[i]) > Number(need[i]) ? { kind: "yes" } : { kind: "no", version };
    }
  }
  return { kind: "yes" };
}
