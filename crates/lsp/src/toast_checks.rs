use std::collections::BTreeMap;
use std::sync::LazyLock;

use astral_lint::lint::{Fix, Problem, Severity};
use astral_lint::reading_time::reading_ms;
use astral_lint::toml_json;
use regex::Regex;
use serde_json::Value;

use crate::analysis::{Argument, analyse};

const TOASTS: &str = "astral.toasts.";
const SHOW: &str = "show";
const PLURAL: &str = "other";
const SECOND_MS: u64 = 1000;
const LET_ASTRAL: &str = "Let astral pick the time from the text";

const LANGUAGES: [(&str, &str); 32] = [
    ("bg", "Bulgarian"),
    ("cs", "Czech"),
    ("da", "Danish"),
    ("de", "German"),
    ("el", "Greek"),
    ("en-GB", "British English"),
    ("en-US", "English"),
    ("es-419", "Latin American Spanish"),
    ("es-ES", "Spanish"),
    ("fi", "Finnish"),
    ("fr", "French"),
    ("hi", "Hindi"),
    ("hr", "Croatian"),
    ("hu", "Hungarian"),
    ("id", "Indonesian"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("lt", "Lithuanian"),
    ("nl", "Dutch"),
    ("no", "Norwegian"),
    ("pl", "Polish"),
    ("pt-BR", "Brazilian Portuguese"),
    ("ro", "Romanian"),
    ("ru", "Russian"),
    ("sv-SE", "Swedish"),
    ("th", "Thai"),
    ("tr", "Turkish"),
    ("uk", "Ukrainian"),
    ("vi", "Vietnamese"),
    ("zh-CN", "Simplified Chinese"),
    ("zh-TW", "Traditional Chinese"),
];

static DURATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\bduration\s*=\s*(?:(\d+)|([A-Za-z_]\w*))\s*(,\s*|[}\n])")
        .expect("duration pattern")
});

static TEXT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\s*(?:"((?:[^"\\]|\\.)*)"|(?:astral\.i18n\.)?t\(\s*"([^"\\]+)")"#)
        .expect("text pattern")
});

static FIELD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(title|content)\s*=\s*").expect("field pattern"));

static PLACEHOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{[^{}]*\}").expect("placeholder pattern"));

/// An addon's translations by language, as the text of their files.
pub type Translations = BTreeMap<String, String>;

enum Said {
    Plainly(String),
    Translated(String),
}

fn said(expression: &str) -> Option<Said> {
    let found = TEXT.captures(expression)?;

    found
        .get(1)
        .map(|text| Said::Plainly(text.as_str().to_owned()))
        .or_else(|| {
            found
                .get(2)
                .map(|key| Said::Translated(key.as_str().to_owned()))
        })
}

fn texts_of(method: &str, arguments: &[Argument]) -> Vec<Said> {
    let title = (method != SHOW)
        .then(|| arguments.first())
        .flatten()
        .and_then(|title| said(&title.text));
    let options = options_of(method, arguments).map_or("", |options| options.text.as_str());

    title
        .into_iter()
        .chain(
            FIELD
                .find_iter(options)
                .filter_map(|field| said(&options[field.end()..])),
        )
        .collect()
}

fn options_of<'a>(method: &str, arguments: &'a [Argument]) -> Option<&'a Argument> {
    arguments.get(usize::from(method != SHOW))
}

fn constant(source: &str, name: &str) -> Option<u64> {
    let declared = Regex::new(&format!(
        r"(?m)^local\s+{name}(?:\s*<const>)?\s*=\s*(\d+)\s*$"
    ))
    .ok()?;

    declared.captures(source)?[1].parse().ok()
}

fn translation<'a>(texts: &'a Value, key: &str) -> Option<&'a str> {
    texts[key].as_str().or_else(|| texts[key][PLURAL].as_str())
}

fn needed_ms(said: &[Said], texts: &Value) -> u64 {
    said.iter()
        .filter_map(|text| match text {
            Said::Plainly(text) => Some(text.as_str()),
            Said::Translated(key) => translation(texts, key),
        })
        .map(|text| reading_ms(&PLACEHOLDER.replace_all(text, "1")))
        .sum()
}

fn seconds(milliseconds: u64) -> String {
    if milliseconds.is_multiple_of(SECOND_MS) {
        format!("{} s", milliseconds / SECOND_MS)
    } else {
        format!("{:.1} s", milliseconds as f64 / SECOND_MS as f64)
    }
}

fn whole_seconds(milliseconds: u64) -> u64 {
    milliseconds.div_ceil(SECOND_MS) * SECOND_MS
}

fn language(locale: &str) -> &str {
    LANGUAGES
        .iter()
        .find(|(known, _)| *known == locale)
        .map_or(locale, |(_, name)| *name)
}

