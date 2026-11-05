//! Subnet model: a hand-built tree of servers the player dives into.
//!
//! Slice 01.2 (issues #24, #25, #28, #29): a decrypted routing key opens
//! the subnet, the player enters it alone, scans from a server to discover
//! its neighbours, and sees a map of the servers discovered so far.
//!
//! The subnet is deliberately hand-built, not procedural — procedural
//! generation is slice 01.4. The tree is fixed: 12 nodes, depth 3, rooted
//! at the entry gateway. Discovery is the only thing that changes: a
//! server is hidden until a scan from an adjacent server reveals it.

use std::collections::HashSet;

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
}

impl Subnet {
    /// The seeded subnet for slice 01.2: a fixed 12-node tree.
    pub fn seeded() -> Self {
        let servers = vec![
            Server {
                name: "edge-gw",
                address: "10.13.0.1",
                blurb: "subnet gateway — the way in, and the way out",
                neighbours: vec![1, 2, 3],
            },
            Server {
                name: "files-01",
                address: "10.13.0.2",
                blurb: "a file server, mostly old reports",
                neighbours: vec![0, 4, 5],
            },
            Server {
                name: "db-01",
                address: "10.13.0.3",
                blurb: "a database frontend, humming along",
                neighbours: vec![0, 6, 7],
            },
            Server {
                name: "web-01",
                address: "10.13.0.4",
                blurb: "a web server serving a forgotten intranet",
                neighbours: vec![0, 8, 11],
            },
            Server {
                name: "archive-01",
                address: "10.13.0.5",
                blurb: "cold archive — slow, quiet, deep",
                neighbours: vec![1],
            },
            Server {
                name: "backup-01",
                address: "10.13.0.6",
                blurb: "nightly backups nobody ever restores",
                neighbours: vec![1],
            },
            Server {
                name: "db-02",
                address: "10.13.0.7",
                blurb: "the real database, behind the frontend",
                neighbours: vec![2, 9],
            },
            Server {
                name: "cache-01",
                address: "10.13.0.8",
                blurb: "a cache layer, warm with recent queries",
                neighbours: vec![2],
            },
            Server {
                name: "mail-01",
                address: "10.13.0.9",
                blurb: "internal mail — mostly automated alerts",
                neighbours: vec![3, 10],
            },
            Server {
                name: "vault-01",
                address: "10.13.0.10",
                blurb: "a vault server, locked down tight",
                neighbours: vec![6],
            },
            Server {
                name: "crm-01",
                address: "10.13.0.11",
                blurb: "customer records, heavily audited",
                neighbours: vec![8],
            },
            Server {
                name: "proxy-01",
                address: "10.13.0.12",
                blurb: "an outbound proxy, watching everything leave",
                neighbours: vec![3],
            },
        ];
        let mut discovered = HashSet::new();
        discovered.insert(0);
        Subnet {
            name: "darkfiber/edge-7",
            servers,
            discovered,
            current: 0,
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

    /// Text rendering of the discovered servers as a tree, rooted at the
    /// entry gateway. Undiscovered servers are hidden entirely — the map
    /// shows only what the player has found. The current server is marked
    /// with `●`; other discovered servers with `○`.
    pub fn map_lines(&self) -> Vec<String> {
        let mut lines = vec![format!(
            "subnet {} — {} discovered",
            self.name,
            self.discovered.len()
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
        if idx == 0 {
            lines.push(format!("{marker} {} ({})", server.name, server.address));
        } else {
            let branch = if is_last { "└── " } else { "├── " };
            lines.push(format!(
                "{prefix}{branch}{marker} {} ({})",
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
        let subnet = Subnet::seeded();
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
        let mut subnet = Subnet::seeded();
        let fresh = subnet.scan();
        assert_eq!(fresh, vec![1, 2, 3]);
        assert_eq!(subnet.discovered.len(), 4);
        // Nothing else leaked: no deep node discovered.
        assert!(!subnet.discovered.contains(&9));
        assert!(!subnet.discovered.contains(&10));
    }

    #[test]
    fn scan_twice_is_idempotent() {
        let mut subnet = Subnet::seeded();
        subnet.scan();
        let fresh = subnet.scan();
        assert!(fresh.is_empty());
        assert_eq!(subnet.discovered.len(), 4);
    }

    #[test]
    fn move_requires_discovered_and_adjacent() {
        let mut subnet = Subnet::seeded();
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
        let mut subnet = Subnet::seeded();
        subnet.scan();
        assert!(subnet.move_to(2)); // db-01
        let fresh = subnet.scan();
        assert_eq!(fresh, vec![6, 7]);
        assert!(subnet.discovered.contains(&6));
    }

    #[test]
    fn map_hides_undiscovered_servers() {
        let subnet = Subnet::seeded();
        let lines = subnet.map_lines();
        assert!(lines.iter().any(|l| l.contains("edge-gw")));
        assert!(!lines.iter().any(|l| l.contains("vault-01")));
        assert!(!lines.iter().any(|l| l.contains("db-02")));
    }

    #[test]
    fn map_grows_with_discovery_and_marks_current() {
        let mut subnet = Subnet::seeded();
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
        let subnet = Subnet::seeded();
        assert_eq!(subnet.find_by_name("DB-01"), Some(2));
        assert_eq!(subnet.find_by_name("nope"), None);
    }
}
