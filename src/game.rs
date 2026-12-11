//! Dive session: routing keys, the open subnet, and where the player is.
//!
//! Slice 01.2 (issues #12, #24, #25, #278): the player starts at the
//! homelab holding one decrypted low-tier routing key. `dive` opens the
//! seeded subnet with it; `scan`, `cd`, `home`, `keys`, and `where` work
//! the dive from there.
//!
//! Slice 01.3 (issues #30–#36, #39, #95, #96, #274, #276): the dive has
//! stakes. Vaults behind multi-stage locks pay credits into a wallet;
//! every noisy action raises the subnet's global Trace Threshold, and the
//! subnet collapses at 100% Trace or when its real-time window (from the
//! routing key's rarity tier) runs out. A collapse keeps the wallet and
//! the key but loses the subnet. There is no plain countdown anywhere:
//! the time left is read from an uptime-style estimate (`uptime`).
//! Dive and wallet state are per-session for now: quitting returns the
//! player to the homelab with the starter key and an empty wallet.
//! Encrypted keys and decryption arrive in milestone 30.
//!
//! Slice 01.4 (issues #27, #199): every dive opens a freshly generated
//! subnet (see `crate::gen`). A dive with no seed gets one from the
//! clock, so every dive is different; `dive [key] [seed]` replays the
//! subnet that seed generates, and `seed` shows the current dive's seed.
//!
//! Slice 02.1 (issues #17, #18, #279): the homelab has a hardware rack
//! (see `crate::rack`). `shop` and `buy` work from anywhere — the shop
//! is in the terminal — and bought hardware goes to storage; `install`
//! and `uninstall` only work at the homelab, where the rack is.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::rack::{self, Rack};
use crate::subnet::{Breach, Drain, Subnet, TRACE_BREACH, TRACE_DRAIN, TRACE_MOVE, TRACE_SCAN};

/// The starter key: decrypted, low-tier, enough to open the seeded subnet.
pub const STARTER_KEY: &str = "DF-LOW-7F3A";

/// Dive window by routing-key rarity tier (issue #31: 1–3 hours). Only
/// low-tier keys exist so far; mid/high tiers arrive with key rarity
/// (milestone 30).
pub fn window_for_key(key: &str) -> Duration {
    if key.contains("HIGH") {
        Duration::from_secs(3 * 3600)
    } else if key.contains("MID") {
        Duration::from_secs(2 * 3600)
    } else {
        Duration::from_secs(3600)
    }
}

/// Tier name for a window, for the `uptime` readout.
fn tier_name(window: Duration) -> &'static str {
    if window >= Duration::from_secs(3 * 3600) {
        "high-tier"
    } else if window >= Duration::from_secs(2 * 3600) {
        "mid-tier"
    } else {
        "low-tier"
    }
}

/// "1h 5m" / "1h" / "12m" / "47s" — for uptime readouts.
fn fmt_span(d: Duration) -> String {
    let secs = d.as_secs();
    if secs >= 3600 {
        let mins = (secs % 3600) / 60;
        if mins == 0 {
            format!("{}h", secs / 3600)
        } else {
            format!("{}h {}m", secs / 3600, mins)
        }
    } else if secs >= 60 {
        format!("{}m", secs / 60)
    } else {
        format!("{}s", secs)
    }
}

/// "1h 5m" / "1h" / "25m" — for hour/minute estimates.
fn fmt_hm(mins: u64) -> String {
    if mins >= 60 {
        if mins.is_multiple_of(60) {
            format!("{}h", mins / 60)
        } else {
            format!("{}h {}m", mins / 60, mins % 60)
        }
    } else {
        format!("{}m", mins)
    }
}

/// Estimated time left, rounded down to the nearest 5 minutes (#274).
/// Deliberately an estimate, never a live countdown (#276).
fn fmt_estimate(left: Duration) -> String {
    if left.is_zero() {
        return "none — the window is up".to_string();
    }
    let mins = left.as_secs() / 60;
    if mins < 5 {
        return "under 5m".to_string();
    }
    let rounded = (mins / 5) * 5;
    format!("~{}", fmt_hm(rounded))
}

/// The player's session: what they hold and where they are.
#[derive(Debug)]
pub struct Game {
    /// Routing keys held (decrypted).
    pub keys: Vec<String>,
    /// Credits held in the wallet (issues #95/#96).
    pub credits: u64,
    /// The open subnet, if the player has dived. None means homelab.
    pub subnet: Option<Subnet>,
    /// A subnet the player jacked out of with `home`: discovery and
    /// position are kept, so `dive` returns to it instead of reopening.
    pub parked: Option<Subnet>,
    /// Fresh dives opened this session: mixed into the clock when a
    /// new seed is derived, so two dives never share a seed.
    pub dives: u64,
    /// The homelab hardware rack and storage (slice 02.1).
    pub rack: Rack,
}

/// A fresh seed for a new dive: the wall clock mixed with a
/// per-session counter, so every dive is different (#27) and two dives
/// in the same session never collide even if the clock hasn't visibly
/// moved.
fn fresh_seed(counter: u64) -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    crate::rng::fresh_seed(nanos, counter)
}

