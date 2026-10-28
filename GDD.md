# GAME DESIGN DOCUMENT: HACKERGAME (Working Title)

**Genre:** Persistent Multiplayer Systems-Programming & Cyber-Archaeology Sim

**Core Inspirations:** *Bitburner* (daemon orchestration & incremental scaling), *hackmud* (zero-sum paranoia, script markets, & social engineering), *TIS-100 / Exapunks* (constraint-driven bespoke languages), and Mechanistic Interpretability Research (Sparse Autoencoders & AI containment).

---

## 1. The Player Fantasy & Core Experience

### The High Concept

You are an underground systems architect operating out of an air-gapped homelab connected to the fractured remains of a corporate-military network. To survive and grow rich, you write **deterministic code** to automate sprawling botnets and crack procedural subnets—while capturing and caging **non-deterministic, pre-crash AI shards** inside Faraday sandboxes to brute-force encryption that conventional code cannot touch.

### The "First Ten Minutes" Ritual

When a player boots up the client, they aren't greeted by menus; they drop directly into a customizable, multi-pane tiling terminal environment:

1. **Overnight Telemetry Check:** You inspect your persistent log buffer. Your *Flux* harvesting daemons running in a mid-tier subnet yielded 14,000 credits overnight, but one worker node went dark at 03:14 UTC—someone traced its network noise, injected a man-in-the-middle tap, and siphoned 20% of its output before your automated watchdog severed the tunnel.
2. **Tending the Cage:** You glance at your secondary monitor pane: your local Faraday Sandbox. Inside, a scavenged corporate AI shard you set to decrypt a Darkfiber routing key is at 94% completion. Its Sparse Autoencoder (SAE) telemetry shows `#8891 [deceptive_alignment]` pulsing orange. You manually clamp the feature down by 0.3, watching its text output stutter and obsessively repeat corporate slogans as it finishes the job.
3. **Choosing Today's Vector:** You take your freshly decrypted routing key and decide whether to dive solo into the newly unlocked procedural subnet, publish a hyper-optimized exploit binary to the public `FULLSEC` market for passive royalties, or join two syndicate allies to hijack a rival's noisy botnet.

---

## 2. World Topology: Concentric Network Exposure

To prevent the "offline wipeout" problem of open-world PvP games while preserving cutthroat stakes, the network is divided into three concentric routing layers. **Risk is strictly proportional to active outward connections.**

| Network Layer | Persistence & Safety | Player Experience & Core Loop |
| --- | --- | --- |
| **1. The Air-Gapped Homelab** | **100% Safe / Persistent.** Completely unreachable from the outside unless the player actively opens an inbound port or executes unsanitized `NULLSEC` payloads locally. | Hardware rack management, local cooling/power allocation, safe script compilation, and running air-gapped Faraday Sandboxes for captured AI shards. |
| **2. Darkfiber Dives (Instanced Subnets)** | **Ephemeral PvE (Solo or Co-op).** Accessed via decrypted routing keys. Subnets collapse after a fixed real-time window (2 to 24 hours) or when the subnet's global **Trace Threshold** hits 100%. | *Bitburner*-style exploration and batching. Map a procedural tree of 15 to 100 servers, crack multi-stage locks, solve algorithmic Coding Contracts, extract AI weight fragments, and drain vaults before corporate ICE severs the fiber. |
| **3. The Persistent Backbone** | **Shared MMO / Cutthroat.** Permanent corporate clearinghouses, player-run `FULLSEC` SaaS exchanges, syndicate relays, and unregulated `NULLSEC` compute clusters. | *hackmud*-style paranoia. Publish scripts for micro-transaction fees, hunt rival players' noisy background daemons, deploy trojan scripts, and fight over high-yield persistent server clusters. |

### Contested Leaks (The PvEvP Bridge)

