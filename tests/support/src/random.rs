// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Repeatable randomness for tests.

/// The `SplitMix64` generator. It is predictable, so it must never be used for keys.
#[derive(Clone, Debug)]
pub struct Random(u64);

impl Random {
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// A number from 0 up to, but not including, `limit`.
    ///
    /// # Panics
    /// If `limit` is 0.
    pub fn below(&mut self, limit: u64) -> u64 {
        assert!(limit > 0, "no number is below 0");
        self.next_u64() % limit
    }

    /// True in about `percent` of 100 cases.
    pub fn chance(&mut self, percent: u8) -> bool {
        self.below(100) < u64::from(percent)
    }

    /// Fills `bytes`, for code that expects random bytes to be passed in.
    pub fn fill(&mut self, bytes: &mut [u8]) {
        for chunk in bytes.chunks_mut(8) {
            let random = self.next_u64().to_le_bytes();
            chunk.copy_from_slice(&random[..chunk.len()]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Random;

    #[test]
    fn matches_the_published_generator() {
        let mut random = Random::new(0);
        let found = [random.next_u64(), random.next_u64(), random.next_u64()];
        let published = [
            0xE220_A839_7B1D_CDAF,
            0x6E78_9E6A_A1B9_65F4,
            0x06C4_5D18_8009_454F,
        ];
        assert_eq!(found, published);
    }

    #[test]
    fn stays_below_the_limit_and_reaches_every_value() {
        let mut random = Random::new(1);
        let mut seen = [0_u32; 5];
        for _ in 0..1_000 {
            seen[usize::try_from(random.below(5)).unwrap()] += 1;
        }
        assert!(seen.iter().all(|count| *count > 100), "{seen:?}");
    }

    #[test]
    fn chance_follows_the_percentage() {
        let mut random = Random::new(2);
        let mut hits = |percent| (0..1_000).filter(|_| random.chance(percent)).count();
        assert_eq!((hits(0), hits(100)), (0, 1_000));
        assert!((200..300).contains(&hits(25)));
    }

    #[test]
    fn fills_every_length() {
        let mut long = [0; 19];
        Random::new(3).fill(&mut long);
        assert!(long[16..].iter().any(|byte| *byte != 0));
        let mut short = [0; 3];
        Random::new(3).fill(&mut short);
        assert_eq!(short, long[..3]);
    }
}
