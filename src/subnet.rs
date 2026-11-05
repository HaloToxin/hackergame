//! Subnet model: a hand-built tree of servers the player dives into.
//!
//! Slice 01.2 (issues #24, #25, #28, #29): a decrypted routing key opens
//! the subnet, the player enters it alone, scans from a server to discover
//! its neighbours, and sees a map of the servers discovered so far.
//!
//! Slice 01.3 (issues #30–#36, #39, #95, #96, #274, #276): some servers
//! hold vaults behind multi-stage locks; the subnet carries a global Trace
//! Threshold that rises with the player's actions and collapses the subnet
//! at 100%, and a real-time window (from the routing key's rarity tier)
//! that collapses it when it runs out. No plain countdown is ever shown —
//! the player reads the time from an uptime-style estimate instead.
//!
//! The subnet is deliberately hand-built, not procedural — procedural
//! generation is slice 01.4. The tree is fixed: 12 nodes, depth 3, rooted
//! at the entry gateway. Discovery is the only thing that changes: a
//! server is hidden until a scan from an adjacent server reveals it.
//!
//! Slice 01.4 (issues #27, #199): the hand-built tree is replaced by
//! procedural generation (`crate::gen`). Every dive gets a fresh tree of
//! 15 to 100 servers, deterministic for its seed — same seed in, same
//! subnet out — with four vaults placed so a careful full clear always
//! costs under 100 Trace (see [`Subnet::optimal_clear_trace`]).

use std::collections::HashSet;
use std::time::{Duration, Instant};

/// Trace at which the subnet collapses (issue #34).
pub const TRACE_MAX: u8 = 100;

/// Trace raised by each noisy action (issue #33). Tuned so a careful
/// full clear of all four vaults lands at 92% on the old hand-built
/// subnet — tense, with room for a couple of wrong turns; sloppy play
/// (scan-spam) collapses the dive. The generator keeps the same
/// tuning honest for generated subnets (see `optimal_clear_trace`).
pub const TRACE_SCAN: u8 = 4;
pub const TRACE_MOVE: u8 = 1;
pub const TRACE_BREACH: u8 = 3;
pub const TRACE_DRAIN: u8 = 6;

/// One server in the subnet.
#[derive(Debug, Clone)]
pub struct Server {
    /// Short name, used by `cd` and shown on the map.
    pub name: String,
    /// Address on the subnet.
    pub address: String,
    /// One-line flavour, shown by `where`.
    pub blurb: String,
    /// Indices of adjacent servers.
    pub neighbours: Vec<usize>,
    /// A vault behind a multi-stage lock, if this server holds one
    /// (slice 01.3, issues #36/#39).
    pub vault: Option<Vault>,
}

/// A vault: credits behind a multi-stage lock (issues #36, #39).
///
/// The lock is cracked one stage per `breach` command; once every stage is
/// cracked the vault can be drained exactly once, moving its credits into
/// the player's wallet. Script-driven lock picking arrives in slice 01.6.
#[derive(Debug, Clone)]
pub struct Vault {
    /// Stages the lock has in total.
    pub stages_total: u8,
    /// Stages cracked so far.
    pub stages_cracked: u8,
    /// Credits inside, paid to the wallet on `drain`.
    pub credits: u64,
    /// True once drained; a drained vault holds nothing.
    pub drained: bool,
}

impl Vault {
    pub(crate) fn new(stages: u8, credits: u64) -> Self {
        Vault {
            stages_total: stages,
            stages_cracked: 0,
            credits,
            drained: false,
        }
    }

    /// True once every stage is cracked.
    pub fn is_open(&self) -> bool {
        self.stages_cracked >= self.stages_total
    }

    /// Stages still locked.
    pub fn stages_left(&self) -> u8 {
        self.stages_total - self.stages_cracked
    }
}

