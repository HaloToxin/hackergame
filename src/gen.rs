//! Procedural subnet generation (slice 01.4, issues #27, #199).
//!
//! Every dive gets a freshly generated subnet: a tree of 15 to 100
//! servers, deterministic for a given seed — same seed in, same subnet
//! out, on every platform — so a dive can be replayed from its seed and
//! tests can pin a subnet exactly. Four vaults are placed on servers at
//! depth 2–3 (the same shape as the hand-built subnet they replace), and
//! the generator guarantees the whole subnet is clearable: the optimal
//! full-clear route (scan each node on the route once, breach every
//! stage, drain every vault) costs under 100 Trace, so a careful player
//! can always finish the dive before it collapses.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::rng::Rng;
use crate::subnet::{Server, Subnet, Vault};

/// Fixed seed for the test anchor: the default dive is reproducible
/// and the tests can pin it. Live dives get a fresh seed from the clock.
#[cfg(test)]
pub const DEFAULT_SEED: u64 = 42;

/// Subnet size bounds from issue #27: 15 to 100 servers.
pub const MIN_SERVERS: usize = 15;
pub const MAX_SERVERS: usize = 100;

/// Max children of any one server: keeps the tree from fanning out into
/// a flat star around the entry gateway.
const MAX_CHILDREN: usize = 4;

/// Vaults per subnet, and their lock stages / credits (same totals as the
/// hand-built subnet from 01.3: 1,200 credits).
const VAULT_COUNT: usize = 4;
pub(crate) const VAULT_SPECS: [(u8, u64); VAULT_COUNT] = [(3, 500), (2, 300), (2, 250), (2, 150)];

/// Server roles, each with a one-line flavour blurb. Names are
/// `{role}-{nn}` with a per-role counter, so every server has a unique
/// name the player can `cd` to. (No `vault` role: a server literally
/// named `vault-01` that holds no vault would lie to the map.)
const ROLES: &[(&str, &str)] = &[
    ("files", "a file server, mostly old reports"),
    ("db", "a database frontend, humming along"),
    ("web", "a web server serving a forgotten intranet"),
    ("mail", "internal mail — mostly automated alerts"),
    ("cache", "a cache layer, warm with recent queries"),
    ("backup", "nightly backups nobody ever restores"),
    ("archive", "cold archive — slow, quiet, deep"),
    ("proxy", "an outbound proxy, watching everything leave"),
    ("crm", "customer records, heavily audited"),
    ("auth", "an auth server, guarding the keys"),
    ("dns", "a name server, answering for the subnet"),
    ("monitor", "a monitoring box, blinking quietly"),
    ("queue", "a job queue, chewing through tasks"),
    ("sensor", "a sensor relay, listening to the dark"),
    ("relay", "a relay, passing packets along"),
    ("api", "an api gateway, fielding old calls"),
    ("worker", "a worker node, crunching numbers"),
    ("store", "an object store, heavy with data"),
    ("node", "a plain compute node, nothing special"),
];

/// Generate the subnet for `seed`, opening now with `window`.
pub fn generate(seed: u64, window: Duration) -> Subnet {
    generate_at(seed, window, Instant::now())
}

/// Like [`generate`], but with an explicit open time — used by tests to
/// place a dive anywhere in (or past) its window.
pub fn generate_at(seed: u64, window: Duration, opened_at: Instant) -> Subnet {
    let mut rng = Rng::new(seed);
    let n = rng.range(MIN_SERVERS, MAX_SERVERS);

    // Random recursive tree with a fan-out cap: each new server attaches
    // to a random earlier server that still has room. Parents always
    // have lower indices, so depths follow in one pass.
    let mut parents = vec![0usize; n];
    let mut children = vec![0usize; n];
    for (i, parent) in parents.iter_mut().enumerate().skip(1) {
        let candidates: Vec<usize> = (0..i).filter(|&p| children[p] < MAX_CHILDREN).collect();
        // Never empty: attaching i-1 nodes used at most i-1 of the 4i
        // child slots the earlier nodes offer.
        let p = candidates
            .get(rng.below(candidates.len()))
            .copied()
            .unwrap_or(0);
        *parent = p;
        children[p] += 1;
    }
    let mut depths = vec![0usize; n];
    for i in 1..n {
        depths[i] = depths[parents[i]] + 1;
    }

    let mut counters: HashMap<&str, u32> = HashMap::new();
    let mut servers: Vec<Server> = Vec::with_capacity(n);
    servers.push(Server {
        name: "edge-gw".to_string(),
        address: "10.13.0.1".to_string(),
        blurb: "subnet gateway — the way in, and the way out".to_string(),
        neighbours: Vec::new(),
        vault: None,
    });
    for i in 1..n {
        let (role, blurb) = ROLES[rng.below(ROLES.len())];
        let count = counters.entry(role).or_insert(0);
        *count += 1;
        servers.push(Server {
            name: format!("{role}-{count:02}"),
            address: format!("10.13.0.{}", i + 1),
            blurb: blurb.to_string(),
            neighbours: Vec::new(),
            vault: None,
        });
    }
    for i in 1..n {
        let p = parents[i];
        servers[i].neighbours.push(p);
        servers[p].neighbours.push(i);
    }

    let mut discovered = std::collections::HashSet::new();
    discovered.insert(0);
    let mut subnet = Subnet {
        name: format!("darkfiber/edge-{:02}", 10 + (seed % 90)),
        seed,
        servers,
        discovered,
        current: 0,
        trace: 0,
        opened_at,
        window,
    };
    place_vaults(&mut rng, &mut subnet, &depths);
    subnet
}

