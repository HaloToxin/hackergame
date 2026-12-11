# hackergame

Persistent multiplayer systems-programming & cyber-archaeology sim. You are
an underground systems architect operating out of an air-gapped homelab,
writing deterministic code to automate botnets and crack procedural subnets —
while caging non-deterministic, pre-crash AI shards to brute-force what
conventional code cannot.

This repository is the native terminal client (Rust + ratatui + crossterm).
The game is built slice by slice; see [SLICES.md](SLICES.md) for the plan.

## Status — slice 02.1: rack hardware

The homelab has a hardware rack. `rack` shows its six slots, what's
installed, and the totals: power drawn against power supplied, Compute,
Sandbox speed, heat, and cooling. Every homelab starts with a scrap PSU
(300 W) and a junk blade (1 Compute, 80 W). `shop` lists hardware for
sale and `buy <id>` spends wallet credits on it — the shop is in the
terminal, so buying works from anywhere, mid-dive included. Bought
hardware goes to storage; `install <id> [slot]` puts it in the rack and
`uninstall <slot>` pulls it back into storage, both at the homelab only.

| id | Item | Stats | Price |
| -- | ---- | ----- | ----- |
| `blade-r2` | Refurb blade | 2 Compute, 120 W | 400 |
| `blade-d4` | Dense blade | 4 Compute, 200 W | 1,100 |
| `tensor-s1` | Salvage tensor card | 1 Sandbox, 150 W | 700 |
| `tensor-l3` | Lab tensor card | 3 Sandbox, 300 W | 2,000 |
| `psu-500` | 500 W PSU | +500 W supply | 250 |
| `psu-1k` | 1 kW PSU | +1,000 W supply | 900 |
| `fan-wall` | Fan wall | 2 Cooling, 20 W | 150 |

Power is enforced now: an install that would draw more than the PSUs
supply is refused, and so is pulling a PSU the rest of the rack needs.
The other stats are shown now and used later — Sandbox speed sets shard
task duration (slice 02.4), Compute feeds daemons and scripts and heat
and cooling matter once power and cooling arrive (milestone 03). The
rack and storage are part of the save; an older save loads with the
starter rack. There is no selling hardware back yet.

Prices are set against vault payouts (150 to 500 credits; 1,200 for a
full clear): any single vault buys something, one more vault buys the
bigger PSU, and the top gear takes several dives.

### Slice 01.7: tutorial and persistence

The client boots straight into a tiling terminal. You can split, resize,
close, and refocus panes, choose what each pane shows, and your layout is
saved between sessions. On a first boot the terminal itself teaches the
core loop in six steps — dive, scan, move, breach, drain, home — each
step naming one action, and your own command output advancing to the
next. You start at the homelab holding one decrypted low-tier routing
key (`DF-LOW-7F3A`); the tutorial hands it to you in step one — already
decrypted, no shards needed — and `dive` opens a procedurally generated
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
names the problem and shows how to fix it. A program may wrap across
lines in a script file; newlines are whitespace to the lexer.