impl Game {
    pub fn new() -> Self {
        Game {
            keys: vec![STARTER_KEY.to_string()],
            credits: 0,
            subnet: None,
            parked: None,
            dives: 0,
            rack: Rack::starter(),
        }
    }

    /// True when the player is at the homelab (no subnet open).
    pub fn at_homelab(&self) -> bool {
        self.subnet.is_none()
    }

    /// Short name of where the player is: "homelab" or the current server.
    pub fn location_name(&self) -> String {
        match &self.subnet {
            Some(subnet) => subnet.current_server().name.to_string(),
            None => "homelab".to_string(),
        }
    }

    /// Shell prompt for the current location.
    pub fn prompt(&self) -> String {
        format!("hacker@{}:~$ ", self.location_name())
    }

    /// Open a subnet with a held routing key (issue #24, #25). With no
    /// argument the starter key is used; a named key must be one the
    /// player holds. `seed` replays a generated subnet (slice 01.4);
    /// without one, the dive gets a fresh seed from the clock, so every
    /// dive is different (#27). Returns the lines to print in the shell.
    pub fn dive(&mut self, key: Option<&str>, seed: Option<u64>) -> Vec<String> {
        if let Some(subnet) = &self.subnet {
            let at = self.location_name();
            return vec![format!(
                "already in subnet {} — you are at {at} (use 'home' to jack out)",
                subnet.name
            )];
        }
        let key = match key {
            Some(k) => {
                if !self.keys.iter().any(|held| held == k) {
                    return vec![format!("no such key: {k} (try 'keys')")];
                }
                k.to_string()
            }
            None => match self.keys.first() {
                Some(k) => k.clone(),
                None => {
                    return vec!["no routing key — nothing to dive with (try 'keys')".to_string()];
                }
            },
        };
        let now = Instant::now();
        // A parked subnet (jacked out of with `home`) is returned to as-is
        // — unless it collapsed while parked, in which case it is gone and
        // the key opens a fresh subnet instead. An explicit seed is the
        // one exception: it opens that subnet, abandoning the parked one.
        if let Some(parked) = self.parked.take() {
            if parked.collapsed(now) {
                let mut lines = self.collapse_lines(&parked, now);
                let fresh = seed.unwrap_or_else(|| fresh_seed(self.dives));
                lines.extend(self.open_fresh(&key, fresh));
                return lines;
            }
            if let Some(want) = seed {
                let mut lines = vec![format!(
                    "abandoned subnet {} — its discovery and undrained vaults are lost.",
                    parked.name
                )];
                lines.extend(self.open_fresh(&key, want));
                return lines;
            }
            let at = parked.current_server().name.to_string();
            let name = parked.name.to_string();
            self.subnet = Some(parked);
            return vec![format!(
                "key {key} accepted — returning to subnet {name} at {at}"
            )];
        }
        let seed = seed.unwrap_or_else(|| fresh_seed(self.dives));
        self.open_fresh(&key, seed)
    }

    /// Open a fresh generated subnet with `seed` and return the
    /// announcement lines. Counts as a dive for seed derivation.
    fn open_fresh(&mut self, key: &str, seed: u64) -> Vec<String> {
        self.dives += 1;
        let subnet = crate::gen::generate(seed, window_for_key(key));
        let name = subnet.name.clone();
        let entry = subnet.current_server().name.to_string();
        self.subnet = Some(subnet);
        vec![
            format!("key {key} accepted — opening subnet {name} (seed {seed})"),
            format!("jacked in at {entry}. 'scan' to look around, 'map' pane to see the subnet."),
        ]
    }

    /// Show the current dive's seed (slice 01.4), or how the next dive
    /// gets one. A seed replays its subnet exactly.
    pub fn seed_status(&self) -> Vec<String> {
        match &self.subnet {
            Some(subnet) => vec![format!(
                "subnet {} — seed {} ('dive <key> <seed>' replays it)",
                subnet.name, subnet.seed
            )],
            None => {
                if let Some(parked) = &self.parked {
                    vec![format!(
                        "no dive open — subnet {} (seed {}) is parked; 'dive' returns to it",
                        parked.name, parked.seed
                    )]
                } else {
                    vec!["no dive active — the next dive gets a fresh seed ('dive [key] [seed]' to pick one)".to_string()]
                }
            }
        }
    }

    /// Jack out to the homelab. The subnet is parked, not closed: `dive`
    /// returns to it with discovery and position intact.
    pub fn home(&mut self) -> Vec<String> {
        if self.at_homelab() {
            return vec!["already at the homelab".to_string()];
        }
        let subnet = self.subnet.take().unwrap();
        let name = subnet.name.to_string();
        self.parked = Some(subnet);
        vec![format!(
            "jacked out — back at the homelab. Subnet {name} is still open; 'dive' returns to it."
        )]
    }