/// Place the four vaults. Candidates are servers at depth 2–3 — the
/// same shape as the hand-built subnet — widening to shallower tiers
/// only if a small tree has too few. Each placement is scored with the
/// optimal full-clear cost; the first placement under 100 Trace wins.
/// If none does (a wide, shallow tree can still be expensive), the
/// cheapest placement found is kept, and the shallowest four servers
/// are used as a last resort — a depth ≤ 2 placement can never cost
/// more than 85 Trace, so the invariant always holds.
/// A vault placement: (server index, lock stages, credits) per vault.
type Placement = Vec<(usize, u8, u64)>;

fn place_vaults(rng: &mut Rng, subnet: &mut Subnet, depths: &[usize]) {
    let mut best: Option<(Placement, u32)> = None;
    let tiers: &[&[usize]] = &[&[2, 3], &[1, 2, 3], &[1, 2, 3, 4], &[1, 2, 3, 4, 5, 6]];
    for tier in tiers {
        let candidates: Vec<usize> = (1..subnet.servers.len())
            .filter(|&i| tier.contains(&depths[i]))
            .collect();
        if candidates.len() < VAULT_COUNT {
            continue;
        }
        for _ in 0..40 {
            let mut pick = candidates.clone();
            rng.shuffle(&mut pick);
            let mut chosen: Vec<usize> = pick.into_iter().take(VAULT_COUNT).collect();
            // Deepest vault gets the biggest lock and payout.
            chosen.sort_by_key(|&i| std::cmp::Reverse(depths[i]));
            let placement: Vec<(usize, u8, u64)> = chosen
                .iter()
                .zip(VAULT_SPECS)
                .map(|(&i, (stages, credits))| (i, stages, credits))
                .collect();
            apply_vaults(subnet, &placement);
            let cost = subnet.optimal_clear_trace();
            if cost < 100 {
                return;
            }
            if best.as_ref().is_none_or(|(_, c)| cost < *c) {
                best = Some((placement, cost));
            }
            clear_vaults(subnet);
        }
        // A tier that produced placements is the tier to use: widening
        // further only moves vaults shallower than they need to be.
        if best.is_some() {
            break;
        }
    }
    match best {
        Some((placement, cost)) if cost < 100 => apply_vaults(subnet, &placement),
        _ => {
            // Last resort: the four shallowest non-entry servers. Depth
            // ≤ 2 by construction of the tier order, so the clear cost
            // is bounded at 85 Trace.
            let mut shallow: Vec<usize> = (1..subnet.servers.len()).collect();
            shallow.sort_by_key(|&i| depths[i]);
            let placement: Vec<(usize, u8, u64)> = shallow
                .into_iter()
                .take(VAULT_COUNT)
                .zip(VAULT_SPECS)
                .map(|(i, (stages, credits))| (i, stages, credits))
                .collect();
            apply_vaults(subnet, &placement);
        }
    }
}

fn apply_vaults(subnet: &mut Subnet, placement: &Placement) {
    for &(i, stages, credits) in placement {
        subnet.servers[i].vault = Some(Vault::new(stages, credits));
    }
}

