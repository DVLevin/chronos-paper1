//! Deterministic PRNG. The whole simulation draws from one stream so that
//! `same seed + same rules + same log = same world` (the Determinism Law).
//! Never use HashMap iteration order, system time, or threads in the sim.

#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        // Avoid a zero state (xorshift fixed point). SplitMix-style scramble of the seed.
        let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(0x1234_5678);
        if s == 0 {
            s = 0xDEAD_BEEF_CAFE_F00D;
        }
        Rng { state: s }
    }

    /// xorshift64* — small, fast, deterministic.
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform f32 in [0, 1).
    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        // Top 24 bits → mantissa precision.
        ((self.next_u64() >> 40) as f32) / ((1u64 << 24) as f32)
    }

    /// Uniform usize in [0, n). Returns 0 if n == 0.
    #[inline]
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as usize
        }
    }

    /// Inclusive integer range [lo, hi].
    #[inline]
    pub fn range_i(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            return lo;
        }
        lo + (self.next_u64() % ((hi - lo + 1) as u64)) as i32
    }

    /// Uniform f32 in [lo, hi).
    #[inline]
    pub fn range_f(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.next_f32() * (hi - lo)
    }

    /// True with probability p.
    #[inline]
    pub fn chance(&mut self, p: f32) -> bool {
        self.next_f32() < p
    }

    /// Current internal state — captured into snapshots later so replay is bit-exact.
    pub fn state(&self) -> u64 {
        self.state
    }
}
