# Kuarsa

A local Markdown notebook for macOS 14 and later, built with Rust and AppKit.
Open a folder, write in plain text and connect notes with `[[wiki links]]`.
Vim mode is optional and starts off.

![Kuarsa editing a note on macOS](docs/editor.jpg)

## Run on your Mac

Install Xcode Command Line Tools, a recent stable Rust toolchain and Python 3.
From a checkout, run

```sh
make test
make run
```

`make app` creates an ad hoc signed `build/Kuarsa.app` for the build machine's
architecture. You can copy it to Applications. This development build is
not notarized.

On first launch Kuarsa creates a small editable **Field Notes** vault in
`~/Library/Application Support/Kuarsa`. Open a different folder with **⌘O**.
Kuarsa remembers the folder, last note and Vim preference in macOS defaults.

## Daily use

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

![Searching the vault](docs/search.jpg)

## Vim mode

Check **Vim mode** below the file tree. In Normal mode, tap Space and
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
- Use the File menu to rename, move or trash the current note. Wiki links are plain text
  and are not rewritten automatically. Sync is up to your folder provider.

## Development

| Location | Responsibility |
| --- | --- |
| `core/vault` | Filesystem, search index and wiki link resolution |
| `core/modal` | Vim state, grapheme motions and UTF-16 edit effects |
| `core/bridge` | JSON commands and C ABI ownership |
| `macos` | AppKit window, editing, reading, menus and navigation |

The two feature crates are independent. Only the bridge links them.
`scripts/boundaries.py` checks the local Cargo dependency graph and confines
native C calls to `Core.swift`. Run `make test` for those checks and the
portable Rust tests. Run `make proof` on a logged-in Mac to exercise a
disposable vault and capture live views in `build/`. The Native checks
workflow also uploads the screenshots and app bundle as a review artifact.

Licensed under [GPLv3](LICENSE).
