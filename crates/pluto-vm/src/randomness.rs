//! Where new engines get their random start, which the simulated phone can choose to repeat a run.

use std::hash::{BuildHasher, Hasher, RandomState};
use std::sync::{Mutex, MutexGuard, PoisonError};

const BYTES_APART: u64 = 1 << 32;

struct Chosen {
    next: u64,
    next_bytes: u64,
}

static CHOSEN: Mutex<Option<Chosen>> = Mutex::new(None);

fn chosen() -> MutexGuard<'static, Option<Chosen>> {
    CHOSEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts the next engine as `math.randomseed(seed)` does, and every later start one higher.
/// Without a seed, engines start from the system's randomness again.
pub fn choose(seed: Option<u32>) {
    *chosen() = seed.map(|seed| Chosen {
        next: u64::from(seed),
        next_bytes: u64::from(seed) + BYTES_APART,
    });
}

/// The next chosen start, or nothing when none is chosen.
pub(crate) fn chosen_start() -> Option<u64> {
    let mut chosen = chosen();
    let chosen = chosen.as_mut()?;
    let start = chosen.next;
    chosen.next = start.wrapping_add(1);

    Some(start)
}

pub(crate) fn system_start() -> u64 {
    RandomState::new().build_hasher().finish()
}

/// Fills `bytes` from the chosen start, or answers false when none is chosen.
pub fn fill(bytes: &mut [u8]) -> bool {
    let mut chosen = chosen();

    let Some(chosen) = chosen.as_mut() else {
        return false;
    };

    let generator = crate::mathlib::Xoshiro::seeded(chosen.next_bytes, 0);
    chosen.next_bytes = chosen.next_bytes.wrapping_add(1);

    for part in bytes.chunks_mut(size_of::<u64>()) {
        part.copy_from_slice(&generator.next().to_le_bytes()[..part.len()]);
    }

    true
}
