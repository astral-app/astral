use crate::effects::{Modules, SlowDraw, slow_draws};
use crate::lint::{Problem, Severity};

pub fn findings(source: &str) -> Vec<SlowDraw> {
    findings_with(source, &|_| None)
}

pub fn findings_with(source: &str, modules: Modules) -> Vec<SlowDraw> {
    let mut found = slow_draws(source, modules);
    found.retain(|finding| finding.is_certain);
    found
}

pub fn problem(finding: &SlowDraw) -> Problem {
    let SlowDraw {
        call, registrar, ..
    } = finding;
    let through = if finding.through.is_empty() {
        String::new()
    } else {
        format!(", through {}", finding.through.join(" and "))
    };

    if finding.is_certain {
        Problem::new(
            finding.line,
            Severity::Warning,
            format!(
                "{call} runs on every redraw inside {registrar}{through}; read it once outside, or cache it"
            ),
        )
    } else {
        Problem::new(
            finding.line,
            Severity::Info,
            format!(
                "{call} can run on a redraw inside {registrar}{through}; make sure it runs only once"
            ),
        )
    }
}

pub fn further_problems(source: &str, modules: Modules) -> Vec<Problem> {
    let known = findings(source);

    slow_draws(source, modules)
        .iter()
        .filter(|finding| !known.contains(finding))
        .map(problem)
        .collect()
}