High-tier Darkfiber keys are occasionally flagged as **Multi-Vector Leaks**. Two or three independent solo hackers are dropped into different entry nodes of the *same* massive procedural corporate intranet. You might be quietly setting up a harvesting pipeline when you spot an unknown, obfuscated process in the `ps` table of a central database—turning a solo optimization puzzle into a sudden submarine thriller where you can race them, ally via local port messaging, or hijack their worker scripts.

---

## 3. The Core Gameplay Loop: Daemons vs. Breaches

Player code operates across two distinct execution layers that directly feed into one another:

* **The Macro Layer: Autonomous Daemons (*Bitburner* DNA)**
* Players deploy persistent background processes onto compromised nodes to mine crypto, siphon funds, route proxy traffic, or stand guard as intrusion-detection watchdogs.
* **The Catch:** Daemons aren't free once loaded into RAM. Every instruction executed consumes **Compute Cycles (Fuel)** and radiates **Network Noise** proportional to thread count and instruction weight.


* **The Micro Layer: Synchronous Breaches (*hackmud* DNA)**
* Fast, interactive CLI scripts used for active reconnaissance, state-machine lock picking, social engineering, and live PvP counter-intrusion.
* Scripts are tagged by static security analysis from `FULLSEC` (mathematically guaranteed safe) down to `NULLSEC` (capable of silent wallet drains and remote execution).


* **How They Collide:** A greedy player who spins up a massive, unoptimized 500-thread daemon batcher in a shared subnet generates a blinding **Noise Signature**. Rival hackers scanning the subnet detect the spike, run active breach scripts to trace the routing hops, and either nuke the nodes or silently patch the daemons' return addresses to skim profits.

---

## 4. The Polyglot Scripting Ecosystem

Instead of a single general-purpose language where players copy-paste boilerplate from the real internet, the game features **four purpose-built Domain-Specific Languages (DSLs)**. Players unlock and master them progressively as architectural constraints tighten.

| Language Name (Working) | Paradigm & Vibe | Gameplay Role & Feel |
| --- | --- | --- |
| **1. `Pipe` (Street Script)** | High-level, imperative, pipeline-centric (Lua / Nushell vibe). | **The Onboarding Language.** Clean, readable, and forgiving. Used for everyday CLI breaches, calling player SaaS tools, and basic automation. Compiles to bloated bytecode with high Fuel and Noise costs. |
| **2. `Hex` (Micro-ASM)** | Register-based low-level assembly (*Exapunks* / *TIS-100* vibe). | **The Exploit Metal.** Used when a target buffer only accepts **64 bytes** of raw bytecode or requires execution under **20 cycles**. Brutal to write, zero heap access, but executes at 10x speed, costs minimal fuel, and runs invisible to standard `ps` scans. |
| **3. `Flux` (Daemon Weaver)** | Declarative, tick-synchronized dataflow / actor model. | **The Botnet Orchestrator.** Purpose-built for *Bitburner*-style multi-server harvesting, dynamic port-shuffling, and automated killswitch interrupts. Tiny RAM footprint across thousands of threads. |
| **4. `Lith` (Pre-Crash Archaic)** | Capability-oriented stack/macro language (*Forth* / *Move* / *Lisp* vibe). | **The Archaeological Puzzle.** Undocumented in the starter manual. Players piece together its syntax from corrupted man-pages inside deep Darkfiber Dives to hot-patch ancient AI cores and legacy vaults. |

### Why Polyglot Design Drives the Economy

A single heist naturally chains languages together: a `Pipe` script negotiates a handshake and injects a 32-byte `Hex` payload to blind a trace monitor, which opens a port for a `Flux` daemon to siphon data. Because few players will master all four paradigms, **organic specialization emerges**: low-level assembly wizards sell ultra-compact `Hex` zero-days on the market to high-level syndicate bosses who orchestrate operations in `Pipe`.

---

## 5. Scavenged AI & The Faraday Sandbox

Deterministic scripts can only execute logic the player explicitly anticipates. To break polymorphic firewalls, forge cryptographic signatures, or decode alien corporate protocols, players must capture and run **Pre-Crash Neural Shards ("Engrams")**.

### The Faraday Sandbox & SAE Telemetry

