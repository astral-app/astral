//! How long a person needs to read a short text that goes away by itself, by the speeds subtitles are held to.

const SECOND_MS: f64 = 1000.0;
const JAPANESE: f64 = 4.0;
const CHINESE: f64 = 9.0;
const KOREAN: f64 = 12.0;
const OTHER: f64 = 17.0;

/// No message stays longer than this for the sake of its text.
pub const LONGEST_MS: u64 = 15_000;

fn is_kana(letter: char) -> bool {
    matches!(letter, '\u{3040}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}')
}

fn is_ideograph(letter: char) -> bool {
    matches!(letter, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{2FA1F}')
}

fn is_wide_mark(letter: char) -> bool {
    matches!(letter, '\u{3000}'..='\u{303F}' | '\u{FF00}'..='\u{FF60}')
}

fn is_hangul(letter: char) -> bool {
    matches!(letter, '\u{AC00}'..='\u{D7A3}' | '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}')
}

/// Marks that sit on the letter before them, such as an accent, a vowel sign or a joiner.
fn joins_the_last(letter: char) -> bool {
    matches!(letter, '\u{0300}'..='\u{036F}' | '\u{0591}'..='\u{05C7}' | '\u{064B}'..='\u{065F}'
        | '\u{093A}'..='\u{094F}' | '\u{0E31}' | '\u{0E34}'..='\u{0E3A}' | '\u{0E47}'..='\u{0E4E}'
        | '\u{200B}'..='\u{200F}' | '\u{FE00}'..='\u{FE0F}')
}

fn letters_a_second(letter: char, is_japanese: bool) -> f64 {
    let is_east_asian = is_ideograph(letter) || is_wide_mark(letter);

    match letter {
        _ if is_kana(letter) || (is_east_asian && is_japanese) => JAPANESE,
        _ if is_east_asian => CHINESE,
        _ if is_hangul(letter) => KOREAN,
        _ => OTHER,
    }
}

/// The milliseconds it takes to read `text`, whatever language it is in.
pub fn reading_ms(text: &str) -> u64 {
    let is_japanese = text.chars().any(is_kana);
    let seconds: f64 = text
        .trim()
        .chars()
        .filter(|letter| !joins_the_last(*letter))
        .map(|letter| 1.0 / letters_a_second(letter, is_japanese))
        .sum();

    ((seconds * SECOND_MS).round() as u64).min(LONGEST_MS)
}

#[cfg(test)]
mod tests {
    use super::{LONGEST_MS, reading_ms};

    #[test]
    fn each_script_has_its_own_speed() {
        assert_eq!(reading_ms("既読にできません"), 2000);
        assert_eq!(reading_ms("无法标记为已读完了"), 1000);
        assert_eq!(reading_ms("읽음으로표시할수없습니다"), 1000);
        assert_eq!(reading_ms("Could not do this"), 1000);
        assert_eq!(reading_ms("नमस्ते"), reading_ms("नमसत"));
    }

    #[test]
    fn a_very_long_text_has_an_upper_limit() {
        assert_eq!(reading_ms(&"word ".repeat(200)), LONGEST_MS);
    }
}
