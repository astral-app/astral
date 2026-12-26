use std::sync::LazyLock;

use astral_lint::lint::{Problem, Severity};
use astral_lint::suggest;
use regex::Regex;

use crate::analysis::{Argument, Span, analyse};
use crate::settings_keys::{PREFIX, registers};

const LONGEST_KEY: usize = 48;
const LONGEST_VALUE: usize = 128;
const MOST_SETTINGS: usize = 32;
const MOST_CHOICES: usize = 64;
const MOST_SEARCHABLE_CHOICES: usize = 256;

static OPTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?:\boption\s*\(\s*(?:value:\s*)?|\bvalue\s*=\s*)(?:"([^"\\]*)")?"#)
        .expect("option pattern")
});

static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(min|max|default)\s*=\s*(-?\d+(?:\.\d+)?)\s*[,}\n]").expect("number pattern")
});

/// The values a list of choices offers, or nothing when some are only known while the addon runs.
fn literal_options(table: &str) -> Option<Vec<&str>> {
    let options: Vec<&str> = OPTION
        .captures_iter(table)
        .map(|option| option.get(1).map(|value| value.as_str()))
        .collect::<Option<_>>()?;

    (table.trim_start().starts_with('{') && !options.is_empty()).then_some(options)
}

fn marked(source: &str, span: &Span, severity: Severity, message: String) -> Problem {
    Problem::marking(source, span.start, span.end, severity, message)
}

fn choice_problems(source: &str, arguments: &[Argument], problems: &mut Vec<Problem>) {
    let Some(options) = arguments
        .get(2)
        .and_then(|table| literal_options(&table.text))
    else {
        return;
    };
    let table = &arguments[2];
    let is_searchable = arguments
        .get(4)
        .is_some_and(|more| more.text.contains("searchable"));
    let most = if is_searchable {
        MOST_SEARCHABLE_CHOICES
    } else {
        MOST_CHOICES
    };

    if options.len() > most {
        problems.push(marked(
            source,
            &table.span,
            Severity::Error,
            format!(
                "a setting offers at most {most} choices, and this has {}",
                options.len()
            ),
        ));
    }

    if let Some(long) = options.iter().find(|value| value.len() > LONGEST_VALUE) {
        problems.push(marked(
            source,
            &table.span,
            Severity::Error,
            format!("the value '{long}' is longer than {LONGEST_VALUE} bytes"),
        ));
    }

    if let Some((default, span)) = arguments.get(3).and_then(|given| given.string.as_ref())
        && !options.contains(&default.as_str())
    {
        let meant = suggest::closest(default, options.iter().copied())
            .map(suggest::question)
            .unwrap_or_default();
        problems.push(marked(
            source,
            span,
            Severity::Warning,
            format!("the default '{default}' isn't one of the choices{meant}"),
        ));
    }
}

fn number_problems(source: &str, arguments: &[Argument], problems: &mut Vec<Problem>) {
    let Some(options) = arguments.get(2) else {
        return;
    };
    let given = |wanted: &str| {
        NUMBER
            .captures_iter(&options.text)
            .find(|field| &field[1] == wanted)
            .and_then(|field| field[2].parse::<f64>().ok())
    };
    let (minimum, maximum) = (given("min"), given("max"));

    if let (Some(minimum), Some(maximum)) = (minimum, maximum)
        && minimum >= maximum
    {
        problems.push(marked(
            source,
            &options.span,
            Severity::Error,
            format!("min ({minimum}) must be below max ({maximum})"),
        ));
        return;
    }

    let Some(default) = given("default") else {
        return;
    };

    if minimum.is_some_and(|minimum| default < minimum)
        || maximum.is_some_and(|maximum| default > maximum)
    {
        problems.push(marked(
            source,
            &options.span,
            Severity::Warning,
            format!("the default {default} lies outside min and max"),
        ));
    }
}

/// What is wrong with the settings a file declares, as far as its text shows it.
pub fn problems(source: &str) -> Vec<Problem> {
    let analysis = analyse(source);
    let mut problems = Vec::new();
    let mut declared = 0;

    for call in &analysis.calls {
        let path = analysis.call_target(call);

        if !registers(&path, &call.arguments) {
            continue;
        }

        let Some((key, span)) = call
            .arguments
            .first()
            .and_then(|first| first.string.as_ref())
        else {
            continue;
        };
        let kind = path
            .strip_prefix(PREFIX)
            .or_else(|| path.rsplit_once(':').map(|(_, method)| method))
            .unwrap_or_default();
        declared += usize::from(kind != "button" && kind != "notice");

        if key.len() > LONGEST_KEY {
            problems.push(marked(
                source,
                span,
                Severity::Error,
                format!("a setting's key has at most {LONGEST_KEY} bytes"),
            ));
        }

        if declared == MOST_SETTINGS + 1 {
            problems.push(marked(
                source,
                span,
                Severity::Error,
                format!("an addon has at most {MOST_SETTINGS} settings"),
            ));
        }

        match kind {
            "choice" => choice_problems(source, &call.arguments, &mut problems),
            "number" => number_problems(source, &call.arguments, &mut problems),
            _ => {}
        }
    }

    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn messages(source: &str) -> Vec<String> {
        problems(source)
            .into_iter()
            .map(|problem| problem.message)
            .collect()
    }

    #[test]
    fn a_default_must_be_one_of_the_choices() {
        let source = r#"astral.settings.choice("size", t("SIZE"), {
	astral.settings.option("small", t("SMALL")),
	{ value = "large", title = t("LARGE") },
}, "little")"#;
        assert_eq!(
            messages(source),
            ["the default 'little' isn't one of the choices"]
        );
        assert!(messages(&source.replace("\"little\"", "\"large\"")).is_empty());
    }

    #[test]
    fn choices_made_while_running_are_left_alone() {
        assert!(
            messages(r#"local s = astral.settings.section("x") s:choice("a", "A", options, "b")"#)
                .is_empty()
        );
        assert!(
            messages(
                r#"astral.settings.choice("a", "A", { astral.settings.option(first, "x") }, "b")"#
            )
            .is_empty()
        );
    }

    #[test]
    fn a_number_starts_within_its_limits() {
        assert_eq!(
            messages(r#"astral.settings.number("a", "A", { min = 1, max = 5, default = 9 })"#),
            ["the default 9 lies outside min and max"]
        );
        assert_eq!(
            messages(r#"astral.settings.number("a", "A", { min = 5, max = 5 })"#).len(),
            1
        );
        assert!(
            messages(r#"astral.settings.number("a", "A", { min = 1, max = 5, default = 3 })"#)
                .is_empty()
        );
    }

    #[test]
    fn long_keys_and_too_many_settings_are_errors() {
        let long = format!(r#"astral.settings.switch("{}", "A", true)"#, "k".repeat(49));
        assert_eq!(messages(&long).len(), 1);
        let many: String = (0..34)
            .map(|index| format!("astral.settings.switch(\"k{index}\", \"A\", true)\n"))
            .collect();
        assert_eq!(messages(&many).len(), 1);
    }
}