    /// Scan from the current server, discovering adjacent servers (#28).
    /// Scanning is noisy: it raises Trace (#33).
    pub fn scan(&mut self) -> Vec<String> {
        let Some(subnet) = self.subnet.as_mut() else {
            return vec!["nothing to scan from the homelab — 'dive' first".to_string()];
        };
        let fresh = subnet.scan();
        subnet.add_trace(TRACE_SCAN);
        if fresh.is_empty() {
            vec![format!(
                "scan complete — nothing new adjacent (trace {}%)",
                subnet.trace
            )]
        } else {
            let mut lines = vec![format!(
                "scan complete — {} new {}:",
                fresh.len(),
                if fresh.len() == 1 { "server" } else { "servers" }
            )];
            for idx in fresh {
                let s = &subnet.servers[idx];
                lines.push(format!("  {} ({}) — {}", s.name, s.address, s.blurb));
            }
            lines
        }
    }

    /// Move to a discovered adjacent server (#25: moving through the dive).
    /// Moving is quiet but not silent: it raises Trace a little (#33).
    pub fn move_to(&mut self, name: &str) -> Vec<String> {
        let Some(subnet) = self.subnet.as_mut() else {
            return vec!["you are at the homelab — 'dive' first".to_string()];
        };
        let Some(idx) = subnet.find_by_name(name) else {
            return vec![format!("no such server: {name}")];
        };
        if !subnet.discovered.contains(&idx) {
            return vec![format!(
                "{name} is undiscovered — scan from an adjacent server first"
            )];
        }
        if !subnet.servers[subnet.current].neighbours.contains(&idx) {
            return vec![format!(
                "{name} is not adjacent to {} — move through a neighbouring server",
                subnet.current_server().name
            )];
        }
        subnet.move_to(idx);
        subnet.add_trace(TRACE_MOVE);
        let s = subnet.current_server();
        vec![format!("now at {} ({}) — {}", s.name, s.address, s.blurb)]
    }

    /// Crack one stage of the lock on the current server's vault (#36).
    pub fn breach(&mut self) -> Vec<String> {
        let Some(subnet) = self.subnet.as_mut() else {
            return vec!["you are at the homelab — 'dive' first".to_string()];
        };
        match subnet.breach_current() {
            Breach::NoVault => vec![format!(
                "no lock on {} — nothing to breach here",
                subnet.current_server().name
            )],
            Breach::AlreadyDrained => {
                vec!["this vault is already drained".to_string()]
            }
            Breach::AlreadyOpen => {
                vec!["the lock is already open — 'drain' to empty the vault".to_string()]
            }
            Breach::Cracked(left) => {
                subnet.add_trace(TRACE_BREACH);
                vec![format!(
                    "breach stage cracked — {left} stage{} left on this lock (trace {}%)",
                    if left == 1 { "" } else { "s" },
                    subnet.trace
                )]
            }
            Breach::Opened => {
                subnet.add_trace(TRACE_BREACH);
                // Don't invite a drain the collapse is about to take away.
                if subnet.trace_collapsed() {
                    vec![format!(
                        "lock open — but that breach tripped every alarm (trace {}%)",
                        subnet.trace
                    )]
                } else {
                    vec![format!(
                        "lock open — the vault can be drained now (trace {}%)",
                        subnet.trace
                    )]
                }
            }
        }
    }

    /// Drain the vault on the current server into the wallet (#39).
    pub fn drain(&mut self) -> Vec<String> {
        let Some(subnet) = self.subnet.as_mut() else {
            return vec!["you are at the homelab — 'dive' first".to_string()];
        };
        match subnet.drain_current() {
            Drain::NoVault => vec!["no vault on this server".to_string()],
            Drain::Locked(left) => vec![format!(
                "the vault is still locked — {left} stage{} left (try 'breach')",
                if left == 1 { "" } else { "s" }
            )],
            Drain::AlreadyDrained => {
                vec!["this vault is already drained".to_string()]
            }
            Drain::Drained(amount) => {
                subnet.add_trace(TRACE_DRAIN);
                self.credits += amount;
                vec![format!(
                    "drained {amount} credits into your wallet (balance: {} cr, trace {}%)",
                    self.credits, subnet.trace
                )]
            }
        }
    }

    /// Show the current server's vault and lock state (#36, #39).
    pub fn vault_status(&self) -> Vec<String> {
        let Some(subnet) = &self.subnet else {
            return vec!["you are at the homelab — 'dive' first".to_string()];
        };
        let s = subnet.current_server();
        match &s.vault {
            None => vec![format!("no vault on {} — nothing locked here", s.name)],
            Some(v) if v.drained => vec![format!(
                "vault on {} — drained ({} cr taken)",
                s.name, v.credits
            )],
            Some(v) if v.is_open() => vec![format!(
                "vault on {} — lock open, {} credits inside ('drain' to take them)",
                s.name, v.credits
            )],
            Some(v) => vec![format!(
                "vault on {} — lock {}/{} stages cracked ('breach' to crack the next)",
                s.name, v.stages_cracked, v.stages_total
            )],
        }
    }

