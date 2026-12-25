use astral_lint::lint::{Fix, Problem, Severity};
use astral_lint::suggest::{closest, question};
use astral_pluto::{Warning, WarningKind};

use crate::complete::Visible;
use crate::library::GLOBALS;

const SUGGESTIONS: usize = 10;

fn problem(source: &str, warning: &Warning) -> Problem {
    match warning.name {
        Some([start, end]) if source.get(start..end).is_some_and(|name| !name.is_empty()) => {
            Problem::marking(
                source,
                start,
                end,
                Severity::Warning,
                warning.message.clone(),
            )
        }
        _ => {
            let line = usize::try_from(warning.line).unwrap_or(1);
            Problem::new(line, Severity::Warning, warning.message.clone())
        }
    }
}

fn with_suggestion(problem: Problem, source: &str, visible: &Visible, name: [usize; 2]) -> Problem {
    let [start, end] = name;
    let locals = visible.names_at(start);
    let known = locals.iter().map(String::as_str).chain(GLOBALS);
    let Some(meant) = source
        .get(start..end)
        .and_then(|written| closest(written, known))
    else {
        return problem;
    };

    Problem {
        message: format!("{}{}", problem.message, question(meant)),
        ..problem
    }
    .with_fix(Fix {
        start,
        end,
        replacement: meant.to_owned(),
        title: None,
    })
}

/// The compiler's warnings as the editor shows them, with the name that a misspelled one is
/// closest to.
pub fn problems(source: &str, warnings: &[Warning]) -> Vec<Problem> {
    let visible = Visible::of(source);
    let mut suggested = 0;

    warnings
        .iter()
        .map(|warning| {
            let problem = problem(source, warning);

            match warning.name {
                Some(name)
                    if warning.kind == WarningKind::Undeclared && suggested < SUGGESTIONS =>
                {
                    suggested += 1;
                    with_suggestion(problem, source, &visible, name)
                }
                _ => problem,
            }
        })
        .collect()
}
