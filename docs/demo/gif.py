#!/usr/bin/env python3
"""Renders the animated terminal SVG of docs/assets/ as a GIF, for pages that do
not take SVG images (the Marketplace page of the VS Code extension).

    python3 docs/demo/gif.py            # editors/vscode/media/review-demo.gif

Run docs/demo/terminal.py first if the SVG changed. Needs `agent-browser`
(a headless Chrome driven from the command line) and `ffmpeg` on the PATH.

The SVG is animated with CSS. The script puts it inline in a page, pauses its
animations through the Web Animations API and sets their clock frame by frame
(`document.getAnimations()`, `currentTime`), so the result does not depend on
how fast the machine renders. One loop (the duration is read from the SVG) is
captured at twice its natural size, identical neighbours are merged into one
longer frame, and ffmpeg encodes it with a palette made for this clip.
"""
import hashlib
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SVG = ROOT / "docs/assets/review-demo-dark.svg"
OUT = ROOT / "editors/vscode/media/review-demo.gif"
FPS = 15
SCALE = 2
SHEET = "#1a1b26"  # the page behind the SVG: fills its rounded corners


def ab(*args: str) -> str:
    done = subprocess.run(["agent-browser", *args], check=True, capture_output=True, text=True)
    return done.stdout.strip()


def main() -> None:
    svg = SVG.read_text()
    width, height = (int(v) for v in re.search(r'viewBox="0 0 (\d+) (\d+)"', svg).groups())
    seconds = float(re.search(r"([\d.]+)s(?: steps\(\d+\))? infinite", svg).group(1))
    frames = round(seconds * FPS)
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        page = tmp / "page.html"
        page.write_text(
            f"<!doctype html><meta charset=utf-8><body style='margin:0;background:{SHEET}'>{svg}"
        )
        ab("set", "viewport", str(width), str(height), str(SCALE))
        ab("open", page.as_uri())
        names: list[Path] = []
        for i in range(frames):
            ms = i * 1000 / FPS
            ab(
                "eval",
                f"document.getAnimations().forEach(a => {{ a.pause(); a.currentTime = {ms}; }}); 0",
            )
            name = tmp / f"f{i:04d}.png"
            ab("screenshot", str(name))
            names.append(name)
        ab("close")

        # Merge identical neighbours: the clip is mostly still.
        runs: list[tuple[Path, int]] = []
        last = None
        for name in names:
            digest = hashlib.md5(name.read_bytes()).hexdigest()
            if digest == last:
                runs[-1] = (runs[-1][0], runs[-1][1] + 1)
            else:
                runs.append((name, 1))
                last = digest
        listing = tmp / "frames.txt"
        with listing.open("w") as f:
            for name, count in runs:
                f.write(f"file '{name}'\nduration {count / FPS:.6f}\n")
            f.write(f"file '{runs[-1][0]}'\n")  # the concat demuxer needs the last file again

        OUT.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(
            [
                "ffmpeg", "-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", str(listing),
                "-filter_complex",
                "[0:v]split[a][b];[a]palettegen=max_colors=64:stats_mode=full[p];"
                "[b][p]paletteuse=dither=none:diff_mode=rectangle",
                "-fps_mode", "vfr", "-loop", "0", str(OUT),
            ],
            check=True,
        )
    size = OUT.stat().st_size
    print(f"{OUT.relative_to(ROOT)}: {width * SCALE}x{height * SCALE}, {seconds} s, "
          f"{len(runs)} distinct of {frames} frames, {size / 1e6:.2f} MB")


if __name__ == "__main__":
    sys.exit(main())
