use astral_lint::syntax::lexer::{Kind, Token, tokenize};
use serde_json::Value;

const COMPARISONS: [&str; 3] = ["==", "~=", "!="];

struct Edit {
    start: usize,
    end: usize,
    text: String,
}

fn is_platform(expression: &Value) -> bool {
    expression["kind"] == "member"
        && expression["name"] == "platform"
        && expression["object"]["kind"] == "name"
        && expression["object"]["name"] == "astral"
}

fn is_platform_test(condition: &Value) -> bool {
    let compares = condition["kind"] == "binary"
        && COMPARISONS
            .iter()
            .any(|operator| condition["operator"] == *operator);
    let (left, right) = (&condition["left"], &condition["right"]);

    compares
        && ((is_platform(left) && right["kind"] == "string")
            || (is_platform(right) && left["kind"] == "string"))
}

fn span_of(value: &Value) -> Option<(usize, usize)> {
    let span = value["span"].as_array()?;

    Some((
        span.first()?.as_u64()? as usize,
        span.get(1)?.as_u64()? as usize,
    ))
}

fn body_spans(statement: &Value) -> Vec<(usize, usize)> {
    let branches = statement["branches"].as_array().into_iter().flatten();
    let bodies = branches
        .map(|branch| &branch["body"])
        .chain(std::iter::once(&statement["otherwise"]));

    bodies
        .flat_map(|body| body["statements"].as_array().into_iter().flatten())
        .filter_map(span_of)
        .collect()
}

fn platform_if(statement: &Value) -> bool {
    statement["kind"] == "if"
        && statement["branches"].as_array().is_some_and(|branches| {
            branches
                .iter()
                .all(|branch| is_platform_test(&branch["condition"]))
        })
}

fn preprocessor_edits(statement: &Value, tokens: &[Token]) -> Vec<Edit> {
    let Some((start, end)) = span_of(statement) else {
        return Vec::new();
    };

    let nested = body_spans(statement);

    let outside = |token: &&Token| {
        !nested
            .iter()
            .any(|(from, to)| *from <= token.start && token.start < *to)
    };

    let keywords = tokens
        .iter()
        .filter(|token| token.kind == Kind::Keyword && start <= token.start && token.end <= end)
        .filter(outside);
    let mut edits: Vec<Edit> = keywords
        .filter(|token| matches!(token.text.as_str(), "if" | "elseif" | "else"))
        .filter(|token| token.text != "if" || token.start == start)
        .map(|token| Edit {
            start: token.start,
            end: token.end,
            text: format!("${}", token.text),
        })
        .collect();

    edits.push(Edit {
        start: end - "end".len(),
        end,
        text: "$end".into(),
    });

    edits
}

fn collect_ifs(value: &Value, tokens: &[Token], edits: &mut Vec<Edit>) {
    match value {
        Value::Object(map) => {
            if platform_if(value) {
                edits.extend(preprocessor_edits(value, tokens));
            }

            for child in map.values() {
                collect_ifs(child, tokens, edits);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_ifs(item, tokens, edits);
            }
        }
        _ => {}
    }
}

fn platform_reads(tokens: &[Token], platform: &str) -> Vec<Edit> {
    tokens
        .windows(3)
        .filter(|window| {
            window[0].kind == Kind::Name
                && window[0].text == "astral"
                && window[1].text == "."
                && window[2].kind == Kind::Name
                && window[2].text == "platform"
        })
        .map(|window| Edit {
            start: window[0].start,
            end: window[2].end,
            text: format!("\"{platform}\""),
        })
        .collect()
}

fn platform_edits(text: &str, platform: &str) -> Option<Vec<Edit>> {
    let tokens = tokenize(text).ok()?;
    let tree = serde_json::to_value(astral_lint::syntax::parse(text).ok()?).ok()?;
    let mut edits = platform_reads(&tokens, platform);
    collect_ifs(&tree, &tokens, &mut edits);
    edits.sort_by_key(|edit| edit.start);

    Some(edits)
}

pub fn fold(source: &[u8], platform: &str) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(source) else {
        return source.to_vec();
    };

    if !text.contains(astral_core::lua::platform_constants::PLATFORM_FIELD) {
        return source.to_vec();
    }

    let Some(edits) = platform_edits(text, platform) else {
        return source.to_vec();
    };

    let mut output = Vec::with_capacity(source.len());
    let mut copied = 0;

    for edit in edits {
        output.extend_from_slice(&source[copied..edit.start]);
        output.extend_from_slice(edit.text.as_bytes());
        copied = edit.end;
    }

    output.extend_from_slice(&source[copied..]);

    output
}
