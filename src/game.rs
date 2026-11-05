//! Dive session: routing keys, the open subnet, and where the player is.
//!
//! Slice 01.2 (issues #12, #24, #25, #278): the player starts at the
//! homelab holding one decrypted low-tier routing key. `dive` opens the
//! seeded subnet with it; `scan`, `cd`, `home`, `keys`, and `where` work
//! the dive from there. No locks, Trace, vaults, wallet, or scripting
//! here — those are slices 01.3/01.5/01.6. Dive state is per-session for
//! now: quitting returns the player to the homelab with the starter key.
//! Encrypted keys and decryption arrive in milestone 30.

use crate::subnet::Subnet;

/// The starter key: decrypted, low-tier, enough to open the seeded subnet.
pub const STARTER_KEY: &str = "DF-LOW-7F3A";

/// The player's session: what they hold and where they are.
#[derive(Debug)]
pub struct Game {
    /// Routing keys held (decrypted).
    pub keys: Vec<String>,
    /// The open subnet, if the player has dived. None means homelab.
    pub subnet: Option<Subnet>,
    /// A subnet the player jacked out of with `home`: discovery and
    /// position are kept, so `dive` returns to it instead of reopening.
    pub parked: Option<Subnet>,
}

impl Game {
    pub fn new() -> Self {
        Game {
            keys: vec![STARTER_KEY.to_string()],
            subnet: None,
            parked: None,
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

    /// Open the seeded subnet with a held routing key (issue #24, #25).
    /// With no argument the starter key is used; a named key must be one
    /// the player holds. Returns the lines to print in the shell.
    pub fn dive(&mut self, key: Option<&str>) -> Vec<String> {
        if self.subnet.is_some() {
            let at = self.location_name();
            return vec![format!(
                "already in subnet {} — you are at {at} (use 'home' to jack out)",
                self.subnet.as_ref().unwrap().name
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
        // A parked subnet (jacked out of with `home`) is returned to as-is;
        // otherwise the key opens a fresh seeded subnet.
        if let Some(subnet) = self.parked.take() {
            let at = subnet.current_server().name.to_string();
            let name = subnet.name.to_string();
            self.subnet = Some(subnet);
            return vec![format!(
                "key {key} accepted — returning to subnet {name} at {at}"
            )];
        }
        let subnet = Subnet::seeded();
        let name = subnet.name.to_string();
        let entry = subnet.current_server().name.to_string();
        self.subnet = Some(subnet);
        vec![
            format!("key {key} accepted — opening subnet {name}"),
            format!("jacked in at {entry}. 'scan' to look around, 'map' pane to see the subnet."),
        ]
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
    pub fn scan(&mut self) -> Vec<String> {
        let Some(subnet) = self.subnet.as_mut() else {
            return vec!["nothing to scan from the homelab — 'dive' first".to_string()];
        };
        let fresh = subnet.scan();
        if fresh.is_empty() {
            vec!["scan complete — nothing new adjacent".to_string()]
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
        let s = subnet.current_server();
        vec![format!("now at {} ({}) — {}", s.name, s.address, s.blurb)]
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
                    format!("in subnet {} — at {} ({})", subnet.name, s.name, s.address),
                    format!("  {}", s.blurb),
                    format!("  {} of {} servers discovered", subnet.discovered.len(), subnet.servers.len()),
                ]
            }
            None => {
                if self.parked.is_some() {
                    vec!["at the homelab — your starting node. A subnet is still open; 'dive' returns to it.".to_string()]
                } else {
                    vec!["at the homelab — your starting node. 'dive' to open a subnet.".to_string()]
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_game_starts_at_homelab_with_starter_key() {
        let game = Game::new();
        assert!(game.at_homelab());
        assert_eq!(game.keys, vec![STARTER_KEY.to_string()]);
        assert_eq!(game.location_name(), "homelab");
        assert_eq!(game.prompt(), "hacker@homelab:~$ ");
    }

    #[test]
    fn dive_without_a_key_fails() {
        let mut game = Game::new();
        game.keys.clear();
        let lines = game.dive(None);
        assert!(game.subnet.is_none());
        assert!(lines.iter().any(|l| l.contains("no routing key")));
    }

    #[test]
    fn dive_with_the_starter_key_opens_the_subnet() {
        let mut game = Game::new();
        let lines = game.dive(None);
        assert!(game.subnet.is_some());
        assert!(!game.at_homelab());
        assert_eq!(game.location_name(), "edge-gw");
        assert_eq!(game.prompt(), "hacker@edge-gw:~$ ");
        assert!(lines.iter().any(|l| l.contains("accepted")));
    }

    #[test]
    fn dive_with_an_unknown_key_fails() {
        let mut game = Game::new();
        let lines = game.dive(Some("DF-LOW-DEAD"));
        assert!(game.subnet.is_none());
        assert!(lines.iter().any(|l| l.contains("no such key")));
    }

    #[test]
    fn dive_twice_reports_already_inside() {
        let mut game = Game::new();
        game.dive(None);
        let lines = game.dive(None);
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
        game.dive(None);
        let lines = game.scan();
        assert!(lines.iter().any(|l| l.contains("3 new servers")));
        assert!(lines.iter().any(|l| l.contains("files-01")));
    }

    #[test]
    fn move_to_undiscovered_server_fails() {
        let mut game = Game::new();
        game.dive(None);
        let lines = game.move_to("vault-01");
        assert!(lines.iter().any(|l| l.contains("undiscovered")));
        assert_eq!(game.location_name(), "edge-gw");
    }

    #[test]
    fn move_to_adjacent_server_works() {
        let mut game = Game::new();
        game.dive(None);
        game.scan();
        let lines = game.move_to("db-01");
        assert_eq!(game.location_name(), "db-01");
        assert!(lines.iter().any(|l| l.contains("now at db-01")));
    }

    #[test]
    fn where_reports_location_and_discovery() {
        let mut game = Game::new();
        assert!(game.where_am_i().iter().any(|l| l.contains("homelab")));
        game.dive(None);
        game.scan();
        let lines = game.where_am_i();
        assert!(lines.iter().any(|l| l.contains("4 of 12 servers discovered")));
    }

    #[test]
    fn home_parks_the_subnet_and_dive_returns_to_it() {
        let mut game = Game::new();
        game.dive(None);
        game.scan();
        assert!(game.move_to("db-01").iter().any(|l| l.contains("now at db-01")));
        game.home();
        assert!(game.at_homelab());
        assert!(game.where_am_i().iter().any(|l| l.contains("still open")));
        game.dive(None);
        // Discovery and position survived the round trip.
        assert_eq!(game.location_name(), "db-01");
        assert!(game.where_am_i().iter().any(|l| l.contains("4 of 12 servers discovered")));
    }

    #[test]
    fn keys_list_shows_the_starter_key() {
        let game = Game::new();
        let lines = game.keys_list();
        assert!(lines.iter().any(|l| l.contains(STARTER_KEY)));
        assert!(lines.iter().any(|l| l.contains("decrypted, low-tier")));
    }
}
