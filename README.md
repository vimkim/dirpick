<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./assets/readme/hero-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="./assets/readme/hero-light.svg">
    <img src="./assets/readme/hero-light.svg" width="100%" alt="dirpick, a Rust terminal workbench that finds files and text, previews source, and opens matches in your editor">
  </picture>
</p>

<p align="center"><strong>English</strong> · <a href="./README.ko.md">한국어</a></p>

Dirpick is a keyboard-driven terminal workbench for your filesystem, written in
Rust. It finds files, directories, and text, previews source with syntax colors,
and opens the selected match in your editor. It runs on Linux and over SSH, and
needs no external `rg` command or service.

## How it works

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./assets/readme/how-it-works-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="./assets/readme/how-it-works-light.svg">
    <img src="./assets/readme/how-it-works-light.svg" width="100%" alt="Dirpick architecture: Terminal key events go to Workbench, which sends Commands to SearchSession. SearchSession sends requests to the search and preview workers, which read the filesystem and return results. SearchSession also opens the editor, writes OSC 52 copies to the terminal, and prints cd JSON for the Nushell dp wrapper.">
  </picture>
</p>

The main loop reads keys from the terminal, and the Workbench turns each key into
a command for `SearchSession`. The session sends a request to the search worker
and the preview worker. Each worker runs on its own thread, keeps only the newest
request, and the session drops events from an older search generation.

`Enter` hands the terminal to your editor, and `Ctrl-Y` writes an OSC 52 copy to
the terminal. Under the Nushell `dp` wrapper, `Ctrl-G` prints a `cd` record on
stdout and exits, and the wrapper changes the shell's directory.

## Quickstart

```sh
git clone https://github.com/vimkim/dirpick.git && cd dirpick
cargo install --locked --path .
dirpick
```

