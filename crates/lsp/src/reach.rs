use astral_lint::effects::{Reach, Use};

const MOST_UNKNOWN: usize = 6;

fn place(used: &Use) -> String {
    let file = used
        .module
        .as_ref()
        .map(|module| format!(" of `{module}`"))
        .unwrap_or_default();
    let through = if used.through.is_empty() {
        String::new()
    } else {
        format!(", through {}", used.through.join(" > "))
    };

    format!("`{}` on line {}{file}{through}", used.call, used.line)
}

fn section(title: &str, uses: &[Use]) -> Option<String> {
    if uses.is_empty() {
        return None;
    }

    let lines: Vec<String> = uses
        .iter()
        .map(|used| format!("- {}: {}", used.effect, place(used)))
        .collect();

    Some(format!("**{title}**\n{}", lines.join("\n")))
}

fn unknown(reach: &Reach) -> Option<String> {
    let mut names: Vec<String> = reach
        .unknown
        .iter()
        .take(MOST_UNKNOWN)
        .map(|text| format!("`{text}`"))
        .collect();
    let left = reach.unknown.len().saturating_sub(MOST_UNKNOWN);

    if left > 0 {
        names.push(format!("{left} more"));
    }

    (!names.is_empty()).then(|| {
        format!(
            "**Unknown**\n\nCan't follow {}, which may do more.",
            names.join(", ")
        )
    })
}

pub fn reach_text(reach: &Reach) -> String {
    let sections: Vec<String> = [
        section("Uses", &reach.now),
        section("Uses later", &reach.later),
        unknown(reach),
    ]
    .into_iter()
    .flatten()
    .collect();

    if sections.is_empty() {
        "Uses nothing that needs a permission, and draws nothing again.".to_owned()
    } else {
        sections.join("\n\n")
    }
}