/// Outcome of a `breach` attempt on the current server's lock.
#[derive(Debug, PartialEq, Eq)]
pub enum Breach {
    /// No vault (hence no lock) on this server.
    NoVault,
    /// The vault was already drained — nothing left to open.
    AlreadyDrained,
    /// The lock was already fully cracked.
    AlreadyOpen,
    /// One stage cracked; `u8` stages remain.
    Cracked(u8),
    /// The final stage cracked; the lock is now open.
    Opened,
}

/// Outcome of a `drain` attempt on the current server's vault.
#[derive(Debug, PartialEq, Eq)]
pub enum Drain {
    /// No vault on this server.
    NoVault,
    /// The lock still has `u8` stages to crack.
    Locked(u8),
    /// The vault was already drained.
    AlreadyDrained,
    /// The vault is drained; `u64` credits move to the wallet.
    Drained(u64),
}

/// A subnet the player has opened with a routing key.
#[derive(Debug)]
pub struct Subnet {
    pub name: String,
    /// The seed this subnet was generated from (slice 01.4): the same
    /// seed always produces the same subnet.
    pub seed: u64,
    pub servers: Vec<Server>,
    /// Servers the player has discovered (by index). The entry node is
    /// discovered on entry; everything else is hidden until scanned.
    pub discovered: HashSet<usize>,
    /// Index of the server the player is currently on.
    pub current: usize,
    /// Global Trace Threshold, 0–100 (issues #32/#33). Rises with the
    /// player's actions; the subnet collapses at 100 (#34).
    pub trace: u8,
    /// Real time the dive opened (issue #31). The window keeps running
    /// while the subnet is parked at the homelab.
    pub opened_at: Instant,
    /// Real-time window for this dive, from the routing key's rarity tier
    /// (issue #31): 1–3 hours. The subnet collapses when it runs out.
    pub window: Duration,
}

impl Subnet {
    /// The subnet for a dive: procedurally generated from the default
    /// seed (slice 01.4, issues #27/#199). `window` is the real-time
    /// dive window (issue #31), set by the caller from the routing key's
    /// rarity tier. Deterministic: every call produces the same subnet.
    /// Test-only: live dives get a fresh seed from the clock.
    #[cfg(test)]
    pub fn seeded(window: Duration) -> Self {
        Self::seeded_at(window, Instant::now())
    }

    /// Like [`Subnet::seeded`], but with an explicit open time — used by
    /// tests to place a dive anywhere in (or past) its window.
    #[cfg(test)]
    pub fn seeded_at(window: Duration, opened_at: Instant) -> Self {
        crate::gen::generate_at(crate::gen::DEFAULT_SEED, window, opened_at)
    }

    pub fn current_server(&self) -> &Server {
        &self.servers[self.current]
    }

    /// Scan from the current server: discover its neighbours. Returns the
    /// indices newly discovered by this scan (empty when everything
    /// adjacent is already known).
    pub fn scan(&mut self) -> Vec<usize> {
        let mut fresh = Vec::new();
        for &n in &self.servers[self.current].neighbours {
            if self.discovered.insert(n) {
                fresh.push(n);
            }
        }
        fresh
    }

