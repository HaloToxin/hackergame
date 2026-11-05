# hackergame

Persistent multiplayer systems-programming & cyber-archaeology sim. You are
an underground systems architect operating out of an air-gapped homelab,
writing deterministic code to automate botnets and crack procedural subnets —
while caging non-deterministic, pre-crash AI shards to brute-force what
conventional code cannot.

This repository is the native terminal client (Rust + ratatui + crossterm).
The game is built slice by slice; see [SLICES.md](SLICES.md) for the plan.

## Status — slice 01.2: enter the subnet

The client boots straight into a tiling terminal. You can split, resize,
close, and refocus panes, choose what each pane shows, and your layout is
saved between sessions. You start at the homelab holding one decrypted
low-tier routing key (`DF-LOW-7F3A`); `dive` opens a hand-built 12-server
subnet, `scan` discovers adjacent servers, `cd` moves between them, and the
map pane shows what you've found. Local-only: no server, no networking yet.

- **Working:** shell pane (local prompt plus dive commands), log pane
  (scrolling boot log, now recording dive/scan/move events), and map pane
  (tree of discovered servers; undiscovered servers stay hidden).
- **Stubs (selectable, visibly marked):** sandbox pane (Faraday cage —
  arrives with the shard engine, milestone 02) and editor pane (in-game code
  editor — arrives with slice 01.6). They show a "not yet built" placeholder
  and do nothing else.

Dive state is per-session: quitting returns you to the homelab with the
starter key. The subnet itself is hand-built for this slice; procedural
generation arrives with slice 01.4, and encrypted keys/decryption with
milestone 30.

## Build and run

```sh
cargo run
```

Run the tests:

```sh
cargo test
```

Requires a Rust toolchain (stable). The layout is saved on exit and
restored on launch.

## Keybindings

`Ctrl-Q` (or `Ctrl-C`) quits and saves the layout. `Ctrl-W` is a prefix key:
press it, then one command key.

| Keys | Action |
| ---- | ------ |
| `Ctrl-W v` | Split the focused pane side-by-side (new pane on the right) |
| `Ctrl-W s` | Split the focused pane stacked (new pane below) |
| `Ctrl-W x` | Close the focused pane (the last pane can't be closed) |
| `Ctrl-W t` | Cycle the focused pane's content: shell → log → map → sandbox → editor |
| `Ctrl-W h/j/k/l` or arrow keys | Move focus between panes |
| `Ctrl-W >` / `<` | Grow / shrink the focused pane horizontally |
| `Ctrl-W +` / `-` | Grow / shrink the focused pane vertically |
| `Ctrl-W q` | Quit |
| `Esc` | Cancel a pending `Ctrl-W` |

Inside a focused **shell** pane, type to enter commands; `Enter` runs them,
`Backspace` deletes. Built-ins:

| Command | Action |
| ------- | ------ |
| `help` | Show the command list |
| `echo <text>` | Print text back |
| `clear` | Clear the screen |
| `dive [key]` | Open a subnet with a routing key (the starter key if omitted) |
| `scan` | Discover servers adjacent to the one you're on |
| `cd <server>` | Move to a discovered adjacent server |
| `home` | Jack out to the homelab (the subnet stays open; `dive` returns to it) |
| `keys` | List routing keys held |
| `where` | Show where you are and how much of the subnet you've found |

The shell prompt follows your location: `hacker@homelab:~$` at home,
`hacker@<server>:~$` inside a subnet.

Inside a focused **log** pane, `Up`/`Down` (or `j`/`k`) scroll.

The **map** pane shows the open subnet as a tree of discovered servers —
`●` marks where you are, `○` marks other discovered servers. Undiscovered
servers are hidden. With no subnet open it tells you to `dive` first.

## Layout file

The pane tree (structure, sizes, content types, focus) is saved as JSON to:

- `$HACKERGAME_LAYOUT_FILE` if set, otherwise
- `$XDG_CONFIG_HOME/hackergame/layout.json`, or
- `$HOME/.config/hackergame/layout.json`

Delete the file to start from the default layout (shell left, log right).
A corrupt layout file is ignored with a warning and the default layout is
used instead.
