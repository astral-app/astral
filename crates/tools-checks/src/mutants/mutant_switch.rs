use std::io::Write;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

const WORDS: usize = 2048;
const UNREAD: u32 = u32::MAX;
const WATCHING: u32 = u32::MAX - 1;

static CHOSEN: AtomicU32 = AtomicU32::new(UNREAD);
static SEEN: [AtomicU32; WORDS] = [const { AtomicU32::new(0) }; WORDS];
static REACHED: OnceLock<Option<std::fs::File>> = OnceLock::new();

#[cold]
fn read() -> u32 {
    let chosen = std::env::var("ASTRAL_MUTANT")
        .ok()
        .and_then(|id| id.parse().ok());
    let chosen = chosen.unwrap_or_else(|| {
        if std::env::var_os("ASTRAL_MUTANTS_REACHED").is_some() {
            WATCHING
        } else {
            0
        }
    });
    CHOSEN.store(chosen, Ordering::Relaxed);

    chosen
}

#[cold]
fn note(first: u32) {
    let file = REACHED.get_or_init(|| {
        let path = std::env::var_os("ASTRAL_MUTANTS_REACHED")?;

        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok()
    });

    if let Some(mut file) = file.as_ref() {
        let _ = file.write_all(format!("{first}\n").as_bytes());
    }
}

/// Which of the mistakes numbered first to last this run makes, or 0 for the code as it is.
#[inline]
pub(crate) fn active(first: u32, last: u32) -> u32 {
    let mut chosen = CHOSEN.load(Ordering::Relaxed);

    if chosen == UNREAD {
        chosen = read();
    }

    if chosen == WATCHING {
        let bit = 1 << (first % 32);
        let word = &SEEN[(first / 32) as usize % WORDS];

        if word.load(Ordering::Relaxed) & bit == 0 && word.fetch_or(bit, Ordering::Relaxed) & bit == 0
        {
            note(first);
        }

        return 0;
    }

    if (first..=last).contains(&chosen) { chosen } else { 0 }
}
