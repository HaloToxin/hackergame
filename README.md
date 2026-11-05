# hackergame

Persistent multiplayer systems-programming & cyber-archaeology sim. You are
an underground systems architect operating out of an air-gapped homelab,
writing deterministic code to automate botnets and crack procedural subnets —
while caging non-deterministic, pre-crash AI shards to brute-force what
conventional code cannot.

This repository is the native terminal client (Rust + ratatui + crossterm).
The game is built slice by slice; see [SLICES.md](SLICES.md) for the plan.

## Status — slice 01.5: language stack

The client boots straight into a tiling terminal. You can split, resize,
close, and refocus panes, choose what each pane shows, and your layout is
saved between sessions. You start at the homelab holding one decrypted
low-tier routing key (`DF-LOW-7F3A`); `dive` opens a procedurally generated
subnet of 15 to 100 servers, `scan` discovers adjacent servers, `cd` moves
between them, and the map pane shows what you've found. Local-only: no
server, no networking yet.

Pipe is available from the start. It is a one-line pipeline language run
from the shell — `pipe servers | grep db | count` — over the game world:
sources (`servers`, `vaults`, `wallet`, `trace`) feed transforms (`grep`,
`where`, `count`, `take`, `sort`). Every program compiles to bytecode
for a single deterministic register-based VM (16 registers, fixed fuel
cost and noise weight per instruction, a fuel cap instead of a hang), and
the same program always returns the same result, fuel, and noise. The
compiler is deliberately naive — no constant pooling, a stack round-trip
at every stage boundary, a type check before every call — so Pipe
programs are easy to write and expensive to run; that is the tradeoff
Hex will undercut in a later slice. Errors are readable and forgiving:
unknown commands get a "did you mean …?" suggestion, and every failure
names the problem and shows how to fix it. Running code is read-only in
this slice — it looks at the dive, never changes it — and no Trace is
charged for it; acting on the world by script (breach scripts, saving
scripts, the editor) arrives with slice 01.6.

The dive now has stakes. Four servers hold vaults behind multi-stage locks
(`breach` cracks one stage, `drain` empties an open vault into your wallet).
Every noisy action raises the subnet's global Trace Threshold — `scan` +4,
moving +1, each `breach` stage +3, `drain` +6 — and the subnet collapses at
100% Trace or when its real-time window runs out (1 hour on the low-tier
starter key; 2–3 hours on mid/high-tier keys, which don't exist yet). A
collapse keeps your wallet credits and your routing key, and loses the
subnet — discovery, lock progress, undrained vaults. A careful full clear
of all four vaults (1,200 credits) stays under 100% Trace by construction:
the generator places the vaults so the cheapest possible clear route
always costs less than 100 (the default dive clears at 84%), so sloppy
play collapses the dive instead of careful play.

There is no plain countdown anywhere on screen. The time left is read from
`uptime`, which estimates it (rounded to 5 minutes) the way `uptime` shows
load — an estimate, not a countdown. `trace` shows the Threshold with a
plain-language band (quiet / warm / hot / critical). The map pane header
carries the current Trace level, and discovered vaults are marked `◆`.

- **Working:** shell pane (local prompt plus dive commands), log pane
  (scrolling boot log, now recording dive/scan/move/breach/drain/collapse
  events), and map pane (tree of discovered servers; undiscovered servers
  stay hidden; vaults marked `◆`; Trace in the header).
- **Stubs (selectable, visibly marked):** sandbox pane (Faraday cage —
  arrives with the shard engine, milestone 02) and editor pane (in-game code
  editor — arrives with slice 01.6). They show a "not yet built" placeholder
  and do nothing else.

Every dive is a different subnet: `dive` draws a fresh seed from the
clock, so no two dives share a map. The seed is shown by `where`, in the
map pane header, and by the `seed` command — `dive [key] [seed]` replays
that seed's subnet exactly, and an explicit seed opens its subnet even
when another is parked at the homelab (the parked one is abandoned).
Generation is deterministic: the same seed always builds the same tree,
with the same server names, addresses, and vaults.

Dive and wallet state are per-session: quitting returns you to the homelab
with the starter key and an empty wallet. Encrypted keys/decryption arrive
with milestone 30. Trace never decays within a dive, and the dive clock
keeps running while a subnet is parked at the homelab — jack back in after
the window and the collapse is waiting for you.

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
| `dive [key] [seed]` | Open a subnet with a routing key (the starter key if omitted); a seed replays that subnet |
| `seed` | Show the current dive's seed |
| `scan` | Discover servers adjacent to the one you're on |
| `cd <server>` | Move to a discovered adjacent server |
| `home` | Jack out to the homelab (the subnet stays open; `dive` returns to it) |
| `keys` | List routing keys held |
| `where` | Show where you are and how much of the subnet you've found |
| `breach` | Crack one stage of the lock on this server's vault |
| `drain` | Drain this server's open vault into your wallet |
| `vault` | Show this server's vault and lock state |
| `trace` | Show the subnet's global Trace Threshold |
| `balance` | Show your wallet balance |
| `uptime` | Estimate the time left in the dive (an estimate, not a countdown) |
| `pipe <program>` | Run a Pipe program — e.g. `pipe servers \| grep db \| count` |

Pipe programs are pipelines of stages joined by `|`. Sources come first
— `servers` (discovered servers, with name/address/neighbours/vault/depth),
`vaults` (discovered vaults, with lock state and credits), `wallet`
(credits), `trace` (Threshold percent and band) — then transforms:
`grep <pattern>`, `where <field> <op> <value>`, `count`, `take <n>`,
`sort <field> [asc|desc]`. Pipe is read-only: it looks at the dive,
never changes it. Every run reports its fuel and noise at the end; the
VM's fuel cap stops a program that never finishes.

The shell prompt follows your location: `hacker@homelab:~$` at home,
`hacker@<server>:~$` inside a subnet.

Inside a focused **log** pane, `Up`/`Down` (or `j`/`k`) scroll.

The **map** pane shows the open subnet as a tree of discovered servers —
`●` marks where you are, `○` marks other discovered servers, `◆` marks a
discovered vault (with its lock state, or `drained` once emptied).
Undiscovered servers are hidden. The header line carries the subnet's
seed and the current Trace level. With no subnet open it tells you to
`dive` first.

## Layout file

The pane tree (structure, sizes, content types, focus) is saved as JSON to:

- `$HACKERGAME_LAYOUT_FILE` if set, otherwise
- `$XDG_CONFIG_HOME/hackergame/layout.json`, or
- `$HOME/.config/hackergame/layout.json`

Delete the file to start from the default layout (shell left, log right).
A corrupt layout file is ignored with a warning and the default layout is
used instead.
