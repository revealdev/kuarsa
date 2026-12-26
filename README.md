# Kuarsa

A local Markdown notebook built with [Iced](https://iced.rs) and Rust.
Open a folder, write in plain text and connect notes with `[[wiki links]]`.
Vim mode is optional and starts off.

![Iced editor with a blue file tree and Markdown highlighting](docs/editor.jpg)

## Run on macOS 14 or later

Install Xcode Command Line Tools, a recent stable Rust toolchain and Python 3.
For Vim mode and the integration tests, put terminal Vim 9 with `+timers`
and `+eval` on PATH. Check `vim --version`.
From a checkout, run

```sh
make test
make run
```

For a development window, use `cargo run --locked -p kuarsa`. On Linux this
requires an X11 or Wayland session and a desktop portal for folder selection.
The downloadable bundle targets macOS.

`make app` creates an ad hoc signed `build/Kuarsa.app` for the build machine's
architecture. You can copy it to Applications. This development build is
not notarized.

On first launch Kuarsa creates a small editable **Field Notes** vault in
`~/Library/Application Support/Kuarsa`. Open a different folder with **⌘O**.
Kuarsa remembers the folder, last note and Vim preference
in `settings.json` next to Field Notes. When upgrading from the AppKit
prototype, reopen your own vault once. Existing Markdown stays in place.

## Daily use

Use the **+** in the sidebar to start a note. The **…** menu holds vault
and note actions. Select **Read** for formatted Markdown and clickable links.
On Linux, use Ctrl for ⌘ in the plain editor. In the Vim pane, Ctrl
combinations go to Vim. The toolbar and **…** menu remain available.

| Shortcut | Action |
| --- | --- |
| ⌘N / ⇧⌘N | Create a note or folder. The prompt accepts a path relative to the vault under an existing directory. |
| ⌘P | Fuzzy find by filename or path |
| ⇧⌘F | Search inside every indexed note. Return jumps to the matching line. |
| ↑ / ↓ or Ctrl-K / Ctrl-J | Move through results. Return opens and Esc cancels. |
| ⌘F / ⌘G | Find in this note / repeat |
| ⌘E | Switch between editing and reading |
| ⌘-click / ⇧⌘B | Follow a wiki link / show backlinks |
| ⌘[ / ⌘] | Back / forward |
| ⌘1 / ⌘2 | Focus the file tree / editor |
| ⌘S / ⇧⌘S | Save / save a copy |
| ⌘R | Refresh from disk after changing files in Finder |
| ⌘, / ⌘/ | Toggle Vim mode / show the shortcut guide |

Write `[[Tide pools]]`, `[[Journal/Tide pools]]` or `[[Tide pools|the coast]]`.
Short names prefer a nearby note, then a root note, then the first matching
path. Use the full vault-relative name to disambiguate. Following a missing
link opens a creation prompt. In the plain
editor, Command-click follows a link. In Vim, use `gf` on a wiki
target. Elsewhere `gf` keeps its native behavior.

## Reading Markdown

**Read** uses Comrak for CommonMark and GitHub Flavored Markdown (GFM).
Try nested ordered and unordered lists, blockquotes, reference links,
autolinks, images, fenced and indented code, tables with alignment,
strikethrough and task lists. Extensions include footnotes, alerts and
wiki links. Markdown code spans and fences keep bracketed text literal.

The native reader displays local images inside the vault. Remote images
are links so opening a note does not automatically contact a remote host.
To see the HTML layout, use **Read → … → Open HTML in browser**. The
browser view permits HTTPS images. Both views use sanitized markup.
Scripts, event attributes and unsafe URL schemes are excluded.

![Markdown tables and tasks](docs/markdown.jpg)

## Vim mode

Toggle **Vim mode** below the file tree. Kuarsa runs the system Vim
in a pseudo-terminal inside the Iced window. Use native motions, text
objects, visual blocks, registers, macros, marks, dot repeat, folds, undo
branches, searches, substitutions, quickfix, buffers, splits, tabs and Ex.
The installed Vim build determines optional features such as clipboard
support. `:version` lists them. Vim owns its own undo history.

The session skips vimrc, gvimrc, viminfo, swap files, modelines and plugin
loading. A private startup script connects vault commands, save checks
and events. Kuarsa provides no user scripting interface. Vim is a real
local process, so commands you enter can still execute scripts, access
files outside the vault and run shell commands. Use trusted commands.

### Space keybindings

In Vim Normal mode, press the keys in order. Esc cancels a pending sequence.

| Keys | Action |
| --- | --- |
| `Space f f` | Quick open by filename or path |
| `Space b b` | Quick open by filename or path |
| `Space Space` | Quick open by filename or path |
| `Space /` | Search text across the vault |
| `Space s s` | Search text across the vault |
| `Space s g` | Search text across the vault |
| `Space e` | Show and focus the file tree |
| `Space f t` | Show and focus the file tree |
| `Space f e` | Show and focus the file tree |
| `Space w h` | Move focus left to the file tree |
| `Space w l` | Focus the editor |
| `Space t t` | Toggle the sidebar |
| `Space f n` | Create a note |
| `Space f s` | Save the current note |
| `Space b l` | List backlinks to the current note |
| `Space ?` | Show keyboard shortcuts |

In the tree, **j/k** move down/up. **h** collapses or goes to the parent.
**l** expands, steps into a folder or opens a note. Use **gg/G** for the
first/last row, **a** to create a note and **Esc** to return to the editor.

Kuarsa asks Vim to update the active note after an idle pause and before
switching notes. It checks the original bytes against disk first. Use
**Save a copy** if the original changed. Other modified buffers prevent
closing the session through Kuarsa until you save or discard them in Vim.
Explicit commands such as `:w!` and `:q!` follow Vim's own rules.
Quitting the last Vim window returns to the plain editor.

![Vim running in Kuarsa](docs/vim.jpg)

## Data and limits

- The vault indexes UTF-8 `.md` files, skipping hidden entries and symlinks.
  It holds note bodies and lowercase search text in memory. Results are
  capped at 100 per query. Refresh after external changes.
- Plain editor edits autosave after a short pause. The writer compares the previous
  contents with the file on disk before atomic replacement. If that check
  fails, use **Save a Copy** to keep both versions. Concurrent writers can
  still race the final replacement. Keep backups of important notes.
- Use the **…** menu to rename, move or trash the current note. Wiki links are plain text
  and are not rewritten automatically. Sync is up to your folder provider.

## Development

| Location | Responsibility |
| --- | --- |
| `core/vault` | Filesystem, search index and wiki link resolution |
| `core/modal` | Vim PTY, screen state and vault command bridge |
| `core/markdown` | Comrak parsing, HTML sanitization and local link resolution |
| `app/src/reader.rs`, `terminal.rs` | Iced Markdown and Vim surfaces |
| `app/src/editor.rs` | Iced text editing, cursor conversion, undo and redo |
| `app/src/notebook.rs` | Vault sessions, starter notes, save and recovery |
| `app/src/navigation.rs` | Commands, search, Markdown and keyboard routing |
| `app/src/view.rs`, `appearance.rs` | Iced widgets, colors and syntax highlights |
| `macos`, `scripts/icon.swift` | Bundle metadata and build-time Dock icon generation |

Only the app crate depends on all three feature crates. `make test` verifies
the local Cargo graph, rejects Iced dependencies in the feature crates
and runs the workspace tests.

On a logged-in Mac, `make proof` runs an isolated Iced window with a
temporary vault. It edits and saves a note, verifies a search jump and
captures the editor, search, reading, Markdown and Vim views in `build/`. The macOS CI
job uploads those PNGs and a zipped development build.

Licensed under [GPLv3](LICENSE).
