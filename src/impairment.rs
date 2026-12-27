use std::time::Duration;

/// Network impairment configuration for the echo server.
#[derive(Debug, Clone, Copy)]
pub struct Impairment {
    /// Probability (0..1) of dropping a datagram.
    pub drop: f64,
    /// Probability (0..1) of duplicating a datagram.
    pub duplicate: f64,
    /// Delay applied to each echoed datagram.
    pub delay: Duration,
    /// Seed for the deterministic random number generator.
    pub seed: u64,
}

impl Impairment {
    /// Create a new impairment configuration.
    ///
    /// # Panics
    ///
    /// Panics if `drop` or `duplicate` are outside 0..=1 or if their sum exceeds 1.
    #[must_use]
    pub fn new(drop: f64, duplicate: f64, delay: Duration, seed: u64) -> Self {
        assert!((0.0..=1.0).contains(&drop));
        assert!((0.0..=1.0).contains(&duplicate));
        assert!(drop + duplicate <= 1.0, "drop+duplicate must be <= 1.0");
        Self {
            drop,
            duplicate,
            delay,
            seed,
        }
    }
}

/// Simple `xorshift64*` deterministic PRNG.
pub(crate) struct Rng {
    state: u64,
}

impl Rng {
    pub(crate) fn new(seed: u64) -> Self {
        Self { state: seed.max(1) }
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub(crate) fn next_f64(&mut self) -> f64 {
        let value = self.next_u64() >> 11;
        let scale = 1_u64 << 53;
        crate::util::u64_to_f64(value) / crate::util::u64_to_f64(scale)
    }
}
