// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! A small seeded random number generator.

/// A seeded generator of random numbers. The same seed always gives the same
/// sequence, on every machine.
///
/// The algorithm is xorshift64*, from Vigna's paper "An experimental
/// exploration of Marsaglia's xorshift generators, scrambled". It is not
/// suitable for cryptography.
///
/// ```
/// use calvin_core::Rng;
///
/// let mut first = Rng::new(7);
/// let mut second = Rng::new(7);
/// assert_eq!(first.next_u64(), second.next_u64());
/// ```
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    /// A generator started from `seed`.
    ///
    /// The top bit of the seed is ignored; seeds that differ elsewhere give
    /// different sequences.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        // The algorithm needs a state other than zero, so the lowest bit is
        // always set.
        let mut rng = Self {
            state: (seed << 1) | 1,
        };
        // Small seeds are mostly zero bits. A few steps spread them out.
        let mut warm_up = 0;
        while warm_up < 16 {
            rng.next_u64();
            warm_up += 1;
        }
        rng
    }

    /// The next number in the sequence.
    pub const fn next_u64(&mut self) -> u64 {
        self.state ^= self.state >> 12;
        self.state ^= self.state << 25;
        self.state ^= self.state >> 27;
        self.state.wrapping_mul(2_685_821_657_736_338_717)
    }

    /// A random element of `items`, or `None` if there are none.
    ///
    /// The choice favours early elements by an amount far too small to notice
    /// for any list that fits in memory.
    pub fn choose<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        let len = u64::try_from(items.len()).ok()?;
        let index = self.next_u64().checked_rem(len)?;
        items.get(usize::try_from(index).ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_give_different_sequences() {
        let mut firsts: Vec<u64> = (0..1000).map(|seed| Rng::new(seed).next_u64()).collect();
        firsts.sort_unstable();
        firsts.dedup();
        assert_eq!(firsts.len(), 1000);
        assert_ne!(Rng::new(u64::MAX).next_u64(), 0);
    }

    #[test]
    fn choose_reaches_every_element() {
        let mut rng = Rng::new(1);
        let mut counts = [0_u32; 5];
        for _ in 0..5000 {
            let index = *rng.choose(&[0, 1, 2, 3, 4]).unwrap();
            counts[index] += 1;
        }
        assert!(counts.iter().all(|&count| count > 800), "{counts:?}");
        assert_eq!(rng.choose::<u8>(&[]), None);
    }
}
