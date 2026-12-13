use std::collections::BTreeMap;

use regex::Regex;

use crate::analysis::{Analysis, OutlineItem, OutlineKind, Span, SymbolKind, Value};

#[derive(Clone, Debug, Default)]
pub struct SdkSignature {
    pub parameters: Vec<String>,
    pub returns: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HintKind {
    Type,
    Parameter,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    pub offset: usize,
    pub label: String,
    pub kind: HintKind,
}

pub fn sdk_signatures(sdk: &str) -> BTreeMap<String, SdkSignature> {
    let function =
        Regex::new(r"^function (astral(?:\.\w+)*)[.:](\w+)\(([^)]*)\)").expect("function pattern");
    let returns = Regex::new(r"^---@return\s+(\S+)").expect("return pattern");
    let lines: Vec<&str> = sdk.split('\n').collect();
    let mut signatures = BTreeMap::new();

    for (index, line) in lines.iter().enumerate() {
        let Some(found) = function.captures(line) else {
            continue;
        };
        let parameters = found[3]
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect();
        let returned = lines[..index]
            .iter()
            .rev()
            .take_while(|line| line.starts_with("---"))
            .find_map(|line| returns.captures(line).map(|found| found[1].to_owned()));

        signatures.insert(
            format!("{}.{}", &found[1], &found[2]),
            SdkSignature {
                parameters,
                returns: returned,
            },
        );
    }

    signatures
}

fn resolved_value(analysis: &Analysis, mut value: Value) -> Value {
    for _ in 0..analysis.symbols.len() {
        match value {
            Value::Symbol(symbol) => value = analysis.symbols[symbol].value.clone(),
            other => return other,
        }
    }

    Value::Unknown
}

fn type_label(
    analysis: &Analysis,
    value: &Value,
    sdk: &BTreeMap<String, SdkSignature>,
) -> Option<String> {
    match resolved_value(analysis, value.clone()) {
        Value::Call(path) => {
            let function = path.strip_suffix("()")?;
            sdk.get(function)?.returns.clone()
        }
        Value::Module(module) => Some(format!("module {module}")),
        _ => None,
    }
}

fn parameters_of(
    analysis: &Analysis,
    call: &crate::analysis::Call,
    sdk: &BTreeMap<String, SdkSignature>,
) -> Vec<String> {
    let target = analysis.call_target(call);

    if let Some(signature) = sdk.get(&target.replace(':', ".")) {
        return signature.parameters.clone();
    }

    call.symbol
        .map(|symbol| resolved_value(analysis, Value::Symbol(symbol)))
        .and_then(|value| match value {
            Value::Function(parameters) => Some(parameters),
            _ => None,
        })
        .unwrap_or_default()
}

pub fn inlay_hints(
    analysis: &Analysis,
    sdk: &BTreeMap<String, SdkSignature>,
    range: Span,
) -> Vec<Hint> {
    let mut hints = Vec::new();

    for symbol in &analysis.symbols {
        if symbol.kind != SymbolKind::Local || !range.contains(symbol.definition.end) {
            continue;
        }
        if let Some(label) = type_label(analysis, &symbol.value, sdk) {
            hints.push(Hint {
                offset: symbol.definition.end,
                label: format!(": {label}"),
                kind: HintKind::Type,
            });
        }
    }

    for call in &analysis.calls {
        let parameters = parameters_of(analysis, call, sdk);

        for (argument, parameter) in call.arguments.iter().zip(&parameters) {
            if parameter == "..." {
                break;
            }
            if !range.contains(argument.span.start) || argument.text == *parameter {
                continue;
            }
            hints.push(Hint {
                offset: argument.span.start,
                label: format!("{parameter}:"),
                kind: HintKind::Parameter,
            });
        }
    }

    hints.sort_by_key(|hint| hint.offset);
    hints
}

pub const SYMBOL_FUNCTION: u8 = 12;
pub const SYMBOL_METHOD: u8 = 6;
pub const SYMBOL_VARIABLE: u8 = 13;

pub fn symbol_kind(kind: OutlineKind) -> u8 {
    match kind {
        OutlineKind::Function => SYMBOL_FUNCTION,
        OutlineKind::Method => SYMBOL_METHOD,
        OutlineKind::Variable => SYMBOL_VARIABLE,
    }
}

pub fn flatten(items: &[OutlineItem]) -> Vec<(usize, &OutlineItem)> {
    let mut flat = Vec::new();
    visit(items, 0, &mut flat);
    flat
}

fn visit<'a>(items: &'a [OutlineItem], depth: usize, flat: &mut Vec<(usize, &'a OutlineItem)>) {
    for item in items {
        flat.push((depth, item));
        visit(&item.children, depth + 1, flat);
    }
}
