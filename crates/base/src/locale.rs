use crate::locale_format::plural_category;

fn language_of(locale: &str) -> &str {
    locale.split('-').next().unwrap_or(locale)
}

pub fn best_locale(available: &[String], preferred: &[String]) -> Option<String> {
    let mut wanted: Vec<String> = Vec::new();

    for language in preferred {
        wanted.push(language.clone());
        wanted.push(language_of(language).to_owned());
    }

    wanted.extend(["en-US", "en-GB", "en"].map(str::to_owned));

    for candidate in &wanted {
        if let Some(found) = available
            .iter()
            .find(|locale| locale.eq_ignore_ascii_case(candidate))
        {
            return Some(found.clone());
        }

        if let Some(found) = available
            .iter()
            .find(|locale| language_of(locale).eq_ignore_ascii_case(candidate))
        {
            return Some(found.clone());
        }
    }

    None
}

fn matching_brace(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;

    for (offset, character) in text[open..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;

                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }

    None
}

fn plural_choices(body: &str) -> Vec<(String, String)> {
    let mut choices = Vec::new();
    let mut rest = body;

    while let Some(open) = rest.find('{') {
        let selector = rest[..open].trim().to_owned();

        let Some(close) = matching_brace(rest, open) else {
            break;
        };

        choices.push((selector, rest[open + 1..close].to_owned()));
        rest = &rest[close + 1..];
    }

    choices
}

fn plural_choice(locale: &str, choices: &[(String, String)], count: &str) -> Option<String> {
    let exact = choices
        .iter()
        .find(|(selector, _)| selector.strip_prefix('=') == Some(count));
    let category = count
        .parse::<f64>()
        .map_or("other", |number| plural_category(locale, number));
    let chosen = exact
        .or_else(|| choices.iter().find(|(selector, _)| selector == category))
        .or_else(|| choices.iter().find(|(selector, _)| selector == "other"))?;

    Some(chosen.1.replace('#', count))
}

fn expand_plurals(locale: &str, text: &str, values: &[(String, String)]) -> String {
    let mut output = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(open) = rest.find('{') {
        let Some(close) = matching_brace(rest, open) else {
            break;
        };

        let inner = &rest[open + 1..close];
        let mut parts = inner.splitn(3, ',');
        let (name, kind, body) = (parts.next(), parts.next(), parts.next());

        let expanded = match (name, kind, body) {
            (Some(name), Some(kind), Some(body)) if kind.trim() == "plural" => values
                .iter()
                .find(|(key, _)| key == name.trim())
                .and_then(|(_, count)| plural_choice(locale, &plural_choices(body), count)),
            _ => None,
        };

        output.push_str(&rest[..open]);

        match expanded {
            Some(chosen) => output.push_str(&expand_plurals(locale, &chosen, values)),
            None => output.push_str(&rest[open..=close]),
        }

        rest = &rest[close + 1..];
    }

    output.push_str(rest);

    output
}

pub fn fill_placeholders(locale: &str, text: &str, values: &[(String, String)]) -> String {
    let mut text = expand_plurals(locale, text, values);

    for (name, value) in values {
        let token = format!("{{{name}}}");
        let mut at = 0;

        while let Some(found) = text[at..].find(&token) {
            let start = at + found;
            text.replace_range(start..start + token.len(), value);
            at = start + value.len();
        }
    }

    text
}