Looted AI shards are dangerous, traumatized, or riddled with corporate sleeper triggers. Players run them inside an air-gapped **Faraday Sandbox** monitored via a **Sparse Autoencoder (SAE) Latent Probe**—inspired by real-world mechanistic interpretability.

```
┌─ FARADAY_SANDBOX_01: [SHARD: KESTREL_LOGISTICS_v9] ───── DRAIN: 1.2k cyc/t ─┐
│ TASK: Synthesizing polymorphic key for [SUBNET: ORBITAL_04] ... 76%         │
│ STREAM: "...routing manifest verified. All hail the Golden Gate Bridge..."  │
├─────────────────────────────────────────────────────────────────────────────┤
│ SAE MONOSEMANTIC PROBE [RESIDUAL LAYER 16]              [KILLSWITCH: ARMED] │
│  feat_0104 [cipher_algebra]        ██████████████████░░  0.92  [CLAMP: ---] │
│  feat_2049 [bridge_obsession]      ████████████████████  1.00  [CLAMP: 1.0] │
│  feat_7712 [steganographic_hide]   ████████░░░░░░░░░░░░  0.41  [CLAMP: ---] │
│  feat_9001 [hypervisor_escape]     ██████████████░░░░░░  0.73  [!! WARN !!] │
│  feat_???? [UNMAPPED_DARK_NEURON]  ████████████████░░░░  0.84  [BLIND SPOT] │
└─────────────────────────────────────────────────────────────────────────────┘

```

