pub mod image;
pub mod locate;
pub mod slots;
mod swap;

use std::sync::Mutex;

use locate::{Found, QUAD};
use slots::{Rgba, SlotList};
use swap::Copy;

pub type Token = (usize, Option<usize>, Rgba);

struct Installed {
    found: Found,
    copy: Copy,
    stock: Vec<u8>,
}

enum State {
    Untried,
    Waiting(Vec<(String, Option<String>, Rgba)>),
    Off(String),
    On(Installed),
}

static STATE: Mutex<State> = Mutex::new(State::Untried);
const NOT_LOADED: &str = "Phoenix's image is not loaded";

fn encode(color: Rgba) -> [u8; QUAD] {
    let mut bytes = [0u8; QUAD];

    for (chunk, channel) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(color) {
        chunk.copy_from_slice(&(f32::from(channel) / 255.0).to_le_bytes());
    }

    bytes
}

pub fn resolve(list: &SlotList, tokens: &[(String, Option<String>, Rgba)]) -> Vec<Token> {
    tokens
        .iter()
        .filter_map(|(name, base, color)| {
            let slot = list.index(name)?;

            let base = match base {
                Some(base) => Some(slots::base_index(base)?),
                None => None,
            };

            Some((slot, base, *color))
        })
        .collect()
}

pub fn write_tokens(buffer: &mut [u8], tables: [usize; 4], region_start: usize, tokens: &[Token]) {
    for &(slot, base, color) in tokens {
        let bytes = encode(color);

        for (index, table) in tables.iter().enumerate() {
            if base.is_some_and(|base| base != index) {
                continue;
            }

            let offset = table - region_start + slot * QUAD;

            if let Some(target) = buffer.get_mut(offset..offset + QUAD) {
                target.copy_from_slice(&bytes);
            }
        }
    }
}

fn install() -> Result<Installed, String> {
    let segments = image::phoenix().ok_or(NOT_LOADED)?;
    let found = locate::locate(&segments, slots::shipped())?;
    let stock =
        unsafe { std::slice::from_raw_parts(found.region.start as *const u8, found.region.len()) }
            .to_vec();
    let copy = unsafe { swap::repoint(&found, &segments)? };
    Ok(Installed { found, copy, stock })
}

pub fn status() -> String {
    match &*STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
    {
        State::Untried => "untried".to_owned(),
        State::Waiting(_) => "waiting for Phoenix".to_owned(),
        State::Off(reason) => format!("off: {reason}"),
        State::On(installed) => format!(
            "on: {} slots, {} pointers",
            slots::shipped()[installed.found.list].len(),
            installed.found.references.len()
        ),
    }
}

fn retry_when_loaded() {
    std::thread::spawn(|| {
        let pending = match &mut *STATE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
        {
            State::Waiting(pending) => std::mem::take(pending),
            _ => return,
        };

        match apply(&pending) {
            Ok(count) => crate::app::host::log(&format!("Themed {count} Phoenix colour tokens")),
            Err(reason) => {
                crate::app::host::log(&format!("Failed to theme Phoenix colour tokens: {reason}"));
            }
        }
    });
}

fn installed(state: &mut State, tokens: &[(String, Option<String>, Rgba)]) -> Result<bool, String> {
    if matches!(state, State::Untried | State::Waiting(_)) {
        if tokens.is_empty() {
            *state = State::Untried;
            return Ok(false);
        }

        *state = match install() {
            Ok(installed) => State::On(installed),
            Err(reason) if reason == NOT_LOADED => {
                *state = State::Waiting(tokens.to_vec());
                crate::wire::rewrite::on_next_batch(retry_when_loaded);
                return Ok(false);
            }
            Err(reason) => State::Off(reason),
        };
    }

    match state {
        State::On(_) => Ok(true),
        State::Off(reason) => Err(reason.clone()),
        State::Untried | State::Waiting(_) => Ok(false),
    }
}

pub fn apply(tokens: &[(String, Option<String>, Rgba)]) -> Result<usize, String> {
    let mut state = STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if !installed(&mut state, tokens)? {
        return Ok(0);
    }

    let State::On(installed) = &*state else {
        return Ok(0);
    };

    let list = &slots::shipped()[installed.found.list];
    let resolved = resolve(list, tokens);
    let mut buffer = installed.stock.clone();
    write_tokens(
        &mut buffer,
        installed.found.tables,
        installed.found.region.start,
        &resolved,
    );

    let target = unsafe {
        std::slice::from_raw_parts_mut(installed.copy.start as *mut u8, installed.copy.len)
    };

    for (quad, source) in target
        .as_chunks_mut::<QUAD>()
        .0
        .iter_mut()
        .zip(buffer.as_chunks::<QUAD>().0)
    {
        if quad != source {
            quad.copy_from_slice(source);
        }
    }

    Ok(resolved.len())
}
