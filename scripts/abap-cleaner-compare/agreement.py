#!/usr/bin/env python3
"""How much origami changes code that ABAP Cleaner has formatted.

Formats every `.abap` file under the given folders with ABAP Cleaner's
layout profile (`Compare.java format-all`), then runs origami over that
output once per style and counts the files origami leaves unchanged and the
changed lines (`diff` lines starting with `<` or `>`). Line endings are
normalized to LF with a final line break first, as origami keeps the line
endings of its input. The repository is not changed; everything happens in
a temporary folder.

    cargo build --release -p abap-origami
    ABAP_CLEANER_PLUGINS=…/plugins \\
      python3 scripts/abap-cleaner-compare/agreement.py path/to/repo/src …

See docs/STYLE.md, "The cleaner style", for the result on public code.
"""

import argparse
import difflib
import os
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ORIGAMI = ROOT / "target" / "release" / "origami"
STYLES = ("aligned", "cleaner")


def plugins():
    p = os.environ.get("ABAP_CLEANER_PLUGINS")
    if not p:
        sys.exit("set ABAP_CLEANER_PLUGINS to the plugins folder of ABAP Cleaner")
    return os.path.expanduser(p)


def normalize(text):
    text = text.replace("\r\n", "\n")
    return text if text.endswith("\n") else text + "\n"


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("folders", nargs="+", type=Path)
    ap.add_argument("--origami", type=Path, default=ORIGAMI)
    args = ap.parse_args()
    files = sorted(p for d in args.folders for p in d.rglob("*.abap") if ".git" not in p.parts)
    if not files:
        sys.exit("no .abap files found")
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        cls = tmp / "classes"
        subprocess.run(
            ["javac", "-cp", f"{plugins()}/*", "-d", str(cls), str(HERE / "Compare.java")],
            check=True,
        )
        lst = tmp / "files.txt"
        lst.write_text("".join(f"{p}\n" for p in files))
        out = tmp / "cleaner"
        out.mkdir()
        subprocess.run(
            ["java", "-Xmx2g", "-cp", f"{cls}:{plugins()}/*", "Compare", "format-all", str(lst), str(out)],
            check=True,
        )
        unchanged = dict.fromkeys(STYLES, 0)
        changed_lines = dict.fromkeys(STYLES, 0)
        total_lines = 0
        for i, f in enumerate(files):
            src = normalize((out / f"{i}.abap").read_text())
            total_lines += src.count("\n")
            for style in STYLES:
                r = subprocess.run(
                    [str(args.origami), "--no-config", "--style", style, "--stdin", "--stdin-filepath", f.name],
                    input=src, text=True, capture_output=True,
                )
                got = r.stdout if r.returncode in (0, 1) and r.stdout else src
                diff = [
                    line for line in difflib.ndiff(src.splitlines(), got.splitlines())
                    if line.startswith(("- ", "+ "))
                ]
                unchanged[style] += not diff
                changed_lines[style] += len(diff)
    print(f"{len(files)} files, {total_lines} lines formatted by ABAP Cleaner's layout profile")
    for style in STYLES:
        share = 100 * unchanged[style] / len(files)
        print(f"  style {style:8} unchanged files {unchanged[style]:5} ({share:4.1f} %), changed lines {changed_lines[style]}")


if __name__ == "__main__":
    main()
