const ARROW: &str = "->";
const NO_ARROW: &str = "Write an input, then ->, then the answer you want.";
const NO_INPUT: &str = "Write an input before the ->.";
const NO_ANSWER: &str = "Write the answer you want after the ->.";
const WORDS: [&str; 3] = ["true", "false", "nil"];
const LONG_OPEN: &str = "[[";
const LONG_CLOSE: &str = "]]";

/// One input with the answer it should give, both as Lua.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Example {
    pub arguments: Vec<String>,
    pub wanted: Vec<String>,
}

pub fn quoted_length(text: &str) -> Option<usize> {
    if text.starts_with(LONG_OPEN) {
        return Some(
            text.find(LONG_CLOSE)
                .map_or(text.len(), |end| end + LONG_CLOSE.len()),
        );
    }

    let quote = text.chars().next().filter(|first| "\"'".contains(*first))?;
    let mut escaped = false;

    for (index, letter) in text.char_indices().skip(1) {
        if escaped {
            escaped = false;
        } else if letter == '\\' {
            escaped = true;
        } else if letter == quote {
            return Some(index + 1);
        }
    }

    Some(text.len())
}

/// Splits at `separator` where it is in no text and no brackets.
fn split_outside<'a>(text: &'a str, separator: &str) -> Vec<&'a str> {
    let (mut parts, mut start, mut index, mut depth) = (Vec::new(), 0, 0, 0);

    while let Some(letter) = text[index..].chars().next() {
        if let Some(length) = quoted_length(&text[index..]) {
            index += length;
            continue;
        }

        if depth == 0 && text[index..].starts_with(separator) {
            parts.push(&text[start..index]);
            index += separator.len();
            start = index;
            continue;
        }

        match letter {
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' => depth -= 1,
            _ => {}
        }

        index += letter.len_utf8();
    }

    parts.push(&text[start..]);

    parts
}

fn is_bare_word(value: &str) -> bool {
    value
        .chars()
        .next()
        .is_some_and(|first| first.is_alphabetic() || first == '_')
        && value
            .chars()
            .all(|letter| letter.is_alphanumeric() || letter == '_')
        && !WORDS.contains(&value)
}

fn values(text: &str, missing: &str) -> Result<Vec<String>, String> {
    if text.trim().is_empty() {
        return Err(missing.to_owned());
    }

    split_outside(text, ",")
        .into_iter()
        .map(|value| {
            let value = value.trim();

            if value.is_empty() {
                Err("There is a comma without a value next to it.".to_owned())
            } else if is_bare_word(value) {
                Err(format!("Put text in quotes: \"{value}\"."))
            } else {
                Ok(value.to_owned())
            }
        })
        .collect()
}

fn example(line: &str) -> Result<Example, String> {
    let sides = split_outside(line, ARROW);

    let [input, answer] = sides.as_slice() else {
        return Err(NO_ARROW.to_owned());
    };

    Ok(Example {
        arguments: values(input, NO_INPUT)?,
        wanted: values(answer, NO_ANSWER)?,
    })
}

/// Reads one example per line, such as `"a,b", "," -> { "a", "b" }`.
pub fn examples(text: &str) -> Result<Vec<Example>, String> {
    let examples: Vec<Example> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(example)
        .collect::<Result<_, _>>()?;

    let Some(first) = examples.first() else {
        return Err(NO_ARROW.to_owned());
    };

    let arguments = first.arguments.len();

    if examples
        .iter()
        .any(|example| example.arguments.len() != arguments)
    {
        return Err("Every example needs the same number of inputs.".to_owned());
    }

    Ok(examples)
}
