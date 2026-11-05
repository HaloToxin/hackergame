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

use std::collections::HashSet;
use std::time::{Duration, Instant};

/// Trace at which the subnet collapses (issue #34).
pub const TRACE_MAX: u8 = 100;

/// One server in the subnet.
#[derive(Debug, Clone)]
pub struct Server {
    /// Short name, used by `cd` and shown on the map.
    pub name: &'static str,
    /// Address on the subnet.
    pub address: &'static str,
    /// One-line flavour, shown by `where`.
    pub blurb: &'static str,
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
    fn new(stages: u8, credits: u64) -> Self {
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
    pub name: &'static str,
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
    /// The seeded subnet for slice 01.2: a fixed 12-node tree. `window`
    /// is the real-time dive window (issue #31), set by the caller from
    /// the routing key's rarity tier.
    pub fn seeded(window: Duration) -> Self {
        Self::seeded_at(window, Instant::now())
    }

    /// Like [`Subnet::seeded`], but with an explicit open time — used by
    /// tests to place a dive anywhere in (or past) its window.
    pub fn seeded_at(window: Duration, opened_at: Instant) -> Self {
        let servers = vec![
            Server {
                name: "edge-gw",
                address: "10.13.0.1",
                blurb: "subnet gateway — the way in, and the way out",
                neighbours: vec![1, 2, 3],
                vault: None,
            },
            Server {
                name: "files-01",
                address: "10.13.0.2",
                blurb: "a file server, mostly old reports",
                neighbours: vec![0, 4, 5],
                vault: None,
            },
            Server {
                name: "db-01",
                address: "10.13.0.3",
                blurb: "a database frontend, humming along",
                neighbours: vec![0, 6, 7],
                vault: None,
            },
            Server {
                name: "web-01",
                address: "10.13.0.4",
                blurb: "a web server serving a forgotten intranet",
                neighbours: vec![0, 8, 11],
                vault: None,
            },
            Server {
                name: "archive-01",
                address: "10.13.0.5",
                blurb: "cold archive — slow, quiet, deep",
                neighbours: vec![1],
                vault: Some(Vault::new(2, 150)),
            },
            Server {
                name: "backup-01",
                address: "10.13.0.6",
                blurb: "nightly backups nobody ever restores",
                neighbours: vec![1],
                vault: None,
            },
            Server {
                name: "db-02",
                address: "10.13.0.7",
                blurb: "the real database, behind the frontend",
                neighbours: vec![2, 9],
                vault: Some(Vault::new(2, 300)),
            },
            Server {
                name: "cache-01",
                address: "10.13.0.8",
                blurb: "a cache layer, warm with recent queries",
                neighbours: vec![2],
                vault: None,
            },
            Server {
                name: "mail-01",
                address: "10.13.0.9",
                blurb: "internal mail — mostly automated alerts",
                neighbours: vec![3, 10],
                vault: None,
            },
            Server {
                name: "vault-01",
                address: "10.13.0.10",
                blurb: "a vault server, locked down tight",
                neighbours: vec![6],
                vault: Some(Vault::new(3, 500)),
            },
            Server {
                name: "crm-01",
                address: "10.13.0.11",
                blurb: "customer records, heavily audited",
                neighbours: vec![8],
                vault: Some(Vault::new(2, 250)),
            },
            Server {
                name: "proxy-01",
                address: "10.13.0.12",
                blurb: "an outbound proxy, watching everything leave",
                neighbours: vec![3],
                vault: None,
            },
        ];
        let mut discovered = HashSet::new();
        discovered.insert(0);
        Subnet {
            name: "darkfiber/edge-7",
            servers,
            discovered,
            current: 0,
            trace: 0,
            opened_at,
            window,
        }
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
            "subnet {} — {} discovered · trace {}% ({})",
            self.name,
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

    #[test]
    fn seeded_subnet_is_a_connected_tree() {
        let subnet = Subnet::seeded(Duration::from_secs(3600));
        assert_eq!(subnet.servers.len(), 12);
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
        assert_eq!(seen.len(), 12);
        // Tree property: edges == nodes - 1 (undirected).
        let edges: usize = subnet.servers.iter().map(|s| s.neighbours.len()).sum::<usize>() / 2;
        assert_eq!(edges, 11);
    }

    #[test]
    fn scan_reveals_only_adjacent_servers() {
        let mut subnet = Subnet::seeded(Duration::from_secs(3600));
        let fresh = subnet.scan();
        assert_eq!(fresh, vec![1, 2, 3]);
        assert_eq!(subnet.discovered.len(), 4);
        // Nothing else leaked: no deep node discovered.
        assert!(!subnet.discovered.contains(&9));
        assert!(!subnet.discovered.contains(&10));
    }

    #[test]
    fn scan_twice_is_idempotent() {
        let mut subnet = Subnet::seeded(Duration::from_secs(3600));
        subnet.scan();
        let fresh = subnet.scan();
        assert!(fresh.is_empty());
        assert_eq!(subnet.discovered.len(), 4);
    }

    #[test]
    fn move_requires_discovered_and_adjacent() {
        let mut subnet = Subnet::seeded(Duration::from_secs(3600));
        // db-02 (6) is neither discovered nor adjacent to the entry.
        assert!(!subnet.can_move_to(6));
        assert!(!subnet.move_to(6));
        assert_eq!(subnet.current, 0);
        subnet.scan();
        // files-01 (1) is discovered and adjacent.
        assert!(subnet.can_move_to(1));
        assert!(subnet.move_to(1));
        assert_eq!(subnet.current, 1);
        // db-01 (2) is discovered but not adjacent to files-01.
        assert!(!subnet.can_move_to(2));
    }

    #[test]
    fn scan_deeper_after_moving() {
        let mut subnet = Subnet::seeded(Duration::from_secs(3600));
        subnet.scan();
        assert!(subnet.move_to(2)); // db-01
        let fresh = subnet.scan();
        assert_eq!(fresh, vec![6, 7]);
        assert!(subnet.discovered.contains(&6));
    }

    #[test]
    fn map_hides_undiscovered_servers() {
        let subnet = Subnet::seeded(Duration::from_secs(3600));
        let lines = subnet.map_lines();
        assert!(lines.iter().any(|l| l.contains("edge-gw")));
        assert!(!lines.iter().any(|l| l.contains("vault-01")));
        assert!(!lines.iter().any(|l| l.contains("db-02")));
    }

    #[test]
    fn map_grows_with_discovery_and_marks_current() {
        let mut subnet = Subnet::seeded(Duration::from_secs(3600));
        subnet.scan();
        assert!(subnet.move_to(2));
        subnet.scan();
        let lines = subnet.map_lines();
        let text = lines.join("\n");
        assert!(text.contains("db-01"));
        assert!(text.contains("db-02"));
        assert!(text.contains("vault-01") == false);
        // Current server (db-01) is marked ●.
        assert!(lines.iter().any(|l| l.contains('●') && l.contains("db-01")));
        // Discovered, non-current servers are ○.
        assert!(lines.iter().any(|l| l.contains('○') && l.contains("files-01")));
    }

    #[test]
    fn find_by_name_is_case_insensitive() {
        let subnet = Subnet::seeded(Duration::from_secs(3600));
        assert_eq!(subnet.find_by_name("DB-01"), Some(2));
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
    fn seeded_subnet_has_four_vaults() {
        let subnet = Subnet::seeded(Duration::from_secs(3600));
        let vaults: Vec<_> = subnet
            .servers
            .iter()
            .filter_map(|s| s.vault.as_ref().map(|v| (s.name, v.stages_total, v.credits)))
            .collect();
        assert_eq!(vaults.len(), 4);
        assert!(vaults.contains(&("vault-01", 3, 500)));
        assert!(vaults.contains(&("db-02", 2, 300)));
        assert!(vaults.contains(&("crm-01", 2, 250)));
        assert!(vaults.contains(&("archive-01", 2, 150)));
    }

    #[test]
    fn breach_cracks_one_stage_at_a_time_and_opens_the_lock() {
        let mut subnet = Subnet::seeded(Duration::from_secs(3600));
        // edge-gw has no vault.
        assert_eq!(subnet.breach_current(), Breach::NoVault);
        // Move onto vault-01 (3 stages): edge-gw -> db-01 -> db-02 -> vault-01.
        subnet.scan();
        assert!(subnet.move_to(2));
        subnet.scan();
        assert!(subnet.move_to(6));
        subnet.scan();
        assert!(subnet.move_to(9));
        assert_eq!(subnet.breach_current(), Breach::Cracked(2));
        assert_eq!(subnet.breach_current(), Breach::Cracked(1));
        assert_eq!(subnet.breach_current(), Breach::Opened);
        assert_eq!(subnet.breach_current(), Breach::AlreadyOpen);
    }

    #[test]
    fn drain_needs_an_open_lock_and_pays_once() {
        let mut subnet = Subnet::seeded(Duration::from_secs(3600));
        assert_eq!(subnet.drain_current(), Drain::NoVault);
        subnet.scan();
        assert!(subnet.move_to(2));
        subnet.scan();
        assert!(subnet.move_to(6));
        subnet.scan();
        assert!(subnet.move_to(9));
        assert_eq!(subnet.drain_current(), Drain::Locked(3));
        assert_eq!(subnet.breach_current(), Breach::Cracked(2));
        assert_eq!(subnet.drain_current(), Drain::Locked(2));
        assert_eq!(subnet.breach_current(), Breach::Cracked(1));
        assert_eq!(subnet.breach_current(), Breach::Opened);
        assert_eq!(subnet.drain_current(), Drain::Drained(500));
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
        subnet.scan();
        assert!(subnet.move_to(2));
        subnet.scan();
        assert!(subnet.move_to(6));
        subnet.scan();
        assert!(subnet.move_to(9));
        let lines = subnet.map_lines();
        assert!(lines
            .iter()
            .any(|l| l.contains("vault-01") && l.contains("◆ vault — lock 0/3")));
    }
}