Scripts are files you write in the homelab and run inside a dive.
`edit <name>` opens a script in the editor pane (type to write, `Ctrl-S`
saves, `Ctrl-E` compile-checks without running). `scripts` lists what
you've saved, `run <name>` compiles and runs one, `compile <name>`
compiles one without running anything — compiling is safe anywhere, it
never touches the dive or the network, so the homelab is the right place
to build tools. Scripts live in `$HACKERGAME_SCRIPTS_DIR` if set,
otherwise `scripts` in the config folder (see [Where files
live](#where-files-live)). `manual` prints the starter manual:
sources, transforms, actions, and examples.

Acting on the world by script arrives in this slice: `breach` and `drain`
are Pipe actions. An action must be the whole program — `pipe breach`,
or a one-line script containing just `breach` — never a stage in a
pipeline. An action script does exactly what typing the command does:
it calls the same code, charges the same Trace (`breach` +3, `drain` +6),
and gives the same answer when there is no lock, no vault, or no dive.
Running code itself is never charged Trace — only the noisy thing it
does. A script only ever sees discovered servers, the same rule the map
follows.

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
  events, and script runs), map pane (tree of discovered servers;
  undiscovered servers stay hidden; vaults marked `◆`; Trace in the
  header), and editor pane (in-game code editor with line numbers,
  cursor, `Ctrl-S` save, `Ctrl-E` compile check).
- **Stubs (selectable, visibly marked):** sandbox pane (Faraday cage —
  arrives with the shard engine, milestone 02). It shows a "not yet
  built" placeholder and does nothing else.

Every dive is a different subnet: `dive` draws a fresh seed from the
clock, so no two dives share a map. The seed is shown by `where`, in the
map pane header, and by the `seed` command — `dive [key] [seed]` replays
that seed's subnet exactly, and an explicit seed opens its subnet even
when another is parked at the homelab (the parked one is abandoned).
Generation is deterministic: the same seed always builds the same tree,
with the same server names, addresses, and vaults.

Dive and wallet state now persist between sessions. Quitting saves
your routing keys, wallet credits, the open subnet (or the parked one),
and tutorial progress to a local save file; launching again restores
them, and the dive behaves like the one you left — same servers,
same discovery, same lock progress, same Trace. A subnet is fully
determined by its seed, so the save stores the seed plus what changed;
loading regenerates the subnet and re-applies the deltas. The dive
window keeps running while you're away: quit with an hour left and
come back two hours later, and the collapse is waiting for you when
you launch, exactly as a parked subnet collapses when its window runs
out. `save` writes the save now; the client also saves on exit.
A corrupt save, an unknown save version, or a save whose contents
don't match what its seed regenerates is rejected with a warning and
a fresh start — never a crash, never a half-loaded game. Scripts are
still plain files in the scripts directory. Server-side persistence
is a later milestone, once the server exists. Encrypted keys and
decryption arrive with milestone 30. Trace never decays within a
dive, and the dive clock keeps running while a subnet is parked at
the homelab — jack back in after the window and the collapse is
waiting for you.

The tutorial is the in-terminal half only: the 3D presentation half
lives in milestone 02. `tutorial` shows the current step, `tutorial
skip` dismisses it, `tutorial restart` runs it again from the top.
Tutorial progress is part of the save, so quitting mid-tutorial
resumes where you left off.

## Shard engine — slice 02.2

The engine behind captured AI shards exists, ahead of the sandbox that
will run them (slice 02.4). A shard is a weighted directed graph of 64 to
512 latent features (`src/shard.rs`). About a quarter of its nodes carry
named features drawn from a pool of 40 (`src/features.rs`: task skills
like `cipher_algebra`, corporate residue like `slogan_loop`, harmless
quirks like `tide_obsession`, crash damage like `shutdown_fear`, and
dangerous ones like `hypervisor_escape`, flagged for the probe in
milestone 05). The rest are dark: the probe can't name them.

- **Generation** (`src/shardgen.rs`): the same seed always builds the
  same shard. Every node has 14 weighted out-edges, about 60% excitatory
  and 40% inhibitory, so activation both spreads and gets crowded out.
- **Ticking:** each tick, activation flows along the edges, task input
  feeds the entry nodes, seeded noise is added, and each node passes the
  result through a threshold and a soft squash (`x / (1 + x)`). The noise
  is a hash of seed, tick and node, and the math uses no `exp` or `tanh`,
  so a run is reproducible bit for bit.
- **Storage:** a compact binary form, 62 bytes per node: about 4 KB for 64
  nodes and 32 KB for 512. Malformed data is rejected, never half-loaded.
- **Text:** the shard speaks in phrases from its most active named
  features. A feature near full activation repeats itself obsessively,
  and when dark features drown out the named ones the text comes through
  as static.
- **Tick rate:** the client now runs a 10 Hz simulation clock between
  key presses (`src/ticker.rs`); a slow frame catches up, a long stall
  skips ahead.

`shard-lab [seed]` is a developer preview: it runs a generated shard live
in the sandbox pane, showing the six loudest named features as bars
(dangerous ones marked `!!`), one blind-spot line for the dark ones, and
the text stream. `shard-lab stop` ends it. It doesn't touch the game or
the save.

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
| `rack` | Show the hardware rack, its totals, and storage |
| `shop` | List hardware for sale |
| `buy <id>` | Buy hardware into storage (works anywhere) |
| `install <id> [slot]` | Install hardware from storage into a rack slot (homelab only) |
| `uninstall <slot>` | Pull hardware from a slot back into storage (homelab only) |
| `pipe <program>` | Run a Pipe program — e.g. `pipe servers \| grep db \| count` |
| `edit <name>` | Open a script in the editor pane (creates it if new) |
| `scripts` | List saved scripts |
| `run <name>` | Compile and run a saved script |
| `compile <name>` | Compile a script without running it |
| `manual` | Print the starter manual for Pipe |
| `shard-lab [seed\|stop]` | (dev) Run a generated shard live in the sandbox pane |
| `save` | Save wallet, keys, dive, and tutorial progress now |
| `tutorial [skip\|restart]` | Show the current tutorial step |

Pipe programs are pipelines of stages joined by `|`. Sources come first
— `servers` (discovered servers, with name/address/neighbours/vault/depth),
`vaults` (discovered vaults, with lock state and credits), `wallet`
(credits), `trace` (Threshold percent and band) — then transforms:
`grep <pattern>`, `where <field> <op> <value>`, `count`, `take <n>`,
`sort <field> [asc|desc]`. Two actions change the world and must stand
alone as the whole program: `breach` (crack one lock stage, +3 Trace)
and `drain` (empty an open vault, +6 Trace). Every run reports its fuel
and noise at the end; the VM's fuel cap stops a program that never
finishes.

The shell prompt follows your location: `hacker@homelab:~$` at home,
`hacker@<server>:~$` inside a subnet.

Inside a focused **log** pane, `Up`/`Down` (or `j`/`k`) scroll.

Inside a focused **editor** pane, type to write; `Enter` splits the line,
`Backspace`/`Delete` edit, arrow keys (and `Home`/`End`) move the cursor,
`Tab` inserts two spaces. `Ctrl-S` saves the script to the scripts
directory, `Ctrl-E` compile-checks it and reports the result in the
editor's message line. The pane title shows the filename, with ` *`
while the buffer has unsaved changes. `Ctrl-W t` cycles the pane away
from the editor (the buffer is kept); `edit <name>` from a shell brings
it back.

The **map** pane shows the open subnet as a tree of discovered servers —
`●` marks where you are, `○` marks other discovered servers, `◆` marks a
discovered vault (with its lock state, or `drained` once emptied).
Undiscovered servers are hidden. The header line carries the subnet's
seed and the current Trace level. With no subnet open it tells you to
`dive` first.

## Where files live

The layout, save and scripts all live under one config folder,
`<config>/hackergame/`, where `<config>` is:

- `$XDG_CONFIG_HOME` if set, otherwise
- on Windows, `%APPDATA%` (e.g. `C:\Users\you\AppData\Roaming`), otherwise
- `$HOME/.config`.

On Windows `%APPDATA%` wins over `HOME`, so the game finds the same
files whether it's started from Explorer (which doesn't set `HOME`) or
from a shell that does. Each file can also be pointed elsewhere with
its own environment variable, below.

