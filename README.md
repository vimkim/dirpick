# Dirpick

**Find files and text. Preview source. Open your editor.**

A keyboard-driven terminal workbench for your filesystem, built in Rust.
Runs on Linux and over SSH, with search and syntax highlighting built in.

[Get started](#get-started) · [Search](#search-files-directories-and-contents) · [Keys](#keep-your-hands-on-the-keyboard) · [Nushell](#change-directory-in-nushell)

![Dirpick in Files mode: a fuzzy query for src, a path filter, matching Rust files, and a syntax-highlighted preview of src/main.rs.](assets/readme/files.png)

Type to search, move through results, and read the source beside them.
Query, path filters, and search scope stay visible while you work.

## Get started

Build and install from source with Rust and Cargo:

```sh
git clone https://github.com/vimkim/dirpick.git
cd dirpick
cargo install --locked --path .
dirpick
```

Cargo installs into `~/.cargo/bin` by default. Make sure that directory is on
your `PATH`. To try the checkout without installing, run `cargo run --locked`.
If you use Just, `just sync` installs into `~/.local/bin` instead.

Launch inside a Git working tree to search its Project root. Outside Git,
Dirpick starts at your launch directory. No external `rg` command or service is
needed. Git is optional and used only to find the Project root.

## Search files, directories, and contents

Dirpick opens in **Navigate (`NAV`)** mode so you can browse results immediately
with arrow keys or `hjkl`. Press `f` (Files) or `c` (Contents) to switch modes and
start typing right away, `d` for yazi-style Directories navigation, or `/` to edit
the active query. Press `Esc` to return to `NAV`, `↓`/`↑` to step vertically across
fields and into results, and `Tab` or `F1`–`F3` to switch search modes anywhere
without losing your query, filters, or focus.

| Mode | Find | Act on a result |
| --- | --- | --- |
| Files | Fuzzy path fragments, such as `src main` | `Enter` opens the file in your editor |
| Directories | Immediate children when empty; fuzzy paths when typing | `→`/`l` or `Enter` browses in; `←`/`h` goes up and re-selects |
| Contents | Literal text, or regex with `Ctrl-R` (`Space r`) | `Enter` opens the matching line in Vim or Neovim |

`Path +` (Include) and `Path -` (Exclude) filter relative paths with regex across all
modes (empty fields show an example hint). Query labels change by mode (`File`, `Dir`,
or `Text`), and uppercase characters make a query or filter case-sensitive. Use
`Space h` to reveal hidden entries and `Space i` to include ignored paths. Both
shortcuts work in `NAV` mode.

### Read matches in context

Contents mode groups matching lines by file. Select a match to see the
surrounding source, with syntax colors and matching spans highlighted.

![Contents mode searching for cancelled in src: matching lines grouped by file on the left, with the selected line highlighted in a Rust source preview on the right.](assets/readme/contents.png)

`PageUp` and `PageDown` scroll the preview independently of the result list.
Dirpick uses `VISUAL`, then `EDITOR`, then `nvim`. Opening a content match at
its exact line requires Vim or Neovim.

### Browse without leaving the search

Directories mode opens immediate subdirectories when empty (and searches recursively
once you type a query or `Path +` filter), previewing immediate children on the right.
Press `→`, `l`, or `Enter` to browse inside, and `←` or `h` in `NAV` to move to the
parent while automatically re-selecting the directory you just left. `Backspace`, `u`,
or `[` steps Back in scope history, and `]` steps Forward again.

![Directories mode with src selected: directory results on the left and the Rust files and terminal subdirectory inside src on the right.](assets/readme/directories.png)

`Ctrl-Y` (or `Space y` in Normal) opens the Copy menu to send the selected absolute
path (`p` / `Enter` / `Ctrl-Y`), `path:line` in Contents mode (`l`), or directory
path (`d`) through OSC 52 and keeps the search open. Clipboard support depends on
your terminal and SSH client.

## Keep your hands on the keyboard

Dirpick starts in **Navigate (`NAV`)** mode with Results focused. Press `f` or `c`
to jump straight into editing Files or Contents, `d` to browse Directories, or `/`
to edit the current Query. Press `Esc` from any field to return to `NAV`, and `Space`
in `NAV` to discover all shortcuts.

| Key | Action |
| --- | --- |
| `f` / `c` in `NAV` | Switch to Files / Contents and start editing Query |
| `d` in `NAV` | Switch to yazi-style Directories navigation |
| `Tab` / `Shift-Tab` or `F1`–`F3` | Switch Files / Directories / Contents from anywhere |
| `↓` / `↑` in `EDIT` | Move vertically across Query, `Path +`, `Path -`, and Results |
| `Esc` | Return to `NAV` or close help / popup |
| `←` / `→` or `h` / `l` in `NAV` | Parent directory (auto-selects exited dir) / browse into directory |
| `Backspace` / `u` / `[` and `]` in `NAV` | Go Back / Forward in scope history |
| `Ctrl-P` / `Ctrl-N` | Select a result from anywhere without leaving `EDIT` |
| `Enter` | Open a file, browse a directory, or apply `Scope` |
| `Space s` in `NAV` | Switch between Project root and launch CWD |
| `Space ?` or `?` in `NAV` | Show keyboard help and full status details |
| `Ctrl-C` anywhere, or `q` in `NAV` | Quit |

The interface supports terminals of at least **70 columns × 18 rows**.
At 100 columns or more, Results and Preview sit side by side. In narrower terminals,
`Space p` in Normal mode switches panes. Set `NO_COLOR` for terminal default
colors.

See the [complete key and search reference](docs/usage.md) for field editing,
scope history, filters, and terminal behavior.

## Change directory in Nushell

Generate the bundled wrapper and load its `dp` command:

```nu
dirpick --print-nu-wrapper | save -f ~/.config/nushell/dirpick.nu
use ~/.config/nushell/dirpick.nu dp
dp
```

Select a directory and press `Ctrl-G` to change your invoking shell's directory
and exit. `Enter` continues browsing inside Dirpick. Add the `use` line to your
Nu config to keep `dp` available in future shells.

Dirpick does not edit shell configuration. See the
[Nushell reference](docs/usage.md#nushell-setup) for the JSON integration contract.

## Reference and development

Search follows symlinked files and directories (safely skipping loops and dangling
links), respects ignore files by default, and reports partial results when it reaches
a limit. Content search and previews support UTF-8 text files up to 2 MiB.

- [Search behavior, limits, and terminal details](docs/usage.md)
- [Build, tests, and installation checks](docs/development.md)
- [Release acceptance record](docs/reviews/first-release-acceptance.md)
- [Third-party notices](THIRD_PARTY_NOTICES.txt) and [dependency inventory](docs/dependency-notices.json)

Dependency notices describe third-party licenses. They do not select a license
for Dirpick itself.
