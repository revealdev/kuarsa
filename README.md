# Kuarsa

A local Markdown notebook built with [Iced](https://iced.rs) and Rust.
Open a folder, write in plain text and connect notes with `[[wiki links]]`.
Vim mode is optional and starts off.

![Iced editor with a blue file tree and Markdown highlighting](docs/editor.jpg)

## Run on macOS 14 or later

Install Xcode Command Line Tools, a recent stable Rust toolchain and Python 3.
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
On Linux, use Ctrl for ⌘. In Vim Normal mode, Ctrl-O and Ctrl-R are Vim
commands, so use the toolbar to open or refresh a vault.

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
link opens a creation prompt. The reading view handles headings, emphasis,
lists, tasks, quotes, code and wiki links. It implements a Markdown subset.

![Reading Field Notes in Kuarsa](docs/reading.jpg)

## Vim mode

Switch on **Vim mode** below the file tree. In Normal mode, tap Space and
then the following keys in order. Escape cancels a pending sequence.

| Keys | Action |
| --- | --- |
| Space f f / Space Space | Quick open |
| Space / or Space s s | Search the vault |
| Space e / Space f t / Ctrl-H | Focus the tree |
| Space w h / Space w l | Move left to tree / right to editor |
| Space t t | Toggle sidebar |
| Space f n / Space f s | New note / save |
| Space b l | Backlinks |
| Space ? | Help |

In the tree, **j/k** move down/up. **h** collapses or goes to the parent.
**l** expands, steps into a folder or opens a note. Use **gg/G** for the
first/last row, **a** to create a note and **Esc** to return to the editor.

The editor supports counts, `hjkl`, `w b e`, `0 ^ $`, `gg G`, Ctrl-D/U,
`i a I A o O`, `v V`, `d c y` with motions, doubled operators and `iw/aw`,
`D C x p P`, `u` and Ctrl-R. Use `/` and `n N` for in-note search, `gf`
to follow a link and Ctrl-O/I for history. Type `:` for `w`, `q`, `wq`,
`e`, `Ex`, `files` or `set novim`. Closing always attempts to save.
This is a built-in subset of Vim. It does not load a vimrc or plugins.

## Data and limits

- The vault indexes UTF-8 `.md` files, skipping hidden entries and symlinks.
  It holds note bodies and lowercase search text in memory. Results are
  capped at 100 per query. Refresh after external changes.
- Edits autosave after a short pause. The writer compares the previous
  contents with the file on disk before atomic replacement. If that check
  fails, use **Save a Copy** to keep both versions. Concurrent writers can
  still race the final replacement. Keep backups of important notes.
- Use the **…** menu to rename, move or trash the current note. Wiki links are plain text
  and are not rewritten automatically. Sync is up to your folder provider.

## Development

| Location | Responsibility |
| --- | --- |
| `core/vault` | Filesystem, search index and wiki link resolution |
| `core/modal` | Vim state, grapheme motions and UTF-16 edit effects |
| `app/src/editor.rs` | Iced text editing, cursor conversion, undo and redo |
| `app/src/notebook.rs` | Vault sessions, starter notes, save and recovery |
| `app/src/navigation.rs` | Commands, search, Markdown and keyboard routing |
| `app/src/view.rs`, `appearance.rs` | Iced widgets, colors and syntax highlights |
| `macos`, `scripts/icon.swift` | Bundle metadata and build-time Dock icon generation |

Only the app crate depends on both feature crates. `make test` verifies
the local Cargo graph, rejects Iced dependencies in the feature crates
and runs the workspace tests.

On a logged-in Mac, `make proof` runs an isolated Iced window with a
temporary vault. It edits and saves a note, verifies a search jump and
captures the editor, search and reading views in `build/`. The macOS CI
job uploads those PNGs and a zipped development build.

Licensed under [GPLv3](LICENSE).