fn clear_vaults(subnet: &mut Subnet) {
    for s in &mut subnet.servers {
        s.vault = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn generated(seed: u64) -> Subnet {
        generate(seed, Duration::from_secs(3600))
    }

    fn assert_tree(subnet: &Subnet) {
        let n = subnet.servers.len();
        // Connected: every node reachable from the entry by BFS.
        let mut seen = HashSet::new();
        let mut stack = vec![0usize];
        while let Some(node) = stack.pop() {
            if seen.insert(node) {
                stack.extend(subnet.servers[node].neighbours.iter().copied());
            }
        }
        assert_eq!(seen.len(), n, "subnet is not connected");
        // Tree property: edges == nodes - 1 (undirected), and every
        // adjacency is symmetric.
        let edges: usize =
            subnet.servers.iter().map(|s| s.neighbours.len()).sum::<usize>() / 2;
        assert_eq!(edges, n - 1, "subnet is not a tree");
        for (i, s) in subnet.servers.iter().enumerate() {
            for &nb in &s.neighbours {
                assert!(subnet.servers[nb].neighbours.contains(&i));
                assert_ne!(i, nb, "server adjacent to itself");
            }
        }
    }

    #[test]
    fn same_seed_same_subnet() {
        let a = generated(42);
        let b = generated(42);
        let names_a: Vec<_> = a.servers.iter().map(|s| s.name.clone()).collect();
        let names_b: Vec<_> = b.servers.iter().map(|s| s.name.clone()).collect();
        assert_eq!(names_a, names_b);
        let vaults_a: Vec<_> = a
            .servers
            .iter()
            .filter_map(|s| s.vault.as_ref().map(|v| (s.name.clone(), v.stages_total, v.credits)))
            .collect();
        let vaults_b: Vec<_> = b
            .servers
            .iter()
            .filter_map(|s| s.vault.as_ref().map(|v| (s.name.clone(), v.stages_total, v.credits)))
            .collect();
        assert_eq!(vaults_a, vaults_b);
        assert_eq!(a.name, b.name);
    }

    #[test]
    fn different_seeds_give_different_subnets() {
        let a = generated(42);
        let b = generated(43);
        let names_a: Vec<_> = a.servers.iter().map(|s| s.name.clone()).collect();
        let names_b: Vec<_> = b.servers.iter().map(|s| s.name.clone()).collect();
        assert_ne!(names_a, names_b);
    }

    #[test]
    fn size_stays_within_15_to_100() {
        for seed in 0..500 {
            let n = generated(seed).servers.len();
            assert!((MIN_SERVERS..=MAX_SERVERS).contains(&n), "seed {seed}: {n} servers");
        }
    }

    #[test]
    fn generated_subnets_are_trees() {
        for seed in [0, 1, 2, 3, 42, 99, 1234, 99999] {
            assert_tree(&generated(seed));
        }
    }

    #[test]
    fn fan_out_is_capped() {
        for seed in 0..200 {
            let subnet = generated(seed);
            for s in &subnet.servers {
                assert!(s.neighbours.len() <= 5, "seed {seed}: a server with {} neighbours", s.neighbours.len());
            }
        }
    }

    #[test]
    fn names_and_addresses_are_unique() {
        for seed in 0..200 {
            let subnet = generated(seed);
            let names: HashSet<_> = subnet.servers.iter().map(|s| &s.name).collect();
            assert_eq!(names.len(), subnet.servers.len(), "seed {seed}: duplicate names");
            let addrs: HashSet<_> = subnet.servers.iter().map(|s| &s.address).collect();
            assert_eq!(addrs.len(), subnet.servers.len(), "seed {seed}: duplicate addresses");
            assert_eq!(subnet.servers[0].name, "edge-gw");
            assert_eq!(subnet.servers[0].address, "10.13.0.1");
        }
    }

    #[test]
    fn four_vaults_totalling_1200_credits() {
        for seed in 0..200 {
            let subnet = generated(seed);
            let vaults: Vec<_> = subnet
                .servers
                .iter()
                .filter_map(|s| s.vault.as_ref())
                .collect();
            assert_eq!(vaults.len(), 4, "seed {seed}: {} vaults", vaults.len());
            let total: u64 = vaults.iter().map(|v| v.credits).sum();
            assert_eq!(total, 1200, "seed {seed}: {total} credits");
            let stages: Vec<u8> = vaults.iter().map(|v| v.stages_total).collect();
            assert!(stages.contains(&3), "seed {seed}: no 3-stage vault");
        }
    }

    #[test]
    fn vaults_never_on_the_entry_gateway() {
        for seed in 0..200 {
            let subnet = generated(seed);
            assert!(subnet.servers[0].vault.is_none(), "seed {seed}: vault on edge-gw");
        }
    }

    #[test]
    fn every_generated_subnet_is_clearable_under_100_trace() {
        for seed in 0..200 {
            let subnet = generated(seed);
            let cost = subnet.optimal_clear_trace();
            assert!(
                cost < 100,
                "seed {seed}: optimal full clear costs {cost}% trace"
            );
        }
    }

    #[test]
    fn default_seed_is_stable() {
        // Pins the default dive: if the generator changes, this test
        // says so loudly instead of silently moving the goalposts.
        let subnet = generated(DEFAULT_SEED);
        assert_eq!(subnet.servers.len(), 92);
        assert_eq!(subnet.name, "darkfiber/edge-52");
        assert_eq!(subnet.servers[0].neighbours.len(), 4);
        let vaults: Vec<_> = subnet
            .servers
            .iter()
            .filter_map(|s| s.vault.as_ref().map(|v| (s.name.clone(), v.stages_total, v.credits)))
            .collect();
        assert_eq!(
            vaults,
            vec![
                ("api-02".to_string(), 2, 300),
                ("worker-02".to_string(), 2, 250),
                ("auth-02".to_string(), 3, 500),
                ("monitor-03".to_string(), 2, 150),
            ]
        );
        // The default dive clears at 84% Trace: tense, with room for a
        // couple of wrong turns — the same tuning as the hand-built subnet.
        assert_eq!(subnet.optimal_clear_trace(), 84);
    }
}