    /// Show the subnet's global Trace Threshold (#32).
    pub fn trace_status(&self) -> Vec<String> {
        let Some(subnet) = self.subnet.as_ref().or(self.parked.as_ref()) else {
            return vec!["no dive active — 'dive' to open a subnet".to_string()];
        };
        let advice = match subnet.trace {
            0..=24 => "the grid hasn't noticed you",
            25..=49 => "keep it quiet",
            50..=74 => "the grid is watching — loud moves will end this dive",
            _ => "one more loud move could collapse the subnet",
        };
        vec![format!(
            "trace {}% ({}) — {advice}",
            subnet.trace,
            subnet.trace_band()
        )]
    }

    /// Show the wallet balance (#96).
    pub fn balance(&self) -> Vec<String> {
        vec![format!("wallet: {} credits", self.credits)]
    }

    /// Uptime-style estimate of the time left in the dive (#274, as
    /// rewritten by #276): an estimate, never a plain countdown.
    pub fn uptime(&self, now: Instant) -> Vec<String> {
        let Some(subnet) = self.subnet.as_ref().or(self.parked.as_ref()) else {
            return vec!["no dive active — 'dive' to open a subnet".to_string()];
        };
        vec![
            format!("subnet {} up {}", subnet.name, fmt_span(subnet.elapsed(now))),
            format!(
                "trace {}% ({}) · window ~{} ({} key)",
                subnet.trace,
                subnet.trace_band(),
                fmt_span(subnet.window),
                tier_name(subnet.window)
            ),
            format!(
                "est. remaining {} — an estimate, not a countdown",
                fmt_estimate(subnet.time_left(now))
            ),
        ]
    }

    /// List the routing keys held (#278).
    pub fn keys_list(&self) -> Vec<String> {
        if self.keys.is_empty() {
            vec!["no routing keys held".to_string()]
        } else {
            let mut lines = vec!["routing keys held:".to_string()];
            for k in &self.keys {
                lines.push(format!("  {k} (decrypted, low-tier)"));
            }
            lines
        }
    }

    /// Where the player is, with a line about the current server (#12).
    pub fn where_am_i(&self) -> Vec<String> {
        match &self.subnet {
            Some(subnet) => {
                let s = subnet.current_server();
                vec![
                    format!(
                        "in subnet {} (seed {}) — at {} ({})",
                        subnet.name, subnet.seed, s.name, s.address
                    ),
                    format!("  {}", s.blurb),
                    format!(
                        "  {} of {} servers discovered · trace {}% ({})",
                        subnet.discovered.len(),
                        subnet.servers.len(),
                        subnet.trace,
                        subnet.trace_band()
                    ),
                    format!("  wallet: {} credits", self.credits),
                ]
            }
            None => {
                let mut lines = if self.parked.is_some() {
                    vec!["at the homelab — your starting node. A subnet is still open; 'dive' returns to it.".to_string()]
                } else {
                    vec!["at the homelab — your starting node. 'dive' to open a subnet.".to_string()]
                };
                lines.push(format!("  wallet: {} credits", self.credits));
                lines
            }
        }
    }

    // --- Rack and shop (slice 02.1: issues #17, #18, #279) ---

    /// Show the rack, its totals, and storage (#17).
    pub fn rack_status(&self) -> Vec<String> {
        self.rack.status_lines()
    }

    /// List the hardware for sale (#279).
    pub fn shop(&self) -> Vec<String> {
        rack::shop_lines(self.credits)
    }

    /// Buy hardware with credits (#279). Works anywhere: the shop is in
    /// the terminal. The item goes to storage, ready to install.
    pub fn buy(&mut self, id: &str) -> Vec<String> {
        let Some(item) = rack::find(id).filter(|i| i.in_shop()) else {
            return vec![format!("the shop doesn't sell {id} — 'shop' lists what it does")];
        };
        if self.credits < item.price {
            return vec![format!(
                "{} costs {} credits — you have {}",
                item.id,
                rack::fmt_credits(item.price),
                rack::fmt_credits(self.credits)
            )];
        }
        self.credits -= item.price;
        self.rack.storage.push(item);
        vec![format!(
            "bought {} ({}) for {} credits — it's in storage; 'install {}' at the homelab. wallet: {} credits",
            item.name,
            item.id,
            rack::fmt_credits(item.price),
            item.id,
            rack::fmt_credits(self.credits)
        )]
    }

    /// Install hardware from storage into a rack slot (#18). Homelab only.
    pub fn install(&mut self, id: &str, slot: Option<usize>) -> Vec<String> {
        if !self.at_homelab() {
            return vec!["the rack is at the homelab — 'home' first".to_string()];
        }
        vec![self.rack.install(id, slot).unwrap_or_else(|e| e)]
    }

    /// Pull hardware from a rack slot back into storage. Homelab only.
    pub fn uninstall(&mut self, slot: usize) -> Vec<String> {
        if !self.at_homelab() {
            return vec!["the rack is at the homelab — 'home' first".to_string()];
        }
        vec![self.rack.uninstall(slot).unwrap_or_else(|e| e)]
    }

    // --- Collapse (issues #31, #34, #35) ---

