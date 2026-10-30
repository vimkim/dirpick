#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.10"
# dependencies = ["pillow==13.0.0", "pyte==0.8.2"]
# ///
"""Capture the real app in a PTY and render its terminal cells to README PNGs.

Run `cargo build --locked`, then `uv run scripts/readme_screenshots.py`.
Requires Linux, Git, and DejaVu Sans Mono (or --font pointing to a mono TTF).
"""

import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from PIL import Image, ImageDraw, ImageFont
import pyte

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tests"))
from pty_support import Picker

COLUMNS, ROWS = 104, 28
BACKGROUND, FOREGROUND = "#1e1e2e", "#cdd6f4"


def color(value, default):
    if value == "default":
        return default
    if len(value) == 6 and all(c in "0123456789abcdef" for c in value.lower()):
        return "#" + value
    return value


def render(picker, destination, font_path):
    screen = pyte.Screen(COLUMNS, ROWS)
    pyte.Stream(screen).feed(picker.output.decode("utf-8"))
    assert "\n".join(screen.display) == picker.screen.text(), "Terminal parsers disagree"
    font = ImageFont.truetype(str(font_path), 26)
    cell_width = round(font.getlength("M"))
    cell_height = sum(font.getmetrics())
    padding = 24
    size = (COLUMNS * cell_width + padding * 2, ROWS * cell_height + padding * 2)
    image = Image.new("RGB", size, BACKGROUND)
    draw = ImageDraw.Draw(image)
    for row in range(ROWS):
        for column in range(COLUMNS):
            cell = screen.buffer[row][column]
            foreground = color(cell.fg, FOREGROUND)
            background = color(cell.bg, BACKGROUND)
            if cell.reverse:
                foreground, background = background, foreground
            x, y = padding + column * cell_width, padding + row * cell_height
            draw.rectangle((x, y, x + cell_width - 1, y + cell_height - 1), fill=background)
            if cell.data.strip():
                draw.text((x, y), cell.data, font=font, fill=foreground,
                          stroke_width=1 if cell.bold else 0)
    if not screen.cursor.hidden:
        x = padding + screen.cursor.x * cell_width
        y = padding + (screen.cursor.y + 1) * cell_height - 3
        draw.line((x, y, x + cell_width - 1, y), fill=FOREGROUND, width=2)
    image.save(destination, optimize=True)
    print(f"{destination.relative_to(ROOT)}: {size[0]}×{size[1]}")


def capture(binary, root, output, font):
    picker = Picker(str(binary), str(root), COLUMNS, ROWS,
                    environment={"GIT_CONFIG_GLOBAL": os.devnull,
                                 "GIT_CONFIG_NOSYSTEM": "1"})
    try:
        picker.wait("src/main.rs")
        picker.send("src\t^src/", "files ·")
        picker.send(b"\x1b[Z", "> Query")
        picker.send(b"\x0e\x0e", "> src/main.rs")
        picker.wait("fn run()")
        render(picker, output / "files.png", font)

        picker.send(b"\x1b", " NORMAL ")
        picker.send("c", "[c Contents]")
        picker.send("/\x15cancelled", "matching lines")
        picker.send(b"\x1b", " NORMAL ")
        picker.wait("Scanning", absent=True)
        picker.wait("cancel.cancelled()")
        picker.wait("Lines ")
        picker.wait("Loading preview", absent=True)
        render(picker, output / "contents.png", font)

        picker.send("/\x15\t\x15", "> Include")
        picker.send(b"\x1b", " NORMAL ")
        picker.send("d", "[d Directories]")
        picker.wait("Scanning", absent=True)
        # Select src rather than relying on the order of other directories.
        picker.send("/src", "> src")
        picker.send(b"\x1b", " NORMAL ")
        picker.wait("action.rs")
        picker.wait("worker.rs")
        render(picker, output / "directories.png", font)

        picker.send(b"\x03")
        assert picker.finish() == b"", "The app wrote unexpected stdout"
    finally:
        picker.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/debug/dirpick")
    parser.add_argument("--font", type=Path)
    args = parser.parse_args()
    if args.font is None:
        args.font = Path(subprocess.check_output(
            ["fc-match", "DejaVu Sans Mono", "-f", "%{file}"], text=True))
    output = ROOT / "assets/readme"
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="dirpick-", dir="/var/tmp") as directory:
        fixture = Path(directory)
        for name in ["src", "tests", "integrations"]:
            shutil.copytree(ROOT / name, fixture / name,
                            ignore=shutil.ignore_patterns("__pycache__"))
        for name in ["Cargo.toml", "Cargo.lock", ".gitignore"]:
            shutil.copyfile(ROOT / name, fixture / name)
        subprocess.run(["git", "init", "--quiet", str(fixture)], check=True)
        capture(args.binary.resolve(), fixture, output, args.font)


if __name__ == "__main__":
    main()
