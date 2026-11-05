//! Deterministic PRNG for procedural generation (slice 01.4, issues
//! #27, #199).
//!
//! SplitMix64: a small, fast, well-tested generator with a 64-bit state.
//! No external crates — the whole game stays on the standard library plus
//! the TUI stack. Same seed in, same stream out, on every platform, so a
//! generated subnet is reproducible from its seed alone.

/// A SplitMix64 generator: 64 bits of state, one `u64` per step.
#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
}

impl Rng {
    /// New generator seeded with `seed`.
    pub fn new(seed: u64) -> Self {
        Rng { state: seed }
    }

    /// Next raw `u64` in the stream.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform value in `0..n` (`n` must be > 0). Rejection-free for the
    /// small ranges generation uses; the modulo bias is negligible there
    /// (and invisible — the stream is only used for flavour and topology).
    pub fn below(&mut self, n: usize) -> usize {
        assert!(n > 0, "Rng::below needs a positive bound");
        (self.next_u64() % n as u64) as usize
    }

    /// Uniform value in `lo..=hi`.
    pub fn range(&mut self, lo: usize, hi: usize) -> usize {
        assert!(lo <= hi, "Rng::range needs lo <= hi");
        lo + self.below(hi - lo + 1)
    }

    /// Shuffle a slice in place (Fisher–Yates).
    pub fn shuffle<T>(&mut self, xs: &mut [T]) {
        for i in (1..xs.len()).rev() {
            xs.swap(i, self.below(i + 1));
        }
    }
}

/// Mix a wall-clock value with a counter into a fresh seed: two dives in
/// the same session never share a seed, even if the clock hasn't visibly
/// moved. SplitMix finalizer — the same mixing the generator uses.
pub fn fresh_seed(nanos: u64, counter: u64) -> u64 {
    let mut z = nanos
        .wrapping_add(counter.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_stream() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn different_seeds_diverge_immediately() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(43);
        assert_ne!(a.next_u64(), b.next_u64());
    }

    #[test]
    fn below_stays_in_range() {
        let mut rng = Rng::new(7);
        for _ in 0..1000 {
            let v = rng.below(86);
            assert!(v < 86);
        }
        for _ in 0..1000 {
            assert_eq!(rng.below(1), 0);
        }
    }

    #[test]
    fn range_covers_its_bounds() {
        let mut rng = Rng::new(99);
        let mut seen_lo = false;
        let mut seen_hi = false;
        for _ in 0..1000 {
            let v = rng.range(15, 100);
            assert!((15..=100).contains(&v));
            seen_lo |= v == 15;
            seen_hi |= v == 100;
        }
        assert!(seen_lo && seen_hi, "range never hit both bounds");
    }

    #[test]
    fn shuffle_is_a_permutation() {
        let mut rng = Rng::new(5);
        let mut xs = vec![1, 2, 3, 4, 5, 6, 7, 8];
        rng.shuffle(&mut xs);
        let mut sorted = xs.clone();
        sorted.sort();
        assert_eq!(sorted, vec![1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn fresh_seed_differs_per_counter() {
        let nanos = 1_700_000_000_000_000_000;
        assert_ne!(fresh_seed(nanos, 0), fresh_seed(nanos, 1));
        assert_ne!(fresh_seed(nanos, 0), fresh_seed(nanos + 1, 0));
    }
}
