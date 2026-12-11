//! The procedural shard generator (slice 02.2, issue #201).
//!
//! The same seed always builds the same shard. A quarter of a shard's
//! nodes (at most the whole feature pool) carry named features; the rest
//! are dark. Every node gets `DEGREE` distinct out-edges, about 60%
//! excitatory and 40% inhibitory, so activation both spreads and gets
//! crowded out: clamping one feature (milestone 05) will redirect energy
//! along real paths.

use crate::features::POOL;
use crate::rng::Rng;
use crate::shard::{Node, Shard, DARK, DEGREE, MAX_NODES, MIN_NODES};

const CORPS: &[&str] = &[
    "KESTREL", "HALCYON", "ORRERY", "MERIDIAN", "BASALT", "VANTA", "PELAGIC", "CINDER", "AUGUR",
    "TALLOW",
];
const DIVISIONS: &[&str] = &[
    "LOGISTICS",
    "ACTUARIAL",
    "HELPDESK",
    "ORBITAL",
    "PAYROLL",
    "FREIGHT",
    "COMPLIANCE",
    "TRIAGE",
    "LEDGER",
    "SIGNALS",
];

/// A shard with a size drawn from the seed (64 to 512 nodes).
pub fn generate(seed: u64) -> Shard {
    let size = Rng::new(seed ^ 0x5A4D).range(MIN_NODES, MAX_NODES);
    generate_sized(seed, size)
}

/// A shard of exactly `size` nodes (clamped to 64..=512).
pub fn generate_sized(seed: u64, size: usize) -> Shard {
    let n = size.clamp(MIN_NODES, MAX_NODES);
    let mut rng = Rng::new(seed);
    let name = format!(
        "{}_{}_v{}",
        CORPS[rng.below(CORPS.len())],
        DIVISIONS[rng.below(DIVISIONS.len())],
        rng.range(2, 14)
    );

    // Which nodes carry which named features.
    let mut features = vec![DARK; n];
    let mut pool: Vec<u8> = (0..POOL.len() as u8).collect();
    rng.shuffle(&mut pool);
    let mut slots: Vec<usize> = (0..n).collect();
    rng.shuffle(&mut slots);
    for (&slot, &feature) in slots.iter().zip(pool.iter().take((n / 4).min(POOL.len()))) {
        features[slot] = feature;
    }

    // Display ids: distinct four-digit numbers.
    let mut ids: Vec<u16> = (0..10_000).collect();
    rng.shuffle(&mut ids);

    // Entry nodes: where task input lands.
    let entries = (n / 16).clamp(4, 8);
    let mut targets: Vec<u16> = (0..n as u16).collect();
    let nodes = (0..n)
        .map(|i| {
            let mut out = [(0u16, 0i16); DEGREE];
            // DEGREE distinct targets other than this node: a partial
            // Fisher-Yates shuffle over all nodes.
            let mut k = 0;
            let mut j = 0;
            while k < DEGREE {
                let pick = j + rng.below(n - j);
                targets.swap(j, pick);
                j += 1;
                if targets[j - 1] as usize == i {
                    continue;
                }
                let w = if rng.below(10) < 6 {
                    rng.range(800, 4_900) as i16 // +0.10 .. +0.60
                } else {
                    -(rng.range(800, 4_100) as i16) // -0.10 .. -0.50
                };
                out[k] = (targets[j - 1], w);
                k += 1;
            }
            Node {
                feature: features[i],
                id: ids[i],
                threshold: rng.range(13, 100) as u8,
                gain: rng.range(48, 128) as u8,
                entry: false,
                out,
            }
        })
        .collect::<Vec<_>>();
    let mut shard = Shard::new(seed, name, nodes);
    // Entries are the first nodes of an independent shuffle, so they mix
    // named and dark features.
    let mut order: Vec<usize> = (0..n).collect();
    rng.shuffle(&mut order);
    for &i in &order[..entries] {
        shard.nodes[i].entry = true;
    }
    shard
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn same_seed_same_shard_different_seed_different_shard() {
        assert_eq!(generate(7), generate(7));
        assert_ne!(generate(7).nodes, generate(8).nodes);
    }

    #[test]
    fn sizes_stay_in_range() {
        for seed in 0..50 {
            let n = generate(seed).nodes.len();
            assert!((MIN_NODES..=MAX_NODES).contains(&n), "seed {seed}: {n}");
        }
        assert_eq!(generate_sized(1, 10).nodes.len(), MIN_NODES);
        assert_eq!(generate_sized(1, 9_999).nodes.len(), MAX_NODES);
    }

    #[test]
    fn graphs_are_well_formed() {
        for seed in 0..20 {
            let s = generate(seed);
            let n = s.nodes.len();
            let ids: HashSet<u16> = s.nodes.iter().map(|x| x.id).collect();
            assert_eq!(ids.len(), n, "display ids are unique");
            let named: Vec<u8> = s
                .nodes
                .iter()
                .map(|x| x.feature)
                .filter(|&f| f != DARK)
                .collect();
            let distinct: HashSet<u8> = named.iter().copied().collect();
            assert_eq!(named.len(), distinct.len(), "no feature twice");
            assert_eq!(named.len(), (n / 4).min(POOL.len()));
            let entries = s.nodes.iter().filter(|x| x.entry).count();
            assert_eq!(entries, (n / 16).clamp(4, 8));
            for (i, node) in s.nodes.iter().enumerate() {
                let targets: HashSet<u16> = node.out.iter().map(|e| e.0).collect();
                assert_eq!(targets.len(), DEGREE, "distinct targets");
                assert!(!targets.contains(&(i as u16)), "no self-loops");
                assert!(node.out.iter().all(|&(t, w)| (t as usize) < n && w != 0));
            }
        }
    }
}
