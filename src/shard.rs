//! AI shards: weighted directed graphs of latent features.
//!
//! Slice 02.2 (issues #200, #202, #204). A shard is 64 to 512 nodes. Each
//! node is a latent feature, either named (an index into
//! `crate::features::POOL`) or dark (unmapped), and has exactly
//! `DEGREE` weighted out-edges. Every tick, activation flows along the
//! edges (a sparse matrix-vector product), task input feeds the entry
//! nodes, a little seeded noise is added, and each node passes the sum
//! through a threshold and a soft squash.
//!
//! Reproducible by construction: the noise is a hash of (seed, tick,
//! node), not a stream, so a shard's behaviour depends only on its graph,
//! its tick count and its inputs. The tick uses only addition,
//! multiplication, one division and comparisons, in a fixed order, which
//! IEEE floats do identically everywhere (no exp or tanh, whose results
//! vary by platform).
//!
//! Weights, thresholds and gains are stored as small integers, which is
//! both what makes the binary form compact (64 nodes are about 4 KB, 512
//! are about 32 KB) and what makes a save round-trip exactly.

use crate::features::POOL;

pub const MIN_NODES: usize = 64;
pub const MAX_NODES: usize = 512;
/// Out-edges per node.
pub const DEGREE: usize = 14;
/// `Node::feature` value for a dark (unmapped) node.
pub const DARK: u8 = u8::MAX;

/// Activation below this reads as silence.
const IDLE: f32 = 0.15;
/// Activation at or above this reads as obsession.
const OBSESSED: f32 = 0.95;
/// Peak size of the per-node noise.
const NOISE: f32 = 0.03;

/// One latent feature in the graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// Index into `POOL`, or `DARK`.
    pub feature: u8,
    /// Shown as `feat_0104`. Unique within a shard.
    pub id: u16,
    /// Firing threshold, in 1/255ths.
    pub threshold: u8,
    /// Slope above the threshold, in 1/32nds.
    pub gain: u8,
    /// Entry nodes receive the task's input.
    pub entry: bool,
    /// (target node, weight in 1/8192ths). Negative weights inhibit.
    pub out: [(u16, i16); DEGREE],
}

impl Node {
    pub fn label(&self) -> Option<&'static str> {
        POOL.get(self.feature as usize).map(|f| f.label)
    }

    pub fn danger(&self) -> bool {
        POOL.get(self.feature as usize).is_some_and(|f| f.danger)
    }

    /// "feat_0104 [cipher_algebra]" or "feat_???? [UNMAPPED]".
    pub fn display(&self) -> String {
        match self.label() {
            Some(label) => format!("feat_{:04} [{label}]", self.id),
            None => "feat_???? [UNMAPPED]".to_string(),
        }
    }
}

/// A shard: its graph (the part that's stored) and its running state.
#[derive(Debug, Clone, PartialEq)]
pub struct Shard {
    pub seed: u64,
    pub name: String,
    pub nodes: Vec<Node>,
    /// Current activation per node, in 0..=1.
    pub activation: Vec<f32>,
    /// Ticks run so far.
    pub tick: u64,
}

/// SplitMix64's finalizer: a well-mixed hash of one u64.
fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A hash of (seed, tick, salt): the same inputs always give the same
/// value, so nothing about a shard's randomness needs storing.
fn hash(seed: u64, tick: u64, salt: u64) -> u64 {
    mix(seed
        ^ mix(tick.wrapping_add(0x9E37_79B9_7F4A_7C15))
        ^ mix(salt.wrapping_mul(0xD6E8_FEB8_6659_FD93)))
}

impl Shard {
    /// A shard at rest (all activations zero) from its graph.
    pub fn new(seed: u64, name: String, nodes: Vec<Node>) -> Self {
        let activation = vec![0.0; nodes.len()];
        Shard {
            seed,
            name,
            nodes,
            activation,
            tick: 0,
        }
    }

