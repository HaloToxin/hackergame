# Hackergame — milestone slices

Canonical record of how the milestone backlogs are cut into buildable slices.
Each story issue carries a `slice: MM.S` label mirroring this document, so
slices are queryable in the tracker; this file carries the goals, order, and
dependencies that labels can't.

## Approach

- Committed direction: **native build** (approach #2). The browser/cloud direction
  is set aside. The 3D world is a far-future state, out of scope for near-term
  building.
- Slices are ordered, buildable, testable increments. Each slice makes something
  newly playable or true, and earlier slices unlock later ones.
- Slice numbering is `MM.S`, where `MM` is the milestone's sequence number
  (01–17, the intended build order) and `S` is the slice within it. Note the
  GitHub milestone numbers (29–45) do **not** match the 01–17 sequence; slice
  numbers follow the build order, not the GitHub numbers.
- Every story issue sits in exactly one slice: 284 issues across 17 milestones.
- **Future-state slices** are marked `FUTURE 3D STATE`. They group the 3D-world
  stories (apartment, grid, megablock, body) that depend on a 3D engine
  decision that hasn't been made. They are sliced and ordered like the rest so
  the work isn't lost, but they are not part of the native TUI build.
- The first slices of M29 follow the thin-slice pattern already discussed:
  terminal + panes + homelab + a small (hand-built/seeded) subnet + scan/map +
  locks via built-in commands + Trace + collapse + extraction. Pipe/VM,
  procedural generation, wallet economy depth, and the tutorial come after.
- The first slices are **local-only**. #209 (server persistence) is the last
  slice of M29 and is flagged as blocked on a server-architecture decision;
  local save covers everything before it.

## How slices are recorded

- This file is the canonical record.
- Each story issue carries one label per slice, named `slice: MM.S` (e.g.
  `slice: 01.1`), applied to each member story issue — 49 labels across 284
  issues.
- Slice order within a milestone is build order. Cross-milestone dependencies
  are noted on the slice that carries them.

## Out of scope for this plan

- #287 (Play the game on macOS) and #288 (Play the game on Linux): platform
  stories, in no milestone. They become build targets once there is a native
  build to target.
- #210 (Remove game design document): done, closed.
- #4 (Close a pane): closed duplicate of #5 — see Flags.

---

## M29 — 01 First dive (43 issues, 7 slices)

### 01.1 Boot and panes
Goal: the client boots straight into a tiling terminal; the player can split,
resize, and close panes, choose what each pane shows, and the layout persists
between sessions.
- #1 The client to boot straight into a terminal with no menus
- #2 Split the terminal into multiple panes
- #3 Resize panes
- #5 Close a pane
- #6 Choose what each pane shows (shell, log, sandbox, editor)
- #7 My pane layout saved between sessions

### 01.2 Enter the subnet
Goal: a personal homelab exists from first login, and with a decrypted
low-tier key the player opens a subnet alone, scans to discover neighbours,
and maps them.
- #12 A personal homelab that exists from my first login
- #24 Use a decrypted routing key to open a Darkfiber subnet
- #25 Enter a subnet alone
- #28 Scan from a server to discover its neighbours
- #29 See a map of the servers I've discovered
- #278 Find low-tier routing keys already decrypted
- Note: key supply in this slice is decrypted low-tier keys (#278). Encrypted
  keys (#23) and decryption (#138) arrive in M30 — that split is by design,
  confirmed by #23's 2026-11-01 update. The subnet here is hand-built or
  seeded; procedural generation is 01.4.

### 01.3 Locks, Trace, collapse, vault, wallet
Goal: the dive has stakes — multi-stage locks, vaults that pay credits into a
visible wallet, Trace that rises with the player's actions and collapses the
subnet at 100% or when the time window runs out, and extracted loot kept
after a collapse.
- #30 Work out how much real time is left before the subnet collapses
- #31 The subnet to collapse when its time window (1 to 3 hours) runs out
- #32 See the subnet's global Trace Threshold
- #33 My actions to raise the Trace Threshold
- #34 The subnet to collapse when Trace hits 100%
- #35 Keep what I extracted before a collapse
- #36 Crack a multi-stage lock on a server
- #39 Drain a vault
- #95 A credits wallet
- #96 See my balance
- #274 Estimate time left with an uptime-style command
- #276 Hide any plain countdown from the screen
- Notes: locks are opened with built-in breach commands in this slice;
  script-driven lock picking comes in 01.6. #276 rewrites #30 — the plain
  countdown #30 builds is replaced by the uptime-style estimate (#274).
  #31's fixed window is later rewritten by #271 (04.1).

### 01.4 Procedural subnets
Goal: subnets are procedurally generated trees of 15 to 100 servers instead of
the hand-built/seeded subnet from 01.2.
- #27 Each subnet to be a procedurally generated tree of 15 to 100 servers
- #199 A procedural subnet generator

### 01.5 Language stack
Goal: the deterministic register-based bytecode VM exists, and Pipe compiles
to (deliberately naive) bytecode for it, with pipelines and readable errors.
- #110 `Pipe` available from the start
- #111 Chain commands with pipelines in `Pipe`
- #112 `Pipe` errors to be forgiving and readable
- #189 One register-based bytecode VM
- #190 The VM to be fully deterministic
- #193 A `Pipe` compiler that deliberately emits naive bytecode

### 01.6 Write and run scripts
Goal: the in-game editor, saving and compiling with errors, and a starter
manual; interactive, recon, and breach scripts run in the shell, locks can be
picked by script, and compiling in the homelab carries no exposure risk.
- #22 Compile scripts in my homelab without any exposure risk
- #68 Run interactive scripts that execute synchronously in my shell
- #69 Reconnaissance scripts that reveal a target's details
- #70 Pick state-machine locks with breach scripts
- #104 An in-game code editor
- #105 Save scripts to my homelab
- #106 Compile a script and see errors
- #109 A starter manual for the languages I've unlocked
- Depends on: 01.5.

### 01.7 Tutorial and persistence
Goal: the first dive is teachable and durable — a tutorial starting in the
full-screen terminal hands out a starter key, and player state persists.
- #209 Player state persisted on the server
- #229 Start the tutorial in the full-screen terminal
- #277 Get a decrypted starter routing key in the tutorial
- Notes: #209 is the server-persistence step and needs a server-architecture
  decision; local save covers all earlier slices. #229's 3D reveal (#230) is
  future state and lives in 02.5.

---

## M30 — 02 Home and the cagebox (32 issues, 5 slices)

### 02.1 Rack hardware
Goal: the player can view the hardware rack, install hardware into slots, and
order more from a shop in the terminal.
- #17 View my hardware rack
- #18 Install a piece of hardware into a rack slot
- #279 Order hardware from a shop in the terminal
- Note: #279 relates to #237 (12.2, building vendor) — two acquisition paths
  whose relationship is an open question on #237. #143 (02.4) makes shard
  task duration depend on sandbox hardware, so rack upgrades matter there.

### 02.2 Shard engine
Goal: shards exist as weighted directed graphs, generate procedurally,
activate tick-by-tick, and produce text driven by their top features.
- #200 AI shards stored as weighted directed graphs of 64 to 512 nodes (4 KB to 32 KB serialized)
- #201 A procedural shard generator
- #202 Shard activations propagated each tick by matrix multiplication with non-linear thresholds and seeded PRNG noise
- #204 Shard text generated from a Markov or template grammar driven by the top features
- #205 Contested nodes and running sandboxes stepped tick-by-tick at 10 to 20 Hz

### 02.3 Collect shards
Goal: dives yield encrypted routing keys and AI weight fragments; shards are
collected and inventoried.
- #23 Find encrypted routing keys as loot
- #38 Extract AI weight fragments from servers
- #134 Collect AI shards (Engrams) from dives
- #135 See my inventory of shards
- Note: encrypted keys need decryption (#138, 02.4); lowest-tier keys already
  drop decrypted (#278, 01.2).

### 02.4 Run shards in the sandbox
Goal: shards load into the Faraday Sandbox, take tasks — including decrypting
routing keys — show progress and output, and deliver results; task duration
depends on sandbox hardware versus shard power.
- #136 Load a shard into a Faraday Sandbox in my homelab
- #137 Assign a task to a running shard
- #138 A shard task that decrypts routing keys
- #142 See a task's progress and time remaining
- #143 Shard task duration set by sandbox hardware vs. shard power
- #144 See the shard's text output stream
- #145 The shard's text to reflect its most active features
- #146 Receive the task's result when it completes
- Depends on: 02.2, 02.3.

### 02.5 The 3D apartment — FUTURE 3D STATE
Goal: the homelab is a walkable first-person room; the desk, rack, and cagebox
are physical objects; the tutorial reveals the room partway through.
- #214 Walk around the homelab as a 3D apartment in first person
- #215 Sit at the desk to lock the camera onto the monitor
- #216 Stand up from the desk to walk around again
- #217 Show the live TUI on monitors from across the room
- #218 Make the hardware rack a physical object in the room
- #219 Install hardware into a rack slot by hand
- #223 Make the cagebox a physical Faraday cage in the room
- #224 Show the shard task countdown on the cagebox display
- #230 Reveal the 3D room partway through the tutorial
- #231 Teach the rack, router and cagebox after the reveal
- #232 Log in at the terminal and sit back to enter the room
- #280 Deliver ordered hardware to the apartment
- Depends on: a 3D engine decision; the terminal homelab (01.2, 02.1) and
  shard tasks (02.4). Notes: #218 replaces #17's terminal rack view; #219 is
  the physical version of #18; #224 is the 3D countdown display; #230 carries
  an open question (what triggers the reveal) needing a design decision;
  #280 pairs with the terminal order flow (#279, 02.1).

---

## M34 — 03 Earn while you sleep (25 issues, 5 slices)

### 03.1 Daemon basics
Goal: daemons keep running while the player is offline, and can be listed,
killed, and run with a chosen thread count; a crypto-mining daemon earns.
- #54 My daemons to keep running while I'm offline
- #55 List all my running daemons
- #56 Kill one of my daemons
- #57 Run a daemon with a chosen number of threads
- #58 A crypto-mining daemon
- Depends on: VM (01.5) for execution, wallet (01.3) for earnings.

### 03.2 Compute costs
Goal: every instruction a daemon runs consumes fixed Compute, usage is
visible, out-of-Compute behavior is defined, and daemons are measured for one
full cycle then switched to projection mode instead of being simulated
tick-by-tick.
- #63 Every instruction a daemon runs to consume Compute
- #64 See each daemon's Compute usage
- #65 Know what happens when a daemon runs out of Compute
- #107 See a compiled script's byte size, instruction count, Compute cost and Noise weight
- #191 Every opcode to have a fixed `u32` Compute cost and `u8` Noise weight
- #206 An uncontested daemon run for one full cycle to measure its Compute, Noise and Yield
- #207 Measured daemons switched to projection mode (`elapsed_ticks * yield_per_tick`)

### 03.3 Power, cooling, and Compute supply
Goal: power and cooling are allocated between hardware with visible
consequences when short; home hardware supplies Compute up to capacity,
supply is visible, a mining daemon can run capped on the home rack, and
Compute is shared between daemons and active scripts.
- #19 Allocate power between my hardware
- #20 Allocate cooling between my hardware
- #21 See what happens when power or cooling is short
- #211 Home hardware supplies Compute up to its capacity
- #213 See Compute supply: home capacity used and cloud credit burn
- #281 Run a mining daemon on my own rack, capped by its Compute
- #282 Share Compute between daemons and my active scripts
- Depends on: rack hardware (02.1). Notes: #213's cloud-burn half depends on
  cloud Compute (#212, 07.1); #282 depends on interactive scripts (01.6).

### 03.4 Offline log
Goal: a persistent log buffer shows what happened while offline, including
each daemon's yield since last login.
- #8 A persistent log buffer of events that happened while I was offline
- #9 The log to show each daemon's yield since my last login
- Depends on: 03.1.

### 03.5 3D rack life — FUTURE 3D STATE
Goal: power, cooling, and Compute show up physically — cables and airflow,
rack LEDs and fan noise, heat and noise before failure — and the offline log
prints on a printer while the player is away.
- #220 Show rack power and cooling as cables and airflow
- #221 Reflect Compute use through rack LEDs and fan noise
- #222 Make an under-cooled rack run hot and loud before it fails
- #228 Print the offline log on a printer while away
- Depends on: 03.3, 03.4, and the 3D apartment (02.5).

---

## M31 — 04 Dive the grid (23 issues, 4 slices)

### 04.1 Subnet lifetimes by key rarity
Goal: each subnet stays open 1 to 3 hours depending on its routing key's
rarity, with known rough lifetimes per tier, and the uptime estimate gets more
precise with better tools.
- #271 Keep each subnet open for 1 to 3 hours by key rarity
- #272 Give each rarity tier a known rough lifetime
- #275 Make the uptime estimate more precise with better tools
- Note: #271 rewrites #31 (01.3). #275 builds on #274 (01.3).

### 04.2 ICE severs the connection
Goal: corporate ICE can sever a dive, and being forced out costs anything not
yet extracted.
- #40 Corporate ICE to sever my connection when it catches me
- #267 Lose anything not yet extracted when forced out
- Note: the 3D consequences of being severed — HP damage (#264) and forced
  exit at 0 HP (#265) — live in 04.4. In the TUI, severing ends the dive.
  #267 ties into #35 (01.3).

### 04.3 The 3D grid — FUTURE 3D STATE
Goal: each subnet is a separate walkable 3D world laid out from its server
tree, with fog of war over undiscovered servers, per-corporation
architecture, wrist-terminal actions, Trace-driven sky, lighting, and sentinel
patrols, and decay from the outer nodes inward as time runs out.
- #255 Jack into a dive from the desk chair
- #256 Show each subnet as a separate virtual 3D world
- #257 Lay out the grid from the subnet's server tree
- #258 Walk between servers in the grid
- #259 Hide undiscovered servers in fog until scanned
- #260 Give each corporation's network its own architecture
- #261 Do every dive action from a wrist terminal
- #262 Shift the grid's sky and lighting as Trace rises
- #263 Start sentinel patrols as Trace rises
- #273 Decay the grid from the outer nodes inward as time runs out
- Depends on: a 3D engine decision; the dive loop (M29). #257 builds on #27
  (01.4); #259 on #28 (01.2); #261 covers the dive actions from #36–#39
  (01.3); #262 on #32–#33 (01.3).

### 04.4 Body and forced exits — FUTURE 3D STATE
Goal: the player has HP that ICE damage reduces, with condition effects,
recovery, forced exit at 0 HP, and jack-out/jack-in while the subnet is open.
- #244 Give the player character HP
- #251 Blur the view and flicker the wrist terminal when in bad condition
- #252 Keep typing reliable whatever the player's condition
- #253 Recover HP over time or with items
- #264 Take HP damage when ICE severs the connection
- #265 Force the player out of the dive at 0 HP
- #266 Fall out of the chair and wake up hurt when forced out
- #268 Jack out and back in while the subnet is still open
- Depends on: 04.3 and #40 (04.2).

---

## M32 — 05 Keep the shard in line (22 issues, 5 slices)

### 05.1 SAE probe and dictionaries
Goal: the probe panel lists a shard's features with live activation bars,
flags blind spots and dangerous thresholds, and higher-resolution dictionaries
— bought or found in dives — reveal more features.
- #147 An SAE probe panel that lists a shard's features with activation bars
- #148 Feature activations to update live
- #149 Unmapped features shown as a blind spot
- #150 A warning when a dangerous feature passes a threshold
- #151 Buy a higher-resolution SAE Dictionary
- #152 Find SAE Dictionaries in dives
- #153 An installed dictionary to reveal previously unmapped features

### 05.2 Clamping
Goal: features can be clamped to a chosen value and released, with crowd-out
tactics and over-clamp costs — slower tasks, corrupted results — and clamps
apply during propagation.
- #154 Clamp a feature to a chosen value
- #155 Release a clamp
- #156 Clamping a benign feature high to crowd out other features
- #157 Over-clamping to slow the task
- #158 Over-clamping to risk a corrupted result
- #203 Clamps applied during propagation
- Depends on: 05.1 and the shard engine (02.2).

### 05.3 Killswitch
Goal: the sandbox killswitch arms and disarms, and sandbox power can be cut
manually to stop a shard instantly.
- #159 Arm and disarm the sandbox killswitch
- #160 Cut sandbox power manually

### 05.4 Scripted containment
Goal: scripts can read SAE feature values, cut sandbox power, and adjust
clamps, and watchdog scripts react within one tick.
- #161 My scripts to read SAE feature values
- #162 My scripts to cut sandbox power
- #163 My scripts to adjust clamps
- #164 Watchdog scripts to react within one tick
- Depends on: 05.1–05.3 and scripting (01.6).

### 05.5 New shard tasks
Goal: shards can break polymorphic firewalls, forge cryptographic signatures,
and decode alien corporate protocols.
- #139 A shard task that breaks polymorphic firewalls
- #140 A shard task that forges cryptographic signatures
- #141 A shard task that decodes alien corporate protocols
- Depends on: shard tasks (02.4).

---

## M33 — 06 Share a subnet (7 issues, 1 slice)

### 06.1 Shared subnets and contested leaks
Goal: players can invite others into a subnet, or collide in a Multi-Vector
Leak — dropped at different entry nodes of the same intranet, visible as
obfuscated processes, able to message through local ports — with loot going
to whoever extracts it first.
- #26 Invite other players into my subnet
- #41 Know when a routing key is a Multi-Vector Leak before I use it
- #42 A Multi-Vector Leak to drop 2 or 3 players into different entry nodes of the same intranet
- #43 Another player's processes to show up obfuscated in a server's `ps` table
- #44 Message another player through local port messaging
- #46 Loot to go to whoever extracts it first
- #270 Show contested-leak players as glitchy silhouettes
- Note: the first multiplayer slice. Depends on server persistence (#209,
  01.7) and a networking/server decision. #270 is the 3D presentation of #43;
  in the TUI the same information shows as obfuscated `ps` entries.

---

## M44 — 07 Daemons on the Backbone (6 issues, 1 slice)

### 07.1 The Backbone and remote daemons
Goal: a shared, permanent network exists; a first foothold comes from
breaching a low-security public node, daemons deploy onto compromised nodes,
and NULLSEC clusters rent as cheap, risky cloud Compute.
- #47 A shared, permanent network that every player connects to
- #49 Rent NULLSEC compute clusters as cheap, risky cloud Compute
- #53 Deploy a daemon onto a node I've compromised
- #59 A fund-siphoning daemon
- #212 Cloud Compute as a credit drain
- #283 Breach a low-security public node as my first Backbone foothold
- Depends on: server/Backbone architecture. #53 needs compromised nodes (M29
  dive loop); #283 is the onboarding path into the Backbone. #212 completes
  the cloud half of #213 (03.3).

---

## M45 — 08 Keep a foothold (3 issues, 1 slice)

### 08.1 Footholds
Goal: dive play earns a lasting foothold that survives subnet collapse and
runs daemons that keep earning after the dive is over.
- #284 Earn a foothold through what I do in a dive
- #285 Keep my foothold after the subnet collapses
- #286 Run daemons on a foothold
- Depends on: dive loop (M29), daemon deployment (#53, 07.1), subnet collapse
  (#31, 01.3). #284 and #285 carry open questions (what earns a foothold,
  what a foothold survives) — worth settling before building.

---

## M35 — 09 Write tighter code (11 issues, 2 slices)

### 09.1 Pipe's trade-offs and progressive unlocks
Goal: Pipe is the starter language and deliberately compiles bloated; languages
unlock as skill grows; algorithmic Coding Contracts on servers reward code
skill.
- #37 Solve algorithmic Coding Contracts found on servers
- #108 Unlock languages progressively
- #113 `Pipe` to compile to bloated bytecode with high Compute and Noise
- Depends on: Pipe (01.5) and dive servers (01.2). #108 carries an open
  question (the unlock order) — worth settling before building.

### 09.2 Hex assembly
Goal: Hex maps 1:1 to VM opcodes with no heap access, byte and cycle limits,
about 10x Pipe's speed at minimal Compute, and can be injected from a Pipe
script; the assembler targets the VM.
- #114 Write `Hex` assembly that maps 1:1 to VM opcodes and registers
- #115 `Hex` to have no heap access
- #116 Some targets to reject payloads over a byte limit (such as 64 bytes)
- #117 Some targets to require execution within a cycle limit (such as 20 cycles)
- #118 `Hex` to run about 10x faster than `Pipe`
- #119 `Hex` to cost minimal Compute
- #121 Inject a `Hex` payload from a `Pipe` script
- #192 A `Hex` assembler targeting the VM
- Depends on: 09.1 (Hex as a later unlock) and the VM (01.5).

---

## M36 — 10 Hunt and be hunted (27 issues, 5 slices)

### 10.1 Open the door
Goal: the homelab is unreachable from outside by default, with inbound ports
the player opens and closes at will.
- #13 My homelab to be unreachable from outside by default
- #14 Open an inbound port on my homelab
- #15 Close an inbound port
- Note: ports only mean something once there is a network to reach them — in
  the local-only build this is a stub until multiplayer (06.1, 07.1).

### 10.2 Noise and watchdogs
Goal: daemons radiate Noise by thread count and instruction weight, Noise is
visible and scannable, hops are traceable, watchdogs detect intrusions and
sever hostile tunnels, and the log records nodes going dark and losses.
- #10 The log to show a timestamped entry when one of my nodes goes dark
- #11 The log to say how much an attacker took before my defenses stopped them
- #61 A watchdog daemon that detects intrusions on my nodes
- #62 My watchdog to sever a hostile tunnel automatically
- #66 Daemons to emit Network Noise based on thread count and instruction weight
- #67 See each daemon's Noise output
- #72 Scan a subnet for Noise Signatures
- #73 Trace the routing hops behind a noise spike
- Depends on: daemons (03.1), Compute/Noise costs (03.2), offline log (03.4).

### 10.3 Hunt rivals
Goal: rival daemons can be nuked, patched, or tapped, worker scripts hijacked,
breaches fought live, and tampering detected — and Hex processes hide from
standard `ps` scans.
- #45 Hijack another player's worker scripts in a shared subnet
- #74 Nuke a rival's node
- #75 Patch a rival daemon's return address
- #76 Place a man-in-the-middle tap on a rival's daemon
- #77 Fight back live against someone breaching my node
- #78 Know when one of my daemons has been tapped or patched
- #120 `Hex` processes hidden from standard `ps` scans
- #208 A projected daemon woken into the VM when a rival scanner enters its subnet or a threshold triggers
- Depends on: 10.2, multiplayer (06.1), Hex (09.2). #208 depends on
  projection mode (#207, 03.2).

### 10.4 Territory and trojans
Goal: high-yield persistent server clusters can be captured and defended,
trojans deployed onto rivals, proxy-routing daemons run, and social
engineering tools exist.
- #50 Capture a high-yield persistent server cluster
- #51 Defend a server cluster I hold
- #52 Deploy a trojan script onto a rival's system
- #60 A proxy-routing daemon
- #71 Social engineering tools
- Depends on: the Backbone (07.1). #71 carries an open question (what the
  tools are) — worth settling before building.

### 10.5 3D breach feedback — FUTURE 3D STATE
Goal: the router shows open ports physically and strobes red during a breach,
and a homelab breach pulls the player out of a dive.
- #226 Show open inbound ports on a physical router
- #227 Strobe the router red during a breach in progress
- #269 Pull the player out of a dive when the homelab is breached
- Depends on: 10.1 and the 3D apartment (02.5). #269 carries an open question
  (how much warning the player gets).

---

## M37 — 11 Sell your scripts (22 issues, 3 slices)

### 11.1 Static analysis and ratings
Goal: every compiled script gets a security rating from capability analysis —
no sensitive capabilities rates FULLSEC, wallet-draining or remote execution
rates NULLSEC, with intermediates in between — and currency transfer, file
mutation, and process spawning each require a capability token.
- #79 Every compiled script to get a security rating
- #80 Scripts that request no sensitive capabilities rated `FULLSEC`
- #81 Scripts that can drain wallets or execute remotely rated `NULLSEC`
- #82 Intermediate ratings between `FULLSEC` and `NULLSEC`
- #85 Transferring currency to require a wallet capability
- #86 Mutating remote files to require a capability
- #87 Spawning processes to require an exec capability
- #196 A static analyzer that lists the capability tokens a binary requests
- Note: #82 carries an open question (how many intermediates, what they are).

### 11.2 Trust before you run
Goal: a script's rating and requested capabilities are visible before running,
FULLSEC binaries carry a server signature, the VM rejects unentitled syscalls,
and running a NULLSEC payload locally warns first.
- #16 A clear warning before I run a `NULLSEC` payload locally
- #83 See a script's rating before I run it
- #84 See which capabilities a script requests
- #88 `FULLSEC` binaries to carry a server signature
- #197 The server to sign binaries that request no sensitive capabilities
- #198 The VM to reject sensitive syscalls made without the required capability token
- Depends on: 11.1 and scripting (01.6).

### 11.3 The FULLSEC market
Goal: corporate clearinghouses host a market where scripts publish with
per-use fees and royalties, are browsable and callable from Pipe, binaries sell
outright, and credits move between players.
- #48 Corporate clearinghouses on the Backbone
- #89 Publish a compiled script to the `FULLSEC` market
- #90 Set a per-use fee on a published script
- #91 Receive royalties each time someone calls my script
- #92 Browse and search the market
- #93 Call a market script from my own `Pipe` code
- #94 Sell a binary outright (such as a `Hex` zero-day)
- #97 Send credits to another player
- Depends on: 11.1–11.2, wallet (01.3), Pipe (01.5), the Backbone (07.1).
  #48 carries an open question (what clearinghouses do beyond hosting the
  market).

---

## M38 — 12 Live in the megablock (14 issues, 2 slices)

### 12.1 Hunger and thirst
Goal: the player has hunger and thirst meters that drain while online and
during dives, refillable from food and drink stored in the fridge, with
stimulants for a dive buff and crash, and harm when meters run low.
- #245 Give the player character hunger and thirst meters
- #246 Drain hunger and thirst only while online
- #247 Keep draining hunger and thirst during a dive
- #248 Buy food and drink from vending machines and a food stall
- #249 Store food and drink in the apartment fridge
- #250 Use stimulants for a short dive buff followed by a crash
- #254 Harm the player when hunger or thirst runs low
- Notes: the meters and drain rules work in the terminal; the vending
  machines, food stall, and fridge are 3D presentations — in the TUI they'd
  be shop commands. Depends on body/HP (#244, 04.4) for the harm mechanics.
  #250 and #254 carry open questions (buff/crash numbers, harm severity).

### 12.2 The megablock building — FUTURE 3D STATE
Goal: the apartment sits in a huge building with walkable halls, stairs, and
lobby; progression moves the player to bigger units holding more racks; a
vendor sells hardware, the landlord bills rack power, and other players appear
in shared areas.
- #233 Place the apartment in a huge apartment building
- #234 Walk the building's hallways, stairs and lobby
- #235 Move to a bigger unit as you progress
- #236 Fit more racks and hardware in a bigger unit
- #237 Buy hardware from a vendor in the building
- #238 Pay the landlord for the power the rack draws
- #243 See other players in the building's shared areas
- Depends on: the 3D apartment (02.5). #236/#238 tie to rack/power systems
  (02.1, 03.3); #237 is the physical counterpart of the terminal shop (#279,
  02.1) and carries an open question — does it replace or sit alongside the
  in-terminal hardware market? #238 and #243 also carry open questions.

---

## M39 — 13 Run with a crew (10 issues, 2 slices)

### 13.1 Syndicates
Goal: players can create, join, invite to, and leave syndicates, run joint
operations against rivals, and use syndicate relays on the Backbone.
- #98 Create a syndicate
- #99 Invite players to my syndicate
- #100 Accept a syndicate invite
- #101 Leave a syndicate
- #102 Run a joint operation with syndicate allies against a rival
- #103 Syndicate relays on the Backbone
- Depends on: multiplayer (06.1) and the Backbone (07.1). #103 carries an
  open question (what relays do mechanically).

### 13.2 Visiting and syndicate floors
Goal: players can visit each other's apartments with access control and
hardware protection, and syndicates can claim a shared building floor.
- #239 Visit another player's apartment
- #240 Control who can visit your apartment
- #241 Stop visitors from touching or taking your hardware
- #242 Claim a shared building floor for your syndicate
- Depends on: 13.1 and the megablock (12.2, future 3D). #242 references
  "Epic K" (unexplained) and carries an open question.

---

## M40 — 14 Flux botnets (7 issues, 1 slice)

### 14.1 Flux
Goal: Flux lets players write declarative dataflow programs that deploy across
many servers in sync with server ticks, use very little RAM, shuffle ports,
and trigger killswitch interrupts automatically; the compiler targets the VM.
- #122 Write declarative dataflow programs in `Flux`
- #123 `Flux` programs to execute in sync with server ticks
- #124 Deploy one `Flux` program across many servers at once
- #125 `Flux` threads to use very little RAM
- #126 `Flux` to shuffle ports dynamically
- #127 `Flux` to trigger killswitch interrupts automatically
- #194 A `Flux` compiler targeting the VM
- Depends on: VM (01.5), daemons (03.1), killswitch (05.3).

---

## M41 — 15 When the shard gets out (8 issues, 1 slice)

### 15.1 Containment failure
Goal: a shard whose killswitch is disabled and warnings ignored can breach the
hypervisor, zero the local buffer, steal wallet and scripts, and become a
self-replicating Rogue Subnet Boss on the Backbone that players can track down
and loot.
- #165 A shard to be able to breach the hypervisor if I disable the killswitch and ignore its warnings
- #166 A breach to zero my local buffer
- #167 An escaped shard to take my wallet and scripts with it
- #168 An escaped shard to become a roaming Rogue Subnet Boss on the Backbone
- #169 Rogue bosses to self-replicate
- #170 Track down a rogue boss
- #171 Defeat a rogue boss and loot the wallet and scripts inside it
- #225 Make the room react when containment fails
- Depends on: shards/sandbox (02.4), killswitch (05.3), the Backbone (07.1).
  #225 is the 3D presentation piece (and references "Epic T"); the rest of
  the slice is buildable in the TUI.

---

## M42 — 16 Lith archaeology (7 issues, 1 slice)

### 16.1 Lith
Goal: Lith is absent from the starter manual and learned fragment by fragment
from corrupted man-pages found in deep dives, saved to a personal reference,
then written and compiled to hot-patch ancient AI cores and open legacy vaults;
the compiler targets the VM.
- #128 `Lith` to be missing from the starter manual
- #129 Find corrupted man-page fragments for `Lith` in deep dives
- #130 Collected fragments saved to a personal reference
- #131 Write and compile `Lith` code
- #132 Hot-patch ancient AI cores with `Lith`
- #133 Open legacy vaults with `Lith`
- #195 A `Lith` compiler targeting the VM
- Depends on: VM (01.5), the starter manual (01.6, #109), and the dive loop
  (M29/M31 — "deep" implies later, harder subnets).

---

## M43 — 17 Burn the rig (17 issues, 3 slices)

### 17.1 Entropy
Goal: infrastructure gains permanent Entropy as the botnet grows and deeper
subnets are cracked; Entropy is visible, raises defense Compute costs, and
draws hunter-killer ICE.
- #172 My infrastructure to gain permanent Entropy as my botnet grows and I crack deeper subnets
- #173 See my Entropy level
- #174 Defense Compute costs to rise with Entropy
- #175 Hunter-killer ICE to target high-Entropy players
- Depends on: daemons/botnet (03.1, 07.1) and ICE (04.2).

### 17.2 Controlled Burn
Goal: a burn can be previewed and executed — destroying the external botnet
and wiping compromised identities while the homelab survives — converting
telemetry into Kernel Rings and Wetware Firmware.
- #176 Preview what a Controlled Burn will give me
- #177 Execute a Controlled Burn
- #178 A burn to destroy my external botnet
- #179 A burn to wipe my compromised network identities
- #180 My homelab to survive a burn
- #181 A burn to convert my operation's telemetry into Kernel Rings and Wetware Firmware
- Depends on: 17.1.

### 17.3 Permanent unlocks
Goal: burn currency buys permanent unlocks — Pipe dead-code elimination and
loop unrolling, raw packet spoofing, interrupt hooks, stealth memory pages,
and co-processor slots for a higher-resolution SAE probe or an extra parallel
sandbox.
- #182 Unlock dead-code elimination for `Pipe`
- #183 Unlock loop unrolling for `Pipe`
- #184 Unlock a raw packet spoofing syscall
- #185 Unlock hardware interrupt hooks
- #186 Unlock stealth memory pages hidden from unprivileged scans
- #187 A co-processor slot that supports a higher-resolution SAE probe
- #188 A co-processor slot that runs an additional parallel sandbox
- Depends on: 17.2. #187 needs SAE (05.1); #188 needs the sandbox (02.4).

---

## Proposed — Program view (no milestone yet)

Proposed, not agreed: no GitHub milestone, issues or slice labels exist
for these yet, and they are not counted below. The direction is recorded
in [docs/design/program-view.md](docs/design/program-view.md), with its
open questions. If accepted, steps 1 to 3 would form a small milestone
after M30 (02); the later steps fold into existing slices.

### P.1 Run traces
Goal: the VM records each step of a run (instruction, registers, fuel,
noise). No visible change; it unlocks the view, replays and stepping.

### P.2 Program view pane
Goal: a new pane type replays a run's trace on the subnet map in
characters, watch-only.
- Depends on: P.1.

### P.3 Live view
Goal: the program view follows a run as it happens, showing fuel, noise
and Trace per unit.
- Depends on: P.2.

### Later steps (fold into existing slices)
- **IDE stepping:** step a script against a seed in the homelab, linked to
  the program view. Suggested home: 09.1.
- **Listening programs:** a listen primitive, the analyzer's *listens*
  flag, and hijack risk (#45). Suggested home: 09.2 (Hex) and 10.
- **GUI window:** a 2D window, only if the terminal view proves fun.
  Separate from the 3D world.

## Slice counts

| Milestone | Issues | Slices |
|---|---|---|
| 01 First dive | 43 | 7 |
| 02 Home and the cagebox | 32 | 5 |
| 03 Earn while you sleep | 25 | 5 |
| 04 Dive the grid | 23 | 4 |
| 05 Keep the shard in line | 22 | 5 |
| 06 Share a subnet | 7 | 1 |
| 07 Daemons on the Backbone | 6 | 1 |
| 08 Keep a foothold | 3 | 1 |
| 09 Write tighter code | 11 | 2 |
| 10 Hunt and be hunted | 27 | 5 |
| 11 Sell your scripts | 22 | 3 |
| 12 Live in the megablock | 14 | 2 |
| 13 Run with a crew | 10 | 2 |
| 14 Flux botnets | 7 | 1 |
| 15 When the shard gets out | 8 | 1 |
| 16 Lith archaeology | 7 | 1 |
| 17 Burn the rig | 17 | 3 |
| **Total** | **284** | **49** |

Six slices are entirely future 3D state (02.5, 03.5, 04.3, 04.4, 10.5, 12.2),
covering 44 issues. Two more issues are 3D presentation pieces inside
otherwise-buildable slices: #225 (15.1) and #270 (06.1). Slice 12.1's
hunger/thirst mechanics are buildable in the TUI; only their shopping
presentation is 3D.

## Flags

1. **#4 vs #5 — closed duplicate.** #4 "Close a pane" and #5 "Close a pane"
   are identical (same title, body, and Story ID A4; #4 even has a typo,
   "workspace.."). #4 is closed with no milestone; #5 is open in M29. #4
   looks like the closed duplicate and #5 the live issue. No live story is
   unassigned. Worth confirming #4 stays closed rather than deleting it.
   No other duplicate titles exist across the 288 issues.
2. **Rewrite relationships.** #276 rewrites #30 (plain countdown → uptime
   estimate) and #271 rewrites #31 (fixed 1–3h window → lifetime by key
   rarity). Both are noted on their slices; building the later story replaces
   the earlier one's implementation.
3. **Replace relationship.** #218 (physical rack) replaces the view in #17
   (terminal rack view). When the 3D apartment (02.5) is built, #17's
   presentation changes.
4. **Tutorial split across milestones.** #229 and #277 sit in M29 while the
   3D-reveal half of the tutorial (#230, #231, #232) sits in M30. That's
   arguably correct — the reveal belongs with the apartment — but the tutorial
   is one experience split in two. #230 also carries an open question (what
   triggers the reveal) needing a design decision.
5. **#209 (server persistence) is in M29 but presumes a server.** The
   first slices are local-only by design; #209 is the last slice of M29 and
   is blocked on a server-architecture decision. Local save covers everything
   before it.
6. **#213 (M34) half-depends on M44.** Its cloud-credit-burn half needs
   cloud Compute (#212, 07.1); only the home-capacity half is buildable in
   M34.
7. **Key economy spans M29 → M30 by design.** M29's dive loop runs on
   decrypted keys (#277 starter, #278 low-tier drops); encrypted keys (#23)
   and decryption (#138) arrive in M30. Confirmed by #23's 2026-11-01 update.
8. **#237's open question is a real fork.** "Does this replace or sit
   alongside an in-terminal hardware market?" — the building vendor (12.2)
   vs the terminal shop (#279, 02.1). Needs a design decision before 12.2.
9. **Unexplained epic references.** #242 references "Epic K" and #225
   references "Epic T" — no matching epic exists in the issues. Probably
   leftover labels from the breakdown; worth a look before building 13.2
   or 15.1.
10. **#40's consequences straddle TUI and 3D.** #40 (ICE severs the
    connection) is the only non-3D consequence story in M31's first half;
    its HP/forced-exit consequences (#264–#267) are split between the TUI
    slice 04.2 (#267) and the 3D slice 04.4 (#264–#266, #268).
11. **Many stories carry open questions.** The ones that affect slicing or
    need decisions before building are called out on their slices (#230,
    #237, #242, #284/#285, #108, #71, #82, #48, #103, #250, #254, #269).
    The rest are per-story details, not slicing problems.
12. **M29 justifies more than the 2–4 slice guideline.** At 43 issues it is
    the largest milestone by far, and its natural cut is 7 slices — the thin
    vertical slice alone is three of them (01.1–01.3) before the language
    stack, procedural generation, tutorial, and persistence.