Cargo installs into `~/.cargo/bin`. Make sure that directory is on your `PATH`.
To try the checkout without installing, run `cargo run --locked`. With
[Just](https://github.com/casey/just), `just sync` installs into `~/.local/bin`
instead, and `just --choose` lists every project task.

Launch Dirpick inside a Git working tree to search its Project root. Outside Git,
it starts at your launch directory. Git is optional and finds only the Project root.

## Screenshots

![Dirpick in Files mode: a fuzzy query for src, a path filter, matching Rust files, and a syntax-highlighted preview of src/main.rs.](assets/readme/files.png)

Type to search, move through results, and read the source beside them. The query,
path filters, and search scope stay visible while you work. All screenshots come
from the real application in a PTY. See [Development and license](#development-and-license)
to recapture them.

## Search files, directories, and contents

Dirpick opens in **Navigate (`NAV`)** mode, so you can browse results right away
with arrow keys or `hjkl`. Press `f` (Files) or `c` (Contents) to switch modes and
start typing, `d` for yazi-style Directories navigation, or `/` to edit the active
query. `Esc` returns to `NAV`. `↓` and `↑` step across fields and into results.
`Tab` or `F1`–`F3` switch search modes anywhere and keep your query, filters,
and focus.

| Mode | Find | Act on a result |
| --- | --- | --- |
| Files | Fuzzy path fragments, such as `src main` | `Enter` opens the file in your editor |
| Directories | Immediate children when empty; fuzzy paths when typing | `→`/`l` or `Enter` browses in; `←`/`h` goes up and re-selects |
| Contents | Literal text, or regex with `Ctrl-R` (`Space r`) | `Enter` opens the matching line in Vim or Neovim |

`Path +` (Include) and `Path -` (Exclude) filter relative paths with regex in all
modes. Empty fields show an example hint. The query label changes by mode
(`File`, `Dir`, or `Text`). Uppercase characters make a query or filter
case-sensitive. `Space h` reveals hidden entries and `Space i` includes ignored
paths. Both shortcuts work in `NAV` mode.

### Read matches in context

Contents mode groups matching lines by file. Select a match to see the
surrounding source, with syntax colors and the matching spans highlighted.

![Contents mode searching for cancelled in src: matching lines grouped by file on the left, with the selected line highlighted in a Rust source preview on the right.](assets/readme/contents.png)

`PageUp` and `PageDown` scroll the preview without moving the result list.
Dirpick uses `VISUAL`, then `EDITOR`, then `nvim`. Opening a content match at
its exact line requires Vim or Neovim.

### Browse without leaving the search

Directories mode lists immediate subdirectories when the query is empty. It
searches recursively once you type a query or a `Path +` filter, and previews
the immediate children of the selected directory. Press `→`, `l`, or `Enter` to
browse inside. In `NAV`, `←` or `h` moves to the parent and re-selects the
directory you just left. `Backspace`, `u`, or `[` steps Back in scope history,
and `]` steps Forward again.

![Directories mode with src selected: directory results on the left and the Rust files and terminal subdirectory inside src on the right.](assets/readme/directories.png)

`Ctrl-Y` (or `Space y` in `NAV`) opens the Copy menu. It sends the selected
absolute path (`p`, `Enter`, or `Ctrl-Y`), `path:line` in Contents mode (`l`), or
the directory path (`d`) through OSC 52, and keeps the search open. Clipboard
support depends on your terminal and SSH client.

## Keep your hands on the keyboard

Dirpick starts in **Navigate (`NAV`)** mode with Results focused. `Space` in
`NAV` lists every shortcut.

| Key | Action |
| --- | --- |
| `f` / `c` in `NAV` | Switch to Files / Contents and start editing Query |
| `d` in `NAV` | Switch to yazi-style Directories navigation |
| `Tab` / `Shift-Tab` or `F1`–`F3` | Switch Files / Directories / Contents from anywhere |
| `↓` / `↑` in `EDIT` | Move across Query, `Path +`, `Path -`, and Results |
| `Esc` | Return to `NAV` or close help / popup |
| `←` / `→` or `h` / `l` in `NAV` | Parent directory (re-selects the exited one) / browse into directory |
| `Backspace` / `u` / `[` and `]` in `NAV` | Go Back / Forward in scope history |
| `Ctrl-P` / `Ctrl-N` | Select a result from anywhere without leaving `EDIT` |
| `Enter` | Open a file, browse a directory, or apply `Scope` |
| `Space s` in `NAV` | Switch between Project root and launch CWD |
| `Space ?` or `?` in `NAV` | Show keyboard help and full status details |
| `Ctrl-C` anywhere, or `q` in `NAV` | Quit |

The interface needs a terminal of at least **70 columns × 18 rows**. At 100
columns or more, Results and Preview sit side by side. In narrower terminals,
`Space p` in `NAV` switches panes. Set `NO_COLOR` to use the terminal's default
colors.

The [key and search reference](docs/usage.md) covers field editing, scope
history, filters, and terminal behavior.

## Change directory in Nushell

Generate the bundled wrapper and load its `dp` command:

```nu
dirpick --print-nu-wrapper | save -f ~/.config/nushell/dirpick.nu
use ~/.config/nushell/dirpick.nu dp
dp
```

Select a directory and press `Ctrl-G` to change your shell's directory and exit.
`Enter` keeps browsing inside Dirpick. Add the `use` line to your Nu config to
keep `dp` in future shells.

Dirpick does not edit shell configuration. The
[Nushell reference](docs/usage.md#nushell-setup) describes the JSON contract.

## Development and license

Search follows symlinked files and directories, skips loops and dangling links,
respects ignore files by default, and reports partial results when it reaches a
limit. Content search and previews read UTF-8 text files up to 2 MiB.

Every task runs through `just`. Run `just --choose` to pick one interactively.

```sh
just check               # cargo fmt --check, clippy -D warnings, tests, notice check
just install-check       # install into a temporary root and test that binary
just readme-screenshots  # recapture assets/readme/*.png from the real app in a PTY
just readme-diagrams     # rebuild the How it works SVGs (needs the archify skill)
```

The PTY tests need Python 3, and the Nu integration tests need Nushell.

- [Build, tests, and installation checks](docs/development.md)
- [Search behavior, limits, and terminal details](docs/usage.md)
- [Release acceptance record](docs/reviews/first-release-acceptance.md)
- [Third-party notices](THIRD_PARTY_NOTICES.txt) and [dependency inventory](docs/dependency-notices.json)

Dirpick does not declare a license for its own code yet. The dependency notices
describe third-party licenses only.