    /// Run one tick, feeding `input` (0..=1) to the entry nodes (#202).
    pub fn step(&mut self, input: f32) {
        let mut drive = vec![0.0f32; self.nodes.len()];
        for (node, &a) in self.nodes.iter().zip(&self.activation) {
            if a == 0.0 {
                continue;
            }
            for &(to, w) in &node.out {
                drive[to as usize] += w as f32 / 8192.0 * a;
            }
        }
        for (i, node) in self.nodes.iter().enumerate() {
            let mut d = drive[i];
            if node.entry {
                d += input;
            }
            let h = hash(self.seed, self.tick, i as u64);
            d += ((h >> 40) as f32 / (1u64 << 24) as f32 * 2.0 - 1.0) * NOISE;
            // Above the threshold, squash x into 0..1 with x / (1 + x):
            // graded, never quite saturated, and exact (one division).
            let x = ((d - node.threshold as f32 / 255.0) * (node.gain as f32 / 32.0)).max(0.0);
            let fired = x / (1.0 + x);
            // Half memory, half new: activation moves smoothly.
            self.activation[i] = 0.5 * self.activation[i] + 0.5 * fired;
        }
        self.tick += 1;
    }

    /// Node indices, most active first (ties: lower index first).
    pub fn ranked(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.nodes.len()).collect();
        order.sort_by(|&a, &b| {
            self.activation[b]
                .total_cmp(&self.activation[a])
                .then(a.cmp(&b))
        });
        order
    }

    /// One line of the shard's text stream, driven by its most active
    /// features (#204). Deterministic for a given state and tick.
    pub fn utter(&self) -> String {
        let ranked = self.ranked();
        let top = ranked[0];
        if self.activation[top] < IDLE {
            return "...".to_string();
        }
        let named: Vec<usize> = ranked
            .iter()
            .copied()
            .filter(|&i| self.nodes[i].label().is_some())
            .collect();
        let phrase = |i: usize, salt: u64| {
            let phrases = POOL[self.nodes[i].feature as usize].phrases;
            phrases[hash(self.seed, self.tick, salt) as usize % phrases.len()]
        };
        let Some(&first) = named.first() else {
            return "▓▒░ ░▒▓".to_string();
        };
        if self.activation[first] < 0.5 * self.activation[top] {
            // The loudest thoughts are ones the probe can't name: they
            // come through as static over the loudest one it can.
            return garble(phrase(first, 1), hash(self.seed, self.tick, 2));
        }
        let p1 = phrase(first, 1);
        if self.activation[first] >= OBSESSED {
            return format!("{p1}... {p1}... {p1}...");
        }
        match named.get(1) {
            Some(&second) if self.activation[second] >= 0.5 => {
                format!("{p1} — {}", phrase(second, 3))
            }
            _ => p1.to_string(),
        }
    }

    /// The stored form: a small header, then 62 bytes per node.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(32 + self.nodes.len() * (6 + DEGREE * 4));
        b.extend_from_slice(MAGIC);
        b.push(FORMAT_VERSION);
        b.extend_from_slice(&self.seed.to_le_bytes());
        b.extend_from_slice(&(self.nodes.len() as u16).to_le_bytes());
        let name = &self.name.as_bytes()[..self.name.len().min(255)];
        b.push(name.len() as u8);
        b.extend_from_slice(name);
        for n in &self.nodes {
            b.push(n.feature);
            b.push(n.entry as u8);
            b.extend_from_slice(&n.id.to_le_bytes());
            b.push(n.threshold);
            b.push(n.gain);
            for &(to, w) in &n.out {
                b.extend_from_slice(&to.to_le_bytes());
                b.extend_from_slice(&w.to_le_bytes());
            }
        }
        b
    }

    /// Read the stored form back. Anything malformed is an error, never
    /// a half-built shard: a bad magic or version, a node count outside
    /// 64 to 512, a feature index outside the pool, a feature used twice,
    /// an edge to a node that doesn't exist, or bytes left over.
    #[allow(dead_code)] // first read by the shard inventory save, slice 02.3
    pub fn from_bytes(bytes: &[u8]) -> Result<Shard, String> {
        let mut r = Reader { bytes, at: 0 };
        if r.take(4)? != MAGIC {
            return Err("not a shard".into());
        }
        if r.u8()? != FORMAT_VERSION {
            return Err("unsupported shard format version".into());
        }
        let seed = u64::from_le_bytes(r.take(8)?.try_into().unwrap());
        let count = r.u16()? as usize;
        if !(MIN_NODES..=MAX_NODES).contains(&count) {
            return Err(format!("a shard has 64 to 512 nodes, not {count}"));
        }
        let name_len = r.u8()? as usize;
        let name =
            String::from_utf8(r.take(name_len)?.to_vec()).map_err(|_| "shard name is not UTF-8")?;
        let mut nodes = Vec::with_capacity(count);
        let mut seen = [false; 256];
        for _ in 0..count {
            let feature = r.u8()?;
            if feature != DARK {
                if feature as usize >= POOL.len() {
                    return Err("shard names a feature that doesn't exist".into());
                }
                if std::mem::replace(&mut seen[feature as usize], true) {
                    return Err("shard uses a feature twice".into());
                }
            }
            let entry = r.u8()? != 0;
            let id = r.u16()?;
            let threshold = r.u8()?;
            let gain = r.u8()?;
            let mut out = [(0u16, 0i16); DEGREE];
            for edge in &mut out {
                let to = r.u16()?;
                if to as usize >= count {
                    return Err("shard has an edge to a node that doesn't exist".into());
                }
                *edge = (to, r.u16()? as i16);
            }
            nodes.push(Node {
                feature,
                id,
                threshold,
                gain,
                entry,
                out,
            });
        }
        if r.at != bytes.len() {
            return Err("shard has trailing bytes".into());
        }
        Ok(Shard::new(seed, name, nodes))
    }
}