/// The fixed times of an addon's toasts that are over before everybody can have read them.
pub fn problems(source: &str, translations: &Translations) -> Vec<Problem> {
    let texts: Vec<(&str, Value)> = translations
        .iter()
        .filter_map(|(locale, text)| Some((locale.as_str(), toml_json::parse(text).ok()?)))
        .collect();
    let analysis = analyse(source);

    analysis
        .calls
        .iter()
        .filter_map(|call| {
            let path = analysis.call_target(call);
            let method = path.strip_prefix(TOASTS)?;
            let options = options_of(method, &call.arguments)?;
            let field = DURATION.captures(&options.text)?;
            let written = field.get(1).map(|number| number.as_str());

            let closes_ms = match written {
                Some(number) => number.parse().ok()?,
                None => constant(source, field.get(2)?.as_str())?,
            };

            if closes_ms == 0 {
                return None;
            }

            let said = texts_of(method, &call.arguments);
            let plain = (None, whole_seconds(needed_ms(&said, &Value::Null)));
            let slow: Vec<(Option<&str>, u64)> = texts
                .iter()
                .map(|(locale, texts)| (Some(*locale), whole_seconds(needed_ms(&said, texts))))
                .chain([plain])
                .filter(|(_, needed)| *needed > closes_ms)
                .collect();
            let (locale, needed) = slow
                .iter()
                .max_by_key(|(locale, needed)| (*needed, locale.is_none()))?;
            let place = locale.map_or_else(
                || " to be read".to_owned(),
                |locale| format!(" in {}", language(locale)),
            );
            let whole = field.get(0)?;
            let start = options.span.start + whole.start();
            let end = options.span.start
                + field
                    .get(3)
                    .filter(|after| after.as_str().starts_with(','))
                    .map_or_else(|| whole.end() - 1, |after| after.end());
            let marked_end = start + whole.as_str().trim_end_matches([',', '}', '\n', ' ']).len();
            let problem = Problem::marking(
                source,
                start,
                marked_end,
                Severity::Warning,
                format!(
                    "Closes after {}; needs {}{place}",
                    seconds(closes_ms),
                    seconds(*needed)
                ),
            );

            Some(match written {
                Some(_) => problem.with_fix(Fix {
                    start,
                    end,
                    replacement: String::new(),
                    title: Some(LET_ASTRAL.to_owned()),
                }),
                None => problem,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LATE: &str = "local t = astral.i18n.t\nastral.toasts.error(t(\"TITLE\"), { duration = 5000, content = t(\"LEFT\", { count = 1 }) })\n";

    fn translations() -> Translations {
        [
            (
                "en-US",
                "TITLE = \"Not everything is read\"\nLEFT = \"{count} servers are left\"\n",
            ),
            (
                "ja",
                "TITLE = \"一部のサーバーを既読にできませんでした\"\nLEFT = \"残りのサーバーは{count}個です。もう一度\"\n",
            ),
        ]
        .map(|(locale, text)| (locale.to_owned(), text.to_owned()))
        .into()
    }

    #[test]
    fn a_toast_that_is_too_short_in_one_language_names_it() {
        let found = problems(LATE, &translations());

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].line, 2);
        assert_eq!(found[0].message, "Closes after 5 s; needs 10 s in Japanese");
    }

    #[test]
    fn its_fix_takes_the_duration_away() {
        let found = problems(LATE, &translations());
        let fix = found[0].fix.as_ref().unwrap();
        let fixed = format!(
            "{}{}{}",
            &LATE[..fix.start],
            fix.replacement,
            &LATE[fix.end..]
        );

        assert!(fixed.contains("{ content = t("), "{fixed}");
        assert_eq!(problems(&fixed, &translations()).len(), 0);
    }

    #[test]
    fn long_enough_and_endless_toasts_are_fine() {
        for duration in ["0", "12000", "later"] {
            let source = LATE.replace("5000", duration);

            assert_eq!(problems(&source, &translations()).len(), 0, "{duration}");
        }

        let english = translations()
            .into_iter()
            .filter(|(locale, _)| locale == "en-US")
            .collect();

        assert_eq!(problems(LATE, &english).len(), 0);
    }

    #[test]
    fn a_constant_and_a_plain_text_are_read_too() {
        let source = format!(
            "local TOAST_MS <const> = 1000\nastral.toasts.show({{ title = \"{}\", duration = TOAST_MS }})\n",
            "Four words of text ".repeat(2)
        );
        let found = problems(&source, &Translations::new());

        assert_eq!(found[0].message, "Closes after 1 s; needs 3 s to be read");
        assert!(found[0].fix.is_none());
    }
}