## Layout file

The pane tree (structure, sizes, content types, focus) is saved as JSON to:

- `$HACKERGAME_LAYOUT_FILE` if set, otherwise
- `<config>/hackergame/layout.json` (see [Where files live](#where-files-live))

Delete the file to start from the default layout (shell left, log right).
A corrupt layout file is ignored with a warning and the default layout is
used instead.

## Scripts directory

Scripts are saved as `<name>.pipe` files under:

- `$HACKERGAME_SCRIPTS_DIR` if set, otherwise
- `<config>/hackergame/scripts` (see [Where files live](#where-files-live))

Names are normalized: surrounding whitespace is trimmed, `.pipe` is
appended if missing, and names containing `/`, `\`, or `..` are refused.
`edit` opens an existing script or starts a new one; `run` and `compile`
read the saved file.

## Save file

The game — routing keys, wallet credits, the open and parked subnets,
tutorial progress, the rack and storage — is saved as versioned JSON to:

- `$HACKERGAME_SAVE_FILE` if set, otherwise
- `<config>/hackergame/save.json` (see [Where files live](#where-files-live))

The client saves on exit and loads on launch; `save` writes it now.
A subnet is stored as its seed plus what changed (position, discovery,
Trace, vault lock/drain state), so a save is small and a load rebuilds
the dive from the seed. Delete the file to start over with a fresh
game and the tutorial from step one. A corrupt or mismatched save is
rejected with a warning and a fresh start.
