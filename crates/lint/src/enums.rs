use crate::mask::masked;

pub const LITERAL_ENUMS: &[&str] = &["DispatchType"];

pub struct EnumLiteral {
    pub value: String,
    pub member: String,
}

pub struct LiteralFinding {
    pub line: usize,
    pub literal: String,
    pub member: String,
}

fn enum_header(line: &str) -> Option<&str> {
    line.strip_prefix("---@enum astral.").map(str::trim)
}

fn member_entry(line: &str) -> Option<(&str, &str)> {
    let (member, value) = line.trim().trim_end_matches(',').split_once(" = ")?;
    let value = value.strip_prefix('"')?.strip_suffix('"')?;
    Some((member, value))
}

pub fn sdk_literals(sdk: &str, enums: &[&str]) -> Vec<EnumLiteral> {
    let mut literals = Vec::new();
    let mut current: Option<&str> = None;

    for line in sdk.lines() {
        if let Some(name) = enum_header(line) {
            current = enums.contains(&name).then_some(name);
            continue;
        }

        let Some(name) = current else { continue };

        if line.starts_with('}') {
            current = None;
        } else if let Some((member, value)) = member_entry(line) {
            literals.push(EnumLiteral {
                value: value.to_owned(),
                member: format!("astral.{name}.{member}"),
            });
        }
    }

    literals
}

fn quoted_spans(source: &str) -> Vec<(usize, usize)> {
    let values = masked(source).values.into_bytes();
    let bytes = source.as_bytes();
    let mut spans = Vec::new();
    let mut index = 0;

    while index < values.len() {
        if values[index] == b'x'
            && bytes[index] == b'"'
            && (index == 0 || values[index - 1] != b'x')
        {
            let end = (index..values.len())
                .find(|at| values[*at] != b'x')
                .unwrap_or(values.len());
            spans.push((index, end));
            index = end;
        } else {
            index += 1;
        }
    }

    spans
}

pub fn literal_findings(source: &str, literals: &[EnumLiteral]) -> Vec<LiteralFinding> {
    quoted_spans(source)
        .into_iter()
        .filter_map(|(start, end)| {
            let text = source.get(start..end)?;
            let inner = text.strip_prefix('"')?.strip_suffix('"')?;
            let found = literals.iter().find(|literal| literal.value == inner)?;
            Some(LiteralFinding {
                line: source[..start].matches('\n').count() + 1,
                literal: inner.to_owned(),
                member: found.member.clone(),
            })
        })
        .collect()
}