    /// Find a server by name (case-insensitive).
    pub fn find_by_name(&self, name: &str) -> Option<usize> {
        self.servers
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(name))
    }

    /// True when `idx` is discovered and adjacent to the current server —
    /// i.e. the player can move there.
    pub fn can_move_to(&self, idx: usize) -> bool {
        idx < self.servers.len()
            && self.discovered.contains(&idx)
            && self.servers[self.current].neighbours.contains(&idx)
    }

    /// Move to a discovered adjacent server. Returns false when the move
    /// is not allowed (undiscovered, not adjacent, or out of range).
    pub fn move_to(&mut self, idx: usize) -> bool {
        if self.can_move_to(idx) {
            self.current = idx;
            true
        } else {
            false
        }
    }

    // --- Trace (issues #32, #33, #34) ---

    /// Raise the global Trace Threshold by `n` points, saturating at 100.
    /// Trace never decays within a dive (no decay is specified); a fresh
    /// dive starts at 0.
    pub fn add_trace(&mut self, n: u8) {
        self.trace = self.trace.saturating_add(n).min(TRACE_MAX);
    }

    /// True once Trace has hit 100% — the subnet collapses (#34).
    pub fn trace_collapsed(&self) -> bool {
        self.trace >= TRACE_MAX
    }

    /// Plain-language band for the current Trace level (#32).
    pub fn trace_band(&self) -> &'static str {
        match self.trace {
            0..=24 => "quiet",
            25..=49 => "warm",
            50..=74 => "hot",
            _ => "critical",
        }
    }

    // --- Time window (issue #31) ---

    /// Real time elapsed since the dive opened.
    pub fn elapsed(&self, now: Instant) -> Duration {
        now.duration_since(self.opened_at)
    }

    /// Real time left in the window, saturating at zero.
    pub fn time_left(&self, now: Instant) -> Duration {
        self.window.saturating_sub(self.elapsed(now))
    }

    /// True once the dive window has run out (#31).
    pub fn time_collapsed(&self, now: Instant) -> bool {
        self.elapsed(now) >= self.window
    }

    /// True when the subnet has collapsed for either reason.
    pub fn collapsed(&self, now: Instant) -> bool {
        self.trace_collapsed() || self.time_collapsed(now)
    }

    /// Minimal Trace cost of a careful full clear: visit every vault,
    /// breach every stage, drain every vault, assuming optimal play —
    /// scan each node on the route once, never scan twice, never wander.
    /// The generator uses this to guarantee every subnet is clearable
    /// under 100 Trace (issues #27, #33, #34).
    ///
    /// The cheapest walk of a tree visits every edge of the minimal
    /// subtree spanning the entry and the vaults twice, except the edges
    /// on the final leg home, visited once; the scans are one per node
    /// on that subtree that has a child on it.
    pub fn optimal_clear_trace(&self) -> u32 {
        let vaults: Vec<usize> = self
            .servers
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.vault.as_ref().map(|_| i))
            .collect();
        if vaults.is_empty() {
            return 0;
        }
        let parents = self.parent_map();
        let mut marked = vec![false; self.servers.len()];
        let mut max_depth = 0usize;
        for &v in &vaults {
            let mut n = v;
            let mut depth = 0;
            while n != 0 {
                marked[n] = true;
                n = parents[n];
                depth += 1;
            }
            marked[0] = true;
            max_depth = max_depth.max(depth);
        }
        let edges = marked.iter().filter(|&&m| m).count() - 1;
        let moves = 2 * edges - max_depth;
        let scans = self
            .servers
            .iter()
            .enumerate()
            .filter(|(i, s)| {
                marked[*i]
                    && s.neighbours
                        .iter()
                        .any(|&nb| marked[nb] && parents[nb] == *i)
            })
            .count();
        let stages: u32 = vaults
            .iter()
            .map(|&i| self.servers[i].vault.as_ref().unwrap().stages_total as u32)
            .sum();
        let drains = vaults.len() as u32;
        (moves * TRACE_MOVE as usize + scans * TRACE_SCAN as usize) as u32
            + stages * TRACE_BREACH as u32
            + drains * TRACE_DRAIN as u32
    }

    // --- Locks and vaults (issues #36, #39) ---

    /// Crack one stage of the lock on the current server's vault.
    pub fn breach_current(&mut self) -> Breach {
        let Some(vault) = self.servers[self.current].vault.as_mut() else {
            return Breach::NoVault;
        };
        if vault.drained {
            return Breach::AlreadyDrained;
        }
        if vault.is_open() {
            return Breach::AlreadyOpen;
        }
        vault.stages_cracked += 1;
        if vault.is_open() {
            Breach::Opened
        } else {
            Breach::Cracked(vault.stages_left())
        }
    }

    /// Drain the vault on the current server. Returns the credits moved
    /// to the wallet, or why the drain cannot happen yet.
    pub fn drain_current(&mut self) -> Drain {
        let Some(vault) = self.servers[self.current].vault.as_mut() else {
            return Drain::NoVault;
        };
        if vault.drained {
            return Drain::AlreadyDrained;
        }
        if !vault.is_open() {
            return Drain::Locked(vault.stages_left());
        }
        vault.drained = true;
        Drain::Drained(vault.credits)
    }

    /// Text rendering of the discovered servers as a tree, rooted at the
    /// entry gateway. Undiscovered servers are hidden entirely — the map
    /// shows only what the player has found. The current server is marked
    /// with `●`; other discovered servers with `○`. Discovered servers
    /// holding a vault carry a `◆` marker with the vault's state.
    pub fn map_lines(&self) -> Vec<String> {
        let mut lines = vec![format!(
            "subnet {} (seed {}) — {} discovered · trace {}% ({})",
            self.name,
            self.seed,
            self.discovered.len(),
            self.trace,
            self.trace_band()
        )];
        let parents = self.parent_map();
        self.render_node(0, "", true, &parents, &mut lines);
        lines
    }

    /// Parent of every node in the tree rooted at the entry gateway,
    /// by breadth-first search. The root's parent is itself.
    fn parent_map(&self) -> Vec<usize> {
        let mut parent = vec![usize::MAX; self.servers.len()];
        parent[0] = 0;
        let mut frontier = vec![0usize];
        while let Some(node) = frontier.first().copied() {
            frontier.remove(0);
            for &n in &self.servers[node].neighbours {
                if parent[n] == usize::MAX {
                    parent[n] = node;
                    frontier.push(n);
                }
            }
        }
        parent
    }

    fn render_node(
        &self,
        idx: usize,
        prefix: &str,
        is_last: bool,
        parents: &[usize],
        lines: &mut Vec<String>,
    ) {
        let server = &self.servers[idx];
        let marker = if idx == self.current { "●" } else { "○" };
        let vault = match &server.vault {
            None => String::new(),
            Some(v) if v.drained => " ◆ vault drained".to_string(),
            Some(v) if v.is_open() => format!(" ◆ vault open — {} cr", v.credits),
            Some(v) => format!(
                " ◆ vault — lock {}/{}",
                v.stages_cracked, v.stages_total
            ),
        };
        if idx == 0 {
            lines.push(format!(
                "{marker} {} ({}){vault}",
                server.name, server.address
            ));
        } else {
            let branch = if is_last { "└── " } else { "├── " };
            lines.push(format!(
                "{prefix}{branch}{marker} {} ({}){vault}",
                server.name, server.address
            ));
        }
        let child_prefix = if idx == 0 {
            String::new()
        } else if is_last {
            format!("{prefix}    ")
        } else {
            format!("{prefix}│   ")
        };
        let children: Vec<usize> = self
            .servers
            .iter()
            .enumerate()
            .filter(|(n, _)| parents[*n] == idx && *n != idx)
            .map(|(n, _)| n)
            .filter(|&n| self.discovered.contains(&n))
            .collect();
        let count = children.len();
        for (i, child) in children.into_iter().enumerate() {
            self.render_node(child, &child_prefix, i + 1 == count, parents, lines);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Walk from the entry to `target` along its parent chain, scanning
    /// at each step so every hop is discovered before the move.
    fn walk_to(subnet: &mut Subnet, target: usize) {
        let parents = subnet.parent_map();
        let mut chain = vec![target];
        let mut n = target;
        while n != 0 {
            n = parents[n];
            chain.push(n);
        }
        chain.reverse();
        for &next in chain.iter().skip(1) {
            subnet.scan();
            assert!(subnet.move_to(next), "walk_to failed at {next}");
        }
    }

    /// First vault on the subnet: (index, stages, credits).
    fn first_vault(subnet: &Subnet) -> (usize, u8, u64) {
        subnet
            .servers
            .iter()
            .enumerate()
            .find_map(|(i, s)| s.vault.as_ref().map(|v| (i, v.stages_total, v.credits)))
            .expect("subnet has a vault")
    }

    /// Depth of a server (edges from the entry gateway).
    fn depth(subnet: &Subnet, idx: usize) -> usize {
        let parents = subnet.parent_map();
        let mut d = 0;
        let mut n = idx;
        while n != 0 {
            n = parents[n];
            d += 1;
        }
        d
    }

    #[test]
    fn seeded_subnet_is_a_connected_tree_in_15_to_100() {
        let subnet = Subnet::seeded(Duration::from_secs(3600));
        let n = subnet.servers.len();
        assert!((15..=100).contains(&n), "{n} servers");
        assert_eq!(subnet.current, 0);
        assert_eq!(subnet.discovered.len(), 1);
        // Every node reachable from the entry by BFS.
        let mut seen = HashSet::new();
        let mut stack = vec![0usize];
        while let Some(n) = stack.pop() {
            if seen.insert(n) {
                stack.extend(subnet.servers[n].neighbours.iter().copied());
            }
        }
        assert_eq!(seen.len(), n);
        // Tree property: edges == nodes - 1 (undirected).
        let edges: usize = subnet.servers.iter().map(|s| s.neighbours.len()).sum::<usize>() / 2;
        assert_eq!(edges, n - 1);
    }

    #[test]
    fn scan_reveals_only_adjacent_servers() {
        let mut subnet = Subnet::seeded(Duration::from_secs(3600));
        let root_children: Vec<usize> = subnet.servers[0].neighbours.clone();
        assert!(!root_children.is_empty());
        let fresh = subnet.scan();
        assert_eq!(fresh, root_children);
        assert_eq!(subnet.discovered.len(), 1 + root_children.len());
        // Nothing else leaked: no server at depth 2+ discovered.
        for (i, s) in subnet.servers.iter().enumerate() {
            if depth(&subnet, i) >= 2 {
                assert!(!subnet.discovered.contains(&i), "{} leaked", s.name);
            }
        }
    }

    #[test]
    fn scan_twice_is_idempotent() {
        let mut subnet = Subnet::seeded(Duration::from_secs(3600));
        subnet.scan();
        let discovered = subnet.discovered.len();
        let fresh = subnet.scan();
        assert!(fresh.is_empty());
        assert_eq!(subnet.discovered.len(), discovered);
    }

    #[test]
    fn move_requires_discovered_and_adjacent() {
        let mut subnet = Subnet::seeded(Duration::from_secs(3600));
        // A server at depth 2 is neither discovered nor adjacent.
        let deep = (0..subnet.servers.len())
            .find(|&i| depth(&subnet, i) >= 2)
            .expect("a depth-2 server");
        assert!(!subnet.can_move_to(deep));
        assert!(!subnet.move_to(deep));
        assert_eq!(subnet.current, 0);
        subnet.scan();
        // A child of the entry is discovered and adjacent.
        let child = subnet.servers[0].neighbours[0];
        assert!(subnet.can_move_to(child));
        assert!(subnet.move_to(child));
        assert_eq!(subnet.current, child);
        // A discovered server on another branch is not adjacent.
        let other = subnet.servers[0]
            .neighbours
            .iter()
            .copied()
            .find(|&n| n != child);
        if let Some(other) = other {
            assert!(subnet.discovered.contains(&other));
            assert!(!subnet.can_move_to(other));
        }
    }

    #[test]
    fn scan_deeper_after_moving() {
        let mut subnet = Subnet::seeded(Duration::from_secs(3600));
        subnet.scan();
        let child = subnet.servers[0].neighbours[0];
        assert!(subnet.move_to(child));
        let fresh = subnet.scan();
        // The scan reveals exactly this server's children.
        let mut expected: Vec<usize> = subnet.servers[child]
            .neighbours
            .iter()
            .copied()
            .filter(|&n| n != 0)
            .collect();
        expected.sort();
        let mut got = fresh.clone();
        got.sort();
        assert_eq!(got, expected);
        for &n in &fresh {
            assert!(subnet.discovered.contains(&n));
        }
    }

    #[test]
    fn map_hides_undiscovered_servers() {
        let subnet = Subnet::seeded(Duration::from_secs(3600));
        let lines = subnet.map_lines();
        assert!(lines.iter().any(|l| l.contains("edge-gw")));
        assert!(lines[0].contains("(seed 42)"));
        // An undiscovered server's name appears nowhere on the map.
        let hidden = (0..subnet.servers.len())
            .find(|&i| !subnet.discovered.contains(&i))
            .expect("an undiscovered server");
        let name = subnet.servers[hidden].name.clone();
        assert!(!lines.iter().any(|l| l.contains(&name)), "{name} leaked");
    }

    #[test]
    fn map_grows_with_discovery_and_marks_current() {
        let mut subnet = Subnet::seeded(Duration::from_secs(3600));
        subnet.scan();
        let child = subnet.servers[0].neighbours[0];
        assert!(subnet.move_to(child));
        subnet.scan();
        let lines = subnet.map_lines();
        let text = lines.join("\n");
        let child_name = subnet.servers[child].name.clone();
        assert!(text.contains(&child_name));
        // Current server is marked ●.
        assert!(lines
            .iter()
            .any(|l| l.contains('●') && l.contains(&child_name)));
        // The entry gateway, discovered and not current, is ○.
        assert!(lines
            .iter()
            .any(|l| l.contains('○') && l.contains("edge-gw")));
    }

    #[test]
    fn find_by_name_is_case_insensitive() {
        let subnet = Subnet::seeded(Duration::from_secs(3600));
        let name = subnet.servers[1].name.clone();
        assert_eq!(subnet.find_by_name(&name.to_uppercase()), Some(1));
        assert_eq!(subnet.find_by_name("nope"), None);
    }

    // --- Slice 01.3: Trace, time window, locks, vaults ---

    #[test]
    fn trace_starts_at_zero_and_bands_read_right() {
        let mut subnet = Subnet::seeded(Duration::from_secs(3600));
        assert_eq!(subnet.trace, 0);
        assert_eq!(subnet.trace_band(), "quiet");
        subnet.add_trace(25);
        assert_eq!(subnet.trace_band(), "warm");
        subnet.add_trace(25);
        assert_eq!(subnet.trace_band(), "hot");
        subnet.add_trace(25);
        assert_eq!(subnet.trace_band(), "critical");
    }

    #[test]
    fn trace_saturates_at_100_and_collapses() {
        let mut subnet = Subnet::seeded(Duration::from_secs(3600));
        subnet.add_trace(99);
        assert!(!subnet.trace_collapsed());
        subnet.add_trace(50);
        assert_eq!(subnet.trace, 100);
        assert!(subnet.trace_collapsed());
        assert!(subnet.collapsed(Instant::now()));
    }

    #[test]
    fn time_window_collapses_when_it_runs_out() {
        let opened = Instant::now() - Duration::from_secs(3599);
        let subnet = Subnet::seeded_at(Duration::from_secs(3600), opened);
        let now = Instant::now();
        assert!(!subnet.time_collapsed(now));
        assert!(subnet.time_left(now).as_secs() <= 1);
        let past = Subnet::seeded_at(Duration::from_secs(3600), opened);
        assert!(past.time_collapsed(now + Duration::from_secs(2)));
        assert!(past.collapsed(now + Duration::from_secs(2)));
        assert_eq!(past.time_left(now + Duration::from_secs(2)), Duration::ZERO);
    }

    #[test]
    fn seeded_subnet_has_four_vaults_totalling_1200() {
        let subnet = Subnet::seeded(Duration::from_secs(3600));
        let vaults: Vec<_> = subnet
            .servers
            .iter()
            .filter_map(|s| s.vault.as_ref().map(|v| (v.stages_total, v.credits)))
            .collect();
        assert_eq!(vaults.len(), 4);
        let total: u64 = vaults.iter().map(|(_, c)| c).sum();
        assert_eq!(total, 1200);
        assert!(vaults.iter().any(|(s, _)| *s == 3));
        // No vault on the entry gateway.
        assert!(subnet.servers[0].vault.is_none());
    }

    #[test]
    fn breach_cracks_one_stage_at_a_time_and_opens_the_lock() {
        let mut subnet = Subnet::seeded(Duration::from_secs(3600));
        // edge-gw has no vault.
        assert_eq!(subnet.breach_current(), Breach::NoVault);
        let (vault_idx, stages, _) = first_vault(&subnet);
        walk_to(&mut subnet, vault_idx);
        for left in (1..stages).rev() {
            assert_eq!(subnet.breach_current(), Breach::Cracked(left));
        }
        assert_eq!(subnet.breach_current(), Breach::Opened);
        assert_eq!(subnet.breach_current(), Breach::AlreadyOpen);
    }

    #[test]
    fn drain_needs_an_open_lock_and_pays_once() {
        let mut subnet = Subnet::seeded(Duration::from_secs(3600));
        assert_eq!(subnet.drain_current(), Drain::NoVault);
        let (vault_idx, stages, credits) = first_vault(&subnet);
        walk_to(&mut subnet, vault_idx);
        assert_eq!(subnet.drain_current(), Drain::Locked(stages));
        for left in (1..stages).rev() {
            assert_eq!(subnet.breach_current(), Breach::Cracked(left));
            assert_eq!(subnet.drain_current(), Drain::Locked(left));
        }
        assert_eq!(subnet.breach_current(), Breach::Opened);
        assert_eq!(subnet.drain_current(), Drain::Drained(credits));
        assert_eq!(subnet.drain_current(), Drain::AlreadyDrained);
        assert_eq!(subnet.breach_current(), Breach::AlreadyDrained);
    }

    #[test]
    fn map_marks_vaults_and_shows_trace() {
        let subnet = Subnet::seeded(Duration::from_secs(3600));
        let lines = subnet.map_lines();
        assert!(lines[0].contains("trace 0% (quiet)"));
        // No vault discovered yet: no vault markers.
        assert!(!lines.iter().any(|l| l.contains('◆')));
        let mut subnet = Subnet::seeded(Duration::from_secs(3600));
        let (vault_idx, stages, _) = first_vault(&subnet);
        walk_to(&mut subnet, vault_idx);
        let name = subnet.servers[vault_idx].name.clone();
        let lines = subnet.map_lines();
        assert!(lines.iter().any(|l| {
            l.contains(&name)
                && l.contains('◆')
                && l.contains(&format!("lock 0/{stages}"))
        }));
    }

    // --- Slice 01.4: the optimal-clear bound ---

    #[test]
    fn optimal_clear_trace_matches_the_old_hand_built_route() {
        // The 01.3 tuning, replayed as a computation: a careful full
        // clear of the old 12-node subnet cost 92% Trace by play; the
        // optimal walk costs 88% (the test route took 17 moves where 13
        // suffice). The bound, not the exact number, is what matters.
        let subnet = Subnet::seeded(Duration::from_secs(3600));
        let cost = subnet.optimal_clear_trace();
        assert!(cost < 100, "default subnet clear costs {cost}%");
        assert!(cost >= 80, "default subnet clear too cheap at {cost}%");
    }
}
