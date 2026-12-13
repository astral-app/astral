use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const PSEUDO_LOCALE: &str = "en-XA";

const GROWTH_PERCENT: usize = 40;
const PADDING: char = '~';

fn accented(letter: char) -> char {
    match letter {
        'a' => 'á',
        'c' => 'ç',
        'e' => 'é',
        'i' => 'í',
        'n' => 'ñ',
        'o' => 'ö',
        'u' => 'ü',
        'y' => 'ý',
        'A' => 'Å',
        'C' => 'Ç',
        'E' => 'É',
        'I' => 'Î',
        'N' => 'Ñ',
        'O' => 'Ö',
        'U' => 'Ü',
        'Y' => 'Ý',
        other => other,
    }
}

fn accent_outside_placeholders(text: &str) -> (String, usize) {
    let mut output = String::with_capacity(text.len() * 2);
    let mut depth = 0usize;
    let mut visible = 0usize;

    for character in text.chars() {
        match character {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }

        if depth == 0 && character != '}' {
            output.push(accented(character));
            visible += 1;
        } else {
            output.push(character);
        }
    }

    (output, visible)
}

pub fn pseudo_localize(text: &str) -> String {
    let (accented, visible) = accent_outside_placeholders(text);
    let padding = (visible * GROWTH_PERCENT).div_ceil(100);

    format!("[{accented}{}]", PADDING.to_string().repeat(padding))
}

static OVERRIDE: Mutex<Option<String>> = Mutex::new(None);

pub fn set_locale_override(locale: Option<String>) {
    *OVERRIDE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = locale;
}

pub fn with_locale_override(preferred: &[String]) -> Vec<String> {
    let chosen = OVERRIDE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();

    chosen
        .into_iter()
        .chain(preferred.iter().cloned())
        .collect()
}

const OVERRIDE_FILE: &str = "dev-locale";

fn override_path(state: &Path) -> PathBuf {
    state.join(OVERRIDE_FILE)
}

pub fn save_locale_override(state: &Path, locale: &str) -> std::io::Result<()> {
    set_locale_override(Some(locale.to_owned()));
    std::fs::write(override_path(state), locale)
}

pub fn clear_locale_override(state: &Path) -> std::io::Result<()> {
    set_locale_override(None);

    match std::fs::remove_file(override_path(state)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

pub fn restore_locale_override(state: &Path) -> Option<String> {
    let locale = std::fs::read_to_string(override_path(state))
        .ok()
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())?;
    set_locale_override(Some(locale.clone()));

    Some(locale)
}