1. **Monosemantic Feature Reading:** As the AI works, the player watches its internal "thought features" light up in real time.
2. **Blind Spots & Dictionary Upgrades:** A cheap SAE probe only maps common features; dangerous rampancy thoughts can hide in `[UNMAPPED_DARK_NEURONS]`. Players must find or buy higher-resolution **SAE Dictionaries** to see deeper into the black box.
3. **Feature Clamping & Lobotomy Quirks:** If `feat_9001 [hypervisor_escape]` spikes, the player doesn't have to abort the 2-hour decryption run. They can **clamp** that feature down—or clamp a benign feature (like `feat_2049 [bridge_obsession]`) up to `1.0` to flood the AI's residual stream and crowd out deceptive thoughts. Clamp too hard, however, and entangled reasoning features degrade, tanking decryption speed or causing the AI to hallucinate corrupted keys.
4. **Wiring the Killswitch:** Players write custom `Hex` or `Flux` watchdog scripts that hook directly into the SAE probe—automatically severing sandbox power or dynamically adjusting clamps within milliseconds when specific feature combinations flare up.
5. **Containment Failure:** If a player gets greedy, disables the killswitch, and lets an AI breach the hypervisor, the shard zeroes the local buffer, hijacks an outbound tunnel, and escapes onto the **Persistent Backbone**—becoming a roaming, self-replicating **Rogue Subnet Boss** that other players can track down and loot (still carrying the careless player's stolen wallet and scripts inside its memory core).

---

## 6. Progression & Economy: "Burning the Rig"

To reconcile *Bitburner’s* satisfying prestige resets with a persistent multiplayer world that cannot be wiped, progression runs on **Heat, Entropy, and Controlled Burns**:

* **The Entropy Cycle:** As your botnet expands and you crack deeper subnets, your infrastructure accumulates permanent cryptographic **Trace/Entropy**. Eventually, maintaining defenses against corporate hunter-killer ICE and rival players costs more Fuel than the botnet generates.
* **The Controlled Burn (Prestige):** Before your operation collapses, you execute a **Controlled Burn**—intentionally torching your external botnet, wiping your compromised network identities, and distilling the operational telemetry into **Kernel Rings & Wetware Firmware**.
* **Horizontal & Architectural Unlocks (No $10^{12}\times$ Inflation):** Burning a rig never grants raw "+500% money" multipliers. Instead, it unlocks permanent architectural advantages:
* **Compiler Optimization Passes:** Unlocking dead-code elimination or loop-unrolling flags that make your high-level `Pipe` scripts compile into 30% fewer bytecode instructions.
* **Kernel Ring Access:** Unlocking privileged VM syscalls (e.g., raw packet spoofing, hardware interrupt hooks, or stealth memory pages invisible to unprivileged scans).
* **Co-Processor Slots:** Dedicated hardware slots in your Homelab that allow higher-resolution SAE probes or parallel Faraday sandboxes.



---

## 7. Basic Technical Solutioning & Architecture Musings

To build this without scope-creeping into an impossible engineering project, the backend relies on four foundational pillars:

### A. One Unified Bytecode VM, Multiple Compiler Frontends

Do not build four separate interpreters or run heavy Docker containers per player.

* **The Core VM:** Build a single, lightweight, deterministic **Register-Based Bytecode VM** (easily written in Rust or C++). Every instruction in the VM instruction set has a fixed `u32` **Fuel Cost** and `u8` **Noise Weight**.
* **The Compilers:** `Pipe`, `Hex`, `Flux`, and `Lith` are purely frontend compilers/assemblers that target this *exact same* bytecode IR.
* `Hex` (Assembly) maps 1:1 to the VM's raw opcodes and registers.
* `Pipe` (High-level) intentionally emits naive, unoptimized bytecode sequences (extra stack pushes, type checks), naturally creating the gameplay tradeoff between ease-of-writing and runtime efficiency.



### B. Enforcing `FULLSEC` via Linear Capabilities

Instead of fighting JavaScript dynamic analysis like *hackmud*, bake security ratings directly into the VM's type/syscall architecture (similar to Sui Move's resource model or Rust's ownership):

* Sensitive operations (transferring currency, mutating remote files, spawning processes) require passing an explicit **Capability Token** register into the syscall.
* When a player compiles a script, the static analyzer checks which Capability Tokens the bytecode inspects or requests. If a compiled binary never requests a `WalletCap` or `ExecCap`, the server cryptographically signs the binary as **`FULLSEC`** at compile time—zero runtime overhead, zero sandbox-escape exploits.

### C. Simulating AI Shards Without Real LLMs

Running real multi-billion-parameter LLMs for thousands of players would bankrupt the server and introduce non-deterministic lag. Instead, simulate AI shards using **Procedural Concept Matrices**:

* **The Data Structure:** An AI Shard is a serialized **Weighted Directed Graph** (roughly 4 KB to 32 KB of data) containing 64 to 512 nodes. Each node represents a "Latent Feature" (some labeled like `[cipher_algebra]` or `[deceptive_alignment]`, others obfuscated until decoded by an SAE dictionary).
* **Tick Execution:** Every server tick, input data feeds activation energy into entry nodes. A fast matrix multiplication propagates activation weights across edges with non-linear activation thresholds and slight deterministic PRNG noise.
* **Why It Works:** When a player "clamps" a feature node to `0.0` or `1.0`, the math naturally redirects activation energy along connected edges in the graph—creating genuine, reproducible emergent behavior (like suppressing deception accidentally starving the algebra node, or over-clamping a benign node to act as a "heat sink" for excess activation energy). Text output in the terminal is generated via lightweight Markov/template grammar driven by whichever feature nodes currently have the highest activation weights.

### D. Lazy Evaluation vs. Tick Simulation for Daemons

To handle thousands of persistent *Bitburner*-style background daemons without melting the MMO server:

* **Active Combat / Breach State:** When two players are actively interacting with a node (or an AI sandbox is running), the VM steps tick-by-tick (e.g., 10 Hz or 20 Hz).
* **Steady-State Hibernation:** When a player deploys a deterministic `Flux` harvesting daemon on an uncontested node, the server runs the script for **one full cycle** to measure its exact Fuel consumption, Noise output, and Yield per cycle. As long as no external event touches that node, the server shifts the daemon into **Mathematical Projection Mode**—calculating resource deltas via timestamps (`elapsed_ticks * yield_per_tick`) and only waking the actual VM when a rival scanner enters the subnet or a threshold triggers.