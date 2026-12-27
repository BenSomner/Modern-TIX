//! Turns a time into the four counts a TIX clock shows.

use std::hash::{BuildHasher, Hasher, RandomState};

/// Columns in each block: hour tens, hour units, minute tens, minute units.
pub const BLOCK_COLUMNS: [usize; 4] = [1, 3, 2, 3];
pub const ROWS: usize = 3;

pub fn digits(hour: u16, minute: u16, use_24_hour: bool) -> [usize; 4] {
    let hour = match (use_24_hour, hour % 12) {
        (true, _) => hour,
        (false, 0) => 12,
        (false, h) => h,
    };
    [hour / 10, hour % 10, minute / 10, minute % 10].map(usize::from)
}

/// Lights `lit` random squares out of `count`, avoiding a repeat of `previous` where possible.
pub fn random_pattern(rng: &mut Rng, count: usize, lit: usize, previous: &[bool]) -> Vec<bool> {
    let mut pattern: Vec<bool> = (0..count).map(|i| i < lit).collect();
    for _ in 0..8 {
        for i in (1..count).rev() {
            pattern.swap(i, rng.below(i + 1));
        }
        if lit == 0 || lit == count || pattern != previous {
            break;
        }
    }
    pattern
}

/// A small xorshift generator: plenty for shuffling squares, and saves pulling in a crate.
pub struct Rng(u64);

impl Rng {
    pub fn new() -> Self {
        // The standard library seeds RandomState from the operating system.
        Self(RandomState::new().build_hasher().finish() | 1)
    }

    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 32) as usize) % limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_in_24_hour_time() {
        assert_eq!(digits(0, 5, true), [0, 0, 0, 5]);
        assert_eq!(digits(23, 59, true), [2, 3, 5, 9]);
    }

    #[test]
    fn digits_in_12_hour_time() {
        assert_eq!(digits(0, 31, false), [1, 2, 3, 1]);
        assert_eq!(digits(12, 0, false), [1, 2, 0, 0]);
        assert_eq!(digits(13, 7, false), [0, 1, 0, 7]);
        assert_eq!(digits(22, 48, false), [1, 0, 4, 8]);
    }

    #[test]
    fn every_minute_fits_its_blocks() {
        for minute in 0..24 * 60 {
            for use_24_hour in [false, true] {
                let shown = digits(minute / 60, minute % 60, use_24_hour);
                for (count, columns) in shown.iter().zip(BLOCK_COLUMNS) {
                    assert!(*count <= columns * ROWS);
                }
            }
        }
    }

    #[test]
    fn patterns_light_the_right_number_and_change() {
        let mut rng = Rng::new();
        for count in [3, 6, 9] {
            for lit in 0..=count {
                let first = random_pattern(&mut rng, count, lit, &[]);
                let second = random_pattern(&mut rng, count, lit, &first);
                assert_eq!(first.iter().filter(|on| **on).count(), lit);
                assert_eq!(second.iter().filter(|on| **on).count(), lit);
            }
        }
        // Nine squares taken four at a time give 126 patterns, so eight tries all repeating isn't a real risk.
        let first = random_pattern(&mut rng, 9, 4, &[]);
        assert_ne!(first, random_pattern(&mut rng, 9, 4, &first));
    }
}
