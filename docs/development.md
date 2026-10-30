# Develop Dirpick

[Back to the README](../README.md)

## Refresh terminal screenshots

The README screenshots show the real application at 104 columns × 28 rows.
The capture script copies this checkout's source files into a temporary Git
working tree, sends keyboard input through a PTY, and renders the terminal's
actual colors and cells to PNG. No application data or UI is mocked.

With [uv](https://docs.astral.sh/uv/), Git, Fontconfig, and DejaVu Sans Mono
available on Linux, run:

```sh
cargo build --locked
uv run scripts/readme_screenshots.py
```

The script declares its own Pillow and pyte dependencies. They are used only
to generate documentation assets. Pass `--font /path/to/monospace.ttf` to use
another font without Fontconfig, or `--binary /path/to/dirpick` to capture a
different build. Review all three PNGs in `assets/readme/` before committing.

## Check and build

```sh
cargo fetch --locked
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked
python3 -B scripts/dependency_notices.py --check
```

Tests use real filesystem and Git fixtures at the application session boundary.
The Linux PTY checks require Python 3. The Nu integration checks require Nushell.
PTY checks cover real input, path-filter errors, independent traversal toggles,
and syntax preview. They also cover exact OSC 52 bytes, stdout separation,
help, narrow panes, `NO_COLOR`, and restored terminal flags. Cursor checks audit
intermediate repaint commands, synchronized frame boundaries, and caret ordering
for terminals that ignore synchronized updates. Content tests cover
literal/regex matching, all source spans, line identity, stale events/actions,
file/entry/row/memory bounds, and missing files. Isolated fake editor processes
in real PTYs prove exact argv, all child streams on the terminal, terminal
release/reacquisition, and unchanged stdout on success and failure.
The release journeys cover all three modes at 120×32, 80×24, and 70×18, including
repeated resizing, field focus, Unicode editing, history, exact directory JSON,
and cancellation. The wrapper also changes an isolated Nu process's actual PWD
at each size. Failed editors include a child that leaves terminal modes raw.
Minimum-size PTYs page through all 50 source lines and all 50 directory children.
They also inspect emitted joined emoji, following text, combining marks, escaped
controls, and highlighting of a match inside a composed glyph.

After dependency changes, run `cargo fetch --locked` and
`python3 -B scripts/dependency_notices.py` to refresh the notice bundle.
The generator uses the locked registry source files and preserves their text.
Review new licenses and any package without upstream notice files before release.

Test installation without replacing an active command:

```sh
install_root=$(mktemp -d)
cargo install --path . --locked --root "$install_root"
"$install_root/bin/dirpick" --help
"$install_root/bin/dirpick" --third-party-notices
"$install_root/bin/dirpick" --print-nu-wrapper
python3 -B tests/pty_install.py "$install_root/bin/dirpick"
```

Automated checks prove OSC 52 emission and exact payload bytes. Clipboard
acceptance in the user's terminal or SSH client remains a manual check. Select
a path with Ctrl-Y, then paste into a local scratch buffer and compare the path.
The [release acceptance record](reviews/first-release-acceptance.md) separates
automated evidence, pending independent review, and this manual check.

The accepted visual reference is the native Workbench prototype on local branch
`prototype/search-layouts`, commit `e49d91b`, in `prototypes/terminal`.
Production discovery and previews use the real filesystem, not prototype data.