    /// Lines announcing a collapse. Kept (#35): the wallet credits and
    /// the routing key. Lost: the subnet — discovery, position, lock
    /// progress, undrained vaults.
    fn collapse_lines(&self, subnet: &Subnet, now: Instant) -> Vec<String> {
        let reason = if subnet.trace_collapsed() {
            "Trace hit 100%".to_string()
        } else if subnet.time_collapsed(now) {
            "its time window ran out".to_string()
        } else {
            "unknown causes".to_string()
        };
        vec![
            format!("COLLAPSE — subnet {} is gone: {reason}.", subnet.name),
            format!(
                "kept: {} credits in your wallet, your routing key. lost: the subnet — discovery, lock progress, undrained vaults.",
                self.credits
            ),
        ]
    }

    /// Check both the open and the parked subnet for collapse at `now`.
    /// A collapsed subnet is dropped, never parked: the next `dive`
    /// opens a fresh one. Returns the announcement lines, if any.
    /// The app calls this after every command (the client is
    /// event-driven, so a collapse lands the moment the player acts).
    pub fn tick(&mut self, now: Instant) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(subnet) = &self.subnet {
            if subnet.collapsed(now) {
                let subnet = self.subnet.take().unwrap();
                lines.extend(self.collapse_lines(&subnet, now));
            }
        }
        if let Some(parked) = &self.parked {
            if parked.collapsed(now) {
                let parked = self.parked.take().unwrap();
                lines.extend(self.collapse_lines(&parked, now));
            }
        }
        lines
    }

    /// Test helper: shift both subnets' open times back by `d`, so a
    /// dive can be placed past its window without waiting real time.
    #[cfg(test)]
    fn age_subnets(&mut self, d: Duration) {
        if let Some(s) = self.subnet.as_mut() {
            s.opened_at -= d;
        }
        if let Some(s) = self.parked.as_mut() {
            s.opened_at -= d;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subnet::{TRACE_MAX, TRACE_MOVE, TRACE_SCAN};
    use std::collections::HashMap;


    #[test]
    fn new_game_starts_at_homelab_with_starter_key() {
        let game = Game::new();
        assert!(game.at_homelab());
        assert_eq!(game.keys, vec![STARTER_KEY.to_string()]);
        assert_eq!(game.credits, 0);
        assert_eq!(game.location_name(), "homelab");
        assert_eq!(game.prompt(), "hacker@homelab:~$ ");
    }

    #[test]
    fn dive_without_a_key_fails() {
        let mut game = Game::new();
        game.keys.clear();
        let lines = game.dive(None, None);
        assert!(game.subnet.is_none());
        assert!(lines.iter().any(|l| l.contains("no routing key")));
    }

    #[test]
    fn dive_with_the_starter_key_opens_the_subnet() {
        let mut game = Game::new();
        let lines = game.dive(None, None);
        assert!(game.subnet.is_some());
        assert!(!game.at_homelab());
        assert_eq!(game.location_name(), "edge-gw");
        assert_eq!(game.prompt(), "hacker@edge-gw:~$ ");
        assert!(lines.iter().any(|l| l.contains("accepted")));
    }

    #[test]
    fn dive_with_an_unknown_key_fails() {
        let mut game = Game::new();
        let lines = game.dive(Some("DF-LOW-DEAD"), None);
        assert!(game.subnet.is_none());
        assert!(lines.iter().any(|l| l.contains("no such key")));
    }

    #[test]
    fn dive_twice_reports_already_inside() {
        let mut game = Game::new();
        game.dive(None, None);
        let lines = game.dive(None, None);
        assert!(lines.iter().any(|l| l.contains("already in subnet")));
    }

    #[test]
    fn scan_at_homelab_fails() {
        let mut game = Game::new();
        let lines = game.scan();
        assert!(lines.iter().any(|l| l.contains("homelab")));
    }

    #[test]
    fn scan_after_dive_discovers_neighbours() {
        let mut game = Game::new();
        game.dive(None, None);
        let root_degree = game.subnet.as_ref().unwrap().servers[0].neighbours.len();
        let lines = game.scan();
        assert!(lines
            .iter()
            .any(|l| l.contains(&format!("{root_degree} new server"))));
        assert_eq!(
            game.subnet.as_ref().unwrap().discovered.len(),
            1 + root_degree
        );
    }

    #[test]
    fn move_to_undiscovered_server_fails() {
        let mut game = Game::new();
        game.dive(None, None);
        // A vault server sits deep in the tree: undiscovered from the entry.
        let (vault_name, _, _) = first_vault(&game);
        let lines = game.move_to(&vault_name);
        assert!(lines.iter().any(|l| l.contains("undiscovered")));
        assert_eq!(game.location_name(), "edge-gw");
    }

    #[test]
    fn move_to_adjacent_server_works() {
        let mut game = Game::new();
        game.dive(None, None);
        game.scan();
        let child = game.subnet.as_ref().unwrap().servers[0].neighbours[0];
        let name = game.subnet.as_ref().unwrap().servers[child].name.clone();
        let lines = game.move_to(&name);
        assert_eq!(game.location_name(), name);
        assert!(lines.iter().any(|l| l.contains(&format!("now at {name}"))));
    }

    #[test]
    fn where_reports_location_and_discovery() {
        let mut game = Game::new();
        assert!(game.where_am_i().iter().any(|l| l.contains("homelab")));
        game.dive(None, None);
        game.scan();
        let subnet = game.subnet.as_ref().unwrap();
        let expect = format!(
            "{} of {} servers discovered",
            subnet.discovered.len(),
            subnet.servers.len()
        );
        let lines = game.where_am_i();
        assert!(lines.iter().any(|l| l.contains(&expect)));
        assert!(lines.iter().any(|l| l.contains("(seed ")));
    }

    #[test]
    fn home_parks_the_subnet_and_dive_returns_to_it() {
        let mut game = Game::new();
        game.dive(None, None);
        game.scan();
        let child = game.subnet.as_ref().unwrap().servers[0].neighbours[0];
        let name = game.subnet.as_ref().unwrap().servers[child].name.clone();
        assert!(game
            .move_to(&name)
            .iter()
            .any(|l| l.contains(&format!("now at {name}"))));
        game.home();
        assert!(game.at_homelab());
        assert!(game.where_am_i().iter().any(|l| l.contains("still open")));
        game.dive(None, None);
        // Discovery and position survived the round trip.
        assert_eq!(game.location_name(), name);
        let subnet = game.subnet.as_ref().unwrap();
        let expect = format!(
            "{} of {} servers discovered",
            subnet.discovered.len(),
            subnet.servers.len()
        );
        assert!(game.where_am_i().iter().any(|l| l.contains(&expect)));
    }

    #[test]
    fn keys_list_shows_the_starter_key() {
        let game = Game::new();
        let lines = game.keys_list();
        assert!(lines.iter().any(|l| l.contains(STARTER_KEY)));
        assert!(lines.iter().any(|l| l.contains("decrypted, low-tier")));
    }

    /// BFS route (server names) from the player's current server to
    /// `target`, over the full subnet graph.
    fn route_to(game: &Game, target: &str) -> Vec<String> {
        let subnet = game.subnet.as_ref().unwrap();
        let target_idx = subnet.find_by_name(target).expect("target exists");
        let start = subnet.current;
        let mut prev: HashMap<usize, usize> = HashMap::new();
        let mut queue = std::collections::VecDeque::new();
        prev.insert(start, start);
        queue.push_back(start);
        while let Some(n) = queue.pop_front() {
            if n == target_idx {
                break;
            }
            for &nb in &subnet.servers[n].neighbours {
                if let std::collections::hash_map::Entry::Vacant(e) = prev.entry(nb) {
                    e.insert(n);
                    queue.push_back(nb);
                }
            }
        }
        let mut path = vec![target_idx];
        let mut n = target_idx;
        while n != start {
            n = prev[&n];
            path.push(n);
        }
        path.reverse();
        path.into_iter()
            .skip(1)
            .map(|i| subnet.servers[i].name.clone())
            .collect()
    }

    /// Walk a route the way a player would: scan only where the next
    /// hop is still undiscovered, then move.
    fn walk_route(game: &mut Game, route: &[String]) {
        for next in route {
            let idx = game.subnet.as_ref().unwrap().find_by_name(next).unwrap();
            if !game.subnet.as_ref().unwrap().discovered.contains(&idx) {
                game.scan();
            }
            let out = game.move_to(next);
            assert!(
                out.iter().any(|l| l.contains("now at")),
                "walk failed at {next}: {out:?}"
            );
        }
    }

    /// First vault on the subnet: (name, stages, credits).
    fn first_vault(game: &Game) -> (String, u8, u64) {
        game.subnet
            .as_ref()
            .unwrap()
            .servers
            .iter()
            .find_map(|s| s.vault.as_ref().map(|v| (s.name.clone(), v.stages_total, v.credits)))
            .expect("a vault server")
    }

    // --- Slice 01.3: locks, Trace, collapse, vault, wallet ---

    #[test]
    fn window_for_key_depends_on_rarity_tier() {
        assert_eq!(window_for_key("DF-LOW-7F3A"), Duration::from_secs(3600));
        assert_eq!(window_for_key("DF-MID-1234"), Duration::from_secs(2 * 3600));
        assert_eq!(window_for_key("DF-HIGH-ABCD"), Duration::from_secs(3 * 3600));
        // Unknown keys default to the low-tier window.
        assert_eq!(window_for_key("DF-???-0000"), Duration::from_secs(3600));
    }

    #[test]
    fn scan_and_move_raise_trace() {
        let mut game = Game::new();
        game.dive(None, None);
        assert_eq!(game.subnet.as_ref().unwrap().trace, 0);
        game.scan();
        assert_eq!(game.subnet.as_ref().unwrap().trace, TRACE_SCAN);
        let child = game.subnet.as_ref().unwrap().servers[0].neighbours[0];
        let name = game.subnet.as_ref().unwrap().servers[child].name.clone();
        game.move_to(&name);
        assert_eq!(
            game.subnet.as_ref().unwrap().trace,
            TRACE_SCAN + TRACE_MOVE
        );
    }

    #[test]
    fn a_breach_that_hits_full_trace_does_not_invite_a_drain() {
        let mut game = Game::new();
        game.dive(None, Some(42));
        let subnet = game.subnet.as_mut().unwrap();
        let vault = subnet.servers.iter().position(|s| s.vault.is_some()).unwrap();
        subnet.current = vault;
        let v = subnet.servers[vault].vault.as_mut().unwrap();
        v.stages_cracked = v.stages_total - 1;
        subnet.trace = TRACE_MAX - TRACE_BREACH;
        let out = game.breach();
        assert!(out[0].contains("tripped every alarm"), "{out:?}");
        assert!(!out[0].contains("drained now"));
        assert!(!game.tick(Instant::now()).is_empty(), "the subnet collapses");
    }

    #[test]
    fn breach_and_drain_a_vault_pay_the_wallet() {
        let mut game = Game::new();
        game.dive(None, None);
        // No vault on the entry gateway.
        assert!(game.breach().iter().any(|l| l.contains("no lock")));
        assert!(game.drain().iter().any(|l| l.contains("no vault")));
        let (name, stages, credits) = first_vault(&game);
        let route = route_to(&game, &name);
        walk_route(&mut game, &route);
        assert!(game
            .vault_status()
            .iter()
            .any(|l| l.contains(&format!("lock 0/{stages}"))));
        assert!(game.drain().iter().any(|l| l.contains("still locked")));
        for left in (1..stages).rev() {
            assert!(game
                .breach()
                .iter()
                .any(|l| l.contains(&format!("{left} stage"))));
        }
        assert!(game.breach().iter().any(|l| l.contains("lock open")));
        assert!(game.breach().iter().any(|l| l.contains("already open")));
        let lines = game.drain();
        assert!(lines
            .iter()
            .any(|l| l.contains(&format!("drained {credits} credits"))));
        assert_eq!(game.credits, credits);
        assert!(game
            .balance()
            .iter()
            .any(|l| l.contains(&format!("{credits} credits"))));
        assert!(game.drain().iter().any(|l| l.contains("already drained")));
    }

    #[test]
    fn trace_collapse_ends_the_dive_but_keeps_the_wallet() {
        let mut game = Game::new();
        game.dive(None, None);
        // Drain one vault first so there is something to keep.
        let (name, stages, credits) = first_vault(&game);
        let route = route_to(&game, &name);
        walk_route(&mut game, &route);
        for _ in 0..stages {
            game.breach();
        }
        game.drain();
        assert_eq!(game.credits, credits);
        // Scan-spam the rest of the way to 100% Trace.
        for _ in 0..30 {
            if game.subnet.is_none() {
                break;
            }
            game.scan();
            if game.subnet.as_ref().unwrap().trace >= TRACE_MAX {
                break;
            }
        }
        let lines = game.tick(Instant::now());
        assert!(game.subnet.is_none());
        assert!(game.parked.is_none());
        assert_eq!(game.credits, credits);
        assert!(lines.iter().any(|l| l.contains("COLLAPSE")));
        assert!(lines.iter().any(|l| l.contains("Trace hit 100%")));
        assert!(lines
            .iter()
            .any(|l| l.contains(&format!("kept: {credits} credits"))));
        // A fresh dive opens a new subnet with fresh vaults.
        game.dive(None, None);
        assert!(game.subnet.is_some());
        assert_eq!(game.subnet.as_ref().unwrap().trace, 0);
    }

    #[test]
    fn time_collapse_ends_a_parked_dive() {
        let mut game = Game::new();
        game.dive(None, None);
        game.scan();
        game.home();
        assert!(game.parked.is_some());
        // Jump past the window: the parked subnet collapses on tick.
        let later = Instant::now() + Duration::from_secs(3601);
        let lines = game.tick(later);
        assert!(game.parked.is_none());
        assert!(lines.iter().any(|l| l.contains("COLLAPSE")));
        assert!(lines.iter().any(|l| l.contains("time window ran out")));
    }

    #[test]
    fn dive_into_a_collapsed_parked_subnet_opens_a_fresh_one() {
        let mut game = Game::new();
        game.dive(None, None);
        game.home();
        assert!(game.parked.is_some());
        // Age the parked subnet past its window without ticking: the
        // collapse is discovered by `dive` itself.
        game.age_subnets(Duration::from_secs(3601));
        let lines = game.dive(None, None);
        assert!(lines.iter().any(|l| l.contains("COLLAPSE")));
        assert!(lines.iter().any(|l| l.contains("opening subnet")));
        assert!(game.subnet.is_some());
        assert_eq!(game.subnet.as_ref().unwrap().trace, 0);
    }

    #[test]
    fn uptime_estimates_time_left_without_a_countdown() {
        let mut game = Game::new();
        game.dive(None, None);
        let lines = game.uptime(Instant::now());
        let text = lines.join("\n");
        assert!(text.contains("up 0s") || text.contains("up 1s"));
        assert!(text.contains("trace 0% (quiet)"));
        assert!(text.contains("window ~1h (low-tier key)"));
        assert!(text.contains("an estimate, not a countdown"));
        // A fresh dive shows ~55m: the estimate rounds down to 5 minutes,
        // so the few seconds already elapsed cost the top bucket.
        assert!(text.contains("est. remaining ~55m"));
        // Halfway through the window the estimate rounds down to 5 minutes.
        let half = Instant::now() + Duration::from_secs(31 * 60);
        let lines = game.uptime(half);
        assert!(lines.iter().any(|l| l.contains("est. remaining ~25m")));
        // No dive at all: plain message.
        let game = Game::new();
        assert!(game
            .uptime(Instant::now())
            .iter()
            .any(|l| l.contains("no dive active")));
    }

    #[test]
    fn trace_status_reads_the_threshold() {
        let mut game = Game::new();
        assert!(game
            .trace_status()
            .iter()
            .any(|l| l.contains("no dive active")));
        game.dive(None, None);
        assert!(game
            .trace_status()
            .iter()
            .any(|l| l.contains("trace 0% (quiet)")));
        game.scan();
        assert!(game
            .trace_status()
            .iter()
            .any(|l| l.contains("trace 4% (quiet)")));
    }

    #[test]
    fn full_clear_of_all_four_vaults_stays_under_100_trace() {
        let mut game = Game::new();
        game.dive(None, None);
        // Visit every vault in nearest-first order, walking the
        // shortest route each time and scanning only where the next hop
        // is still undiscovered — optimal play.
        loop {
            let next = game
                .subnet
                .as_ref()
                .unwrap()
                .servers
                .iter()
                .filter(|s| matches!(&s.vault, Some(v) if !v.drained))
                .map(|s| s.name.clone())
                .min_by_key(|name| route_to(&game, name).len());
            let Some(name) = next else { break };
            let route = route_to(&game, &name);
            walk_route(&mut game, &route);
            let stages = game
                .subnet
                .as_ref()
                .unwrap()
                .servers
                .iter()
                .find_map(|s| {
                    if s.name == name {
                        s.vault.as_ref().map(|v| v.stages_total)
                    } else {
                        None
                    }
                })
                .expect("vault stages");
            for _ in 0..stages {
                game.breach();
            }
            game.drain();
        }
        assert_eq!(game.credits, 1200);
        let trace = game.subnet.as_ref().unwrap().trace;
        assert!(trace < TRACE_MAX, "full clear hit {trace}% trace");
    }

    // --- Slice 01.4: seeds ---

    #[test]
    fn dive_with_a_seed_replays_the_same_subnet() {
        let mut a = Game::new();
        a.dive(None, Some(42));
        let names_a: Vec<_> = a
            .subnet
            .as_ref()
            .unwrap()
            .servers
            .iter()
            .map(|s| s.name.clone())
            .collect();
        let mut b = Game::new();
        b.dive(None, Some(42));
        let names_b: Vec<_> = b
            .subnet
            .as_ref()
            .unwrap()
            .servers
            .iter()
            .map(|s| s.name.clone())
            .collect();
        assert_eq!(names_a, names_b);
        let mut c = Game::new();
        c.dive(None, Some(43));
        let names_c: Vec<_> = c
            .subnet
            .as_ref()
            .unwrap()
            .servers
            .iter()
            .map(|s| s.name.clone())
            .collect();
        assert_ne!(names_a, names_c);
    }

    #[test]
    fn seed_status_reports_the_current_seed() {
        let mut game = Game::new();
        assert!(game
            .seed_status()
            .iter()
            .any(|l| l.contains("no dive active")));
        game.dive(None, Some(42));
        let lines = game.seed_status();
        assert!(lines.iter().any(|l| l.contains("seed 42")));
        assert!(lines.iter().any(|l| l.contains("replays it")));
    }


    // --- Slice 02.1: rack and shop ---

    #[test]
    fn buy_spends_credits_and_fills_storage() {
        let mut game = Game::new();
        game.credits = 1_200;
        let out = game.buy("blade-r2");
        assert!(out[0].starts_with("bought Refurb blade"), "{out:?}");
        assert_eq!(game.credits, 800);
        assert_eq!(game.rack.storage[0].id, "blade-r2");
    }

    #[test]
    fn buy_refuses_without_enough_credits() {
        let mut game = Game::new();
        game.credits = 399;
        let out = game.buy("blade-r2");
        assert!(out[0].contains("costs 400 credits — you have 399"), "{out:?}");
        assert_eq!(game.credits, 399);
        assert!(game.rack.storage.is_empty());
    }

    #[test]
    fn buy_refuses_starter_and_unknown_hardware() {
        let mut game = Game::new();
        game.credits = 10_000;
        assert!(game.buy("blade-j1")[0].contains("doesn't sell"));
        assert!(game.buy("toaster")[0].contains("doesn't sell"));
        assert_eq!(game.credits, 10_000);
    }

    #[test]
    fn buy_works_mid_dive_but_install_waits_for_the_homelab() {
        let mut game = Game::new();
        game.credits = 400;
        game.dive(None, Some(42));
        assert!(game.buy("blade-r2")[0].starts_with("bought"));
        assert!(game.install("blade-r2", None)[0].contains("'home' first"));
        assert!(game.uninstall(2)[0].contains("'home' first"));
        game.home();
        assert!(game.install("blade-r2", None)[0].starts_with("installed"));
        assert_eq!(game.rack.totals().compute, 3);
    }

}