const MAGIC: &[u8; 4] = b"SHRD";
const FORMAT_VERSION: u8 = 1;

#[allow(dead_code)] // only from_bytes uses it
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

#[allow(dead_code)]
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self
            .at
            .checked_add(n)
            .filter(|&e| e <= self.bytes.len())
            .ok_or("shard data is cut short")?;
        let s = &self.bytes[self.at..end];
        self.at = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
}

/// Replace some letters with static, deterministically from `h`.
fn garble(text: &str, h: u64) -> String {
    const STATIC: [char; 3] = ['▓', '▒', '░'];
    text.chars()
        .enumerate()
        .map(|(i, c)| {
            let bits = mix(h ^ i as u64);
            if c != ' ' && bits.is_multiple_of(3) {
                STATIC[(bits >> 8) as usize % 3]
            } else {
                c
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shardgen::{generate, generate_sized};

    fn run(seed: u64, ticks: usize, input: f32) -> Shard {
        let mut s = generate(seed);
        for _ in 0..ticks {
            s.step(input);
        }
        s
    }

    #[test]
    fn stepping_is_bit_for_bit_reproducible() {
        for seed in 0..5 {
            let (a, b) = (run(seed, 300, 0.7), run(seed, 300, 0.7));
            let bits = |s: &Shard| s.activation.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&a), bits(&b));
            assert_eq!(a.utter(), b.utter());
        }
    }

    #[test]
    fn activations_stay_in_range_and_graded() {
        for seed in 0..10 {
            let s = run(seed, 300, 0.8);
            assert!(
                s.activation.iter().all(|&a| (0.0..1.0).contains(&a)),
                "seed {seed}"
            );
            let active = s.activation.iter().filter(|&&a| a > 0.05).count();
            let n = s.nodes.len();
            assert!(
                active > n / 5 && active < n,
                "seed {seed}: {active} of {n} active"
            );
        }
    }

    #[test]
    fn a_shard_at_rest_with_no_input_stays_quiet() {
        let s = run(3, 200, 0.0);
        assert!(
            s.activation.iter().all(|&a| a < IDLE),
            "noise alone shouldn't light it up"
        );
        assert_eq!(s.utter(), "...");
    }

    #[test]
    fn input_strength_changes_what_the_shard_thinks() {
        // Emergent, not scripted: the same graph settles on different
        // top features under different drive.
        let differs = (0..10)
            .any(|seed| run(seed, 300, 0.4).ranked()[..5] != run(seed, 300, 1.0).ranked()[..5]);
        assert!(differs);
    }

    #[test]
    fn noise_differs_by_tick_and_node_but_not_by_run() {
        assert_ne!(hash(1, 0, 0), hash(1, 1, 0));
        assert_ne!(hash(1, 0, 0), hash(1, 0, 1));
        assert_ne!(hash(1, 0, 0), hash(2, 0, 0));
        assert_eq!(hash(9, 9, 9), hash(9, 9, 9));
    }

    #[test]
    fn stored_size_is_4_to_32_kb() {
        let small = generate_sized(1, MIN_NODES).to_bytes().len();
        let large = generate_sized(1, MAX_NODES).to_bytes().len();
        assert!((3_900..4_200).contains(&small), "{small}");
        assert!((31_000..=32_768).contains(&large), "{large}");
    }

    #[test]
    fn round_trip_is_exact() {
        for seed in 0..10 {
            let s = generate(seed);
            let back = Shard::from_bytes(&s.to_bytes()).expect("round trip");
            assert_eq!(back, s);
        }
    }

    #[test]
    fn malformed_bytes_are_rejected() {
        let good = generate_sized(4, MIN_NODES).to_bytes();
        let mut bad = good.clone();
        bad[0] = b'X';
        assert!(Shard::from_bytes(&bad).is_err(), "magic");
        assert!(
            Shard::from_bytes(&good[..good.len() - 1]).is_err(),
            "cut short"
        );
        let mut long = good.clone();
        long.push(0);
        assert!(Shard::from_bytes(&long).is_err(), "trailing bytes");
        // Node count field (after magic, version and seed) set to 10.
        let mut few = good.clone();
        few[13..15].copy_from_slice(&10u16.to_le_bytes());
        assert!(Shard::from_bytes(&few).is_err(), "too few nodes");
        // First node's first edge target set past the end.
        let first_node = 16 + good[15] as usize;
        let mut edge = good.clone();
        edge[first_node + 6..first_node + 8].copy_from_slice(&9_999u16.to_le_bytes());
        assert!(Shard::from_bytes(&edge).is_err(), "edge out of range");
        // First node's feature set past the pool.
        let mut feat = good;
        feat[first_node] = 200;
        assert!(Shard::from_bytes(&feat).is_err(), "unknown feature");
    }

    /// A shard whose activations are set by hand: node 0 named, node 1
    /// dark, everything else silent.
    fn posed(named: f32, dark: f32) -> Shard {
        let mut s = generate_sized(5, MIN_NODES);
        let n0 = s.nodes.iter().position(|x| x.label().is_some()).unwrap();
        let n1 = s.nodes.iter().position(|x| x.label().is_none()).unwrap();
        s.activation.iter_mut().for_each(|a| *a = 0.0);
        s.activation[n0] = named;
        s.activation[n1] = dark;
        s
    }

    #[test]
    fn text_follows_the_loudest_named_feature() {
        let s = posed(0.7, 0.0);
        let label = s.nodes[s.ranked()[0]].feature as usize;
        assert!(
            POOL[label].phrases.contains(&s.utter().as_str()),
            "{}",
            s.utter()
        );
    }

    #[test]
    fn an_obsessed_feature_repeats_itself() {
        let text = posed(0.97, 0.0).utter();
        assert_eq!(text.matches("...").count(), 3, "{text}");
    }

    #[test]
    fn loud_dark_features_come_through_as_static() {
        let text = posed(0.3, 0.9).utter();
        assert!(text.contains(['▓', '▒', '░']), "{text}");
    }

    #[test]
    fn dark_nodes_display_as_unmapped() {
        let s = generate(6);
        let dark = s.nodes.iter().find(|x| x.feature == DARK).unwrap();
        assert_eq!(dark.display(), "feat_???? [UNMAPPED]");
        let named = s.nodes.iter().find(|x| x.label().is_some()).unwrap();
        assert!(named.display().starts_with("feat_") && named.display().contains('['));
    }
}
