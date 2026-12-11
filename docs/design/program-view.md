# Hackergame program view and runtime control

Design note, 9 December 2026. Not a slice plan: it records a direction
and the questions it raises. The proposed slices are listed in
[SLICES.md](../../SLICES.md#proposed--program-view-no-milestone-yet).

## Summary

Three linked ideas push hackergame from a pure terminal toward a terminal
plus a live view of your code at work:

1. **The IDE is part of the game.** The editor you write scripts in is an
   in-world tool that grows with you, not a menu outside the fiction.
2. **Running programs play out like a real-time strategy game.** When a
   script runs, you see its processes moving through the subnet,
   contesting servers and spending fuel, instead of only reading a result
   line.
3. **You can only steer what you built to listen.** By default you watch.
   A program that accepts commands at runtime can be redirected mid-run,
   but listening costs something and opens a door others can use.

New inspirations sit beside hackmud and Bitburner: EXAPUNKS, Shenzhen I/O
and TIS-100 from Zachtronics.

## Where the repo stands

As of slice 01.7 (merged 5 November 2026), the pieces this direction
builds on already exist in the native Rust and ratatui client.

| Piece | Today | What this note adds |
| ----- | ----- | ------------------- |
| Editor pane (`src/editor.rs`) | Line numbers, Ctrl-S save, Ctrl-E compile check | Debugging, stepping, live state |
| Pipe and the VM (`src/pipe.rs`, `src/vm.rs`) | Deterministic, 16 registers, fixed fuel and noise per instruction | A trace of each run the view can replay |
| Script runs | Run to completion, report fuel and noise at the end | Visible while running; steerable if built to listen |
| Map pane | Text tree of discovered servers, vaults marked | The surface programs are drawn on |

SLICES.md commits to a native terminal build and marks the 3D world as a
far-future state, waiting on an engine decision. The program view is not
that 3D world: it is a 2D, top-down view of the subnet, which keeps it
within reach of the current build.

## The program view

The program view draws the subnet top-down and shows each running program
as units on it: where it is, what it is doing, and what it is costing.
Watching is the default; you write the program, press run, and see it play
out.

- **What you see:** servers as nodes, discovered links as paths, your
  processes as units moving between them, ICE and other players' processes
  as opposing units, vaults and locks as objectives.
- **What each unit shows:** current instruction or stage, fuel left, noise
  made, and the Trace it is adding to the subnet.
- **Why it works with the VM:** runs are deterministic, so the view can be
  driven by a trace of VM steps. The same trace gives replays, a scrubber,
  and a fair way to show a run to someone else.
- **Why watching is enough at first:** the satisfaction comes from writing
  something and seeing it work, the way a Zachtronics solution plays out.
  Control comes later and costs something (next section).

The first version can be a new pane type in the existing terminal, drawn
in characters on the map pane's layout. A real GUI window can follow once
the view proves fun.

## Runtime control is a capability

A program can only take orders mid-run if you wrote it to listen. That
makes control something you design and pay for, not a free RTS mouse.

- **How you build it:** a listen primitive in the language (a port or
  channel the program reads from), and handlers that decide what each
  command does. Pipe stays fire-and-forget; listening arrives with a later
  language, likely Hex.
- **What it costs:** polling for commands spends fuel every tick, and an
  open listener adds noise, so a steerable program is louder and
  shorter-lived than a closed one.
- **What it risks:** a listener is attack surface. Anyone who finds the
  port can try to send it commands. This fits story #45 (hijacking worker
  scripts in a contested leak): a closed script can't be hijacked, a
  listening one can.
- **How it's checked:** the capability analyzer flags a binary as
  *listens*, and signing can require an authenticated channel so only
  your terminal is obeyed.

The tradeoff gives the design its shape: watch a quiet, safe program, or
steer a loud, exposed one.

## The in-game IDE

The editor pane already lives in the game; the next step is making it the
place you understand your code, not just type it. Each feature can be
earned or bought in the fiction, like hardware.

- **Step and inspect:** run a script one instruction at a time against a
  saved subnet seed, with registers, fuel and noise shown live.
- **Dry runs in the homelab:** replay a seed locally to test a script with
  no Trace cost, extending today's rule that compiling is safe anywhere.
- **Cost readout:** fuel and noise per line, shown in the gutter, so
  optimising is visible work.
- **Linked to the program view:** clicking a unit jumps to the line it is
  running; stepping in the editor moves the unit.

Open question: which of these are tools you start with and which are
upgrades, given that a better debugger is itself a kind of power.

## What to take from each inspiration

These are design takeaways from memory of each game, not a review of them.

| Game | What to take | Where it lands in hackergame |
| ---- | ------------ | ---------------------------- |
| hackmud | Persistent multiplayer hacking, scripts as tradeable assets, players attacking players | Market, PvP, syndicates |
| Bitburner | Scripts that keep running and earning while you're away, scaling compute | Daemons, home mining |
| EXAPUNKS | Small agents that move between hosts, copy themselves and carry data; you watch them run | The program view's units moving through a subnet |
| Shenzhen I/O | A fake datasheet manual as part of the fiction, cost and size budgets | `manual`, hardware with limits |
| TIS-100 | Tiny constrained nodes, a found manual, puzzles that reward odd tricks | Hex and later languages, optimisation |

What all three Zachtronics games share, and hackergame should borrow, is
the score after a solution: histograms of cycles, size and cost against
everyone else. That fits slice 9 (Write tighter code) and the Ratings
stories (#79 to #88), using fuel, noise and instruction count as the
measures.

## How it fits the slices

The direction can grow in steps that each stand alone, with the GUI
decision left until the terminal version shows whether the view is fun.

1. **Run traces.** The VM records each step of a run. No visible change,
   but it unlocks everything below.
2. **Program view pane.** A new pane type that replays a run's trace on
   the map in characters, watch-only.
3. **Live view.** The pane follows a run as it happens, with fuel, noise
   and Trace per unit.
4. **IDE stepping.** Step a script against a seed in the homelab, linked
   to the program view.
5. **Listening programs.** A listen primitive, the analyzer's *listens*
   flag, and hijack risk (#45).
6. **GUI window.** Only if steps 2 to 5 earn it; a 2D window, still
   separate from the 3D world.

## Open questions

- [ ] Is the program view its own milestone, or folded into existing
  slices (the editor in slice 1, Hex in slice 9, hijacking in slice 10)?
- [ ] Does the GUI change the engine question, or can a 2D view use a
  lighter tool than the 3D world would need?
- [ ] Which language introduces listening, and is it a capability every
  language can gain?
- [ ] Can other players see your units in a shared subnet, and does
  watching them reveal your code?
- [ ] Do Zachtronics-style score histograms compare against all players,
  friends, or a syndicate?

### Suggested answers (Claude, 10 December 2026; not decided)

- **Milestone:** steps 1 to 3 as one small milestone after 02; step 4 with
  09.1, step 5 with Hex (09.2) and hijacking (10), histograms with 11.1.
- **GUI:** it doesn't force the engine question; a 2D view can use a much
  lighter tool than a 3D world.
- **Listening:** Hex first, as a capability any compiled language can gain
  later, flagged by the same analyzer.
- **Visibility:** rivals see your units and their noise, not your code,
  which matches how noise already works and keeps scripts tradeable.
- **Histograms:** all players first; friends and syndicate filters once
  syndicates (13.1) exist.
