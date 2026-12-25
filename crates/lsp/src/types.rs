use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use astral_lint::lint::{Problem, Severity};
use astral_lint::signatures::{Signature, hint_kinds};

use crate::analysis::{Analysis, Call, SymbolKind, Value, analyse};
use crate::infer::{ReadModule, certain_problems};

type Kinds = BTreeSet<&'static str>;

pub fn sdk_signatures() -> &'static BTreeMap<String, Signature> {
    static SIGNATURES: OnceLock<BTreeMap<String, Signature>> = OnceLock::new();

    SIGNATURES.get_or_init(|| {
        astral_lint::signatures::parse(crate::sdk_source())
            .into_iter()
            .map(|signature| (format!("astral.{}", signature.path), signature))
            .collect()
    })
}

fn literal_kind(kind: &'static str) -> &'static str {
    match kind {
        "integer" => "number",
        other => other,
    }
}

fn value_kinds(
    analysis: &Analysis,
    value: &Value,
    signatures: &BTreeMap<String, Signature>,
) -> Option<Kinds> {
    match value {
        Value::Literal(kind) => Some(Kinds::from([literal_kind(kind)])),
        Value::Function(_) => Some(Kinds::from(["function"])),
        Value::Call(path) => match path.strip_suffix("()") {
            Some(function) => signatures.get(function)?.returns.clone(),
            None => signatures
                .contains_key(path)
                .then(|| Kinds::from(["function"])),
        },
        Value::Symbol(symbol) => {
            let symbol = analysis.symbols.get(*symbol)?;

            match (&symbol.hint, symbol.kind) {
                (Some(hint), _) => hint_kinds(hint),
                (None, SymbolKind::Function) => Some(Kinds::from(["function"])),
                (None, _) => None,
            }
        }
        _ => None,
    }
}

fn listed(kinds: &Kinds) -> String {
    kinds.iter().copied().collect::<Vec<_>>().join(" or ")
}

fn line_of(source: &str, offset: usize) -> usize {
    source[..offset.min(source.len())].matches('\n').count() + 1
}

fn warning(source: &str, offset: usize, message: String) -> Problem {
    Problem::new(line_of(source, offset), Severity::Warning, message)
}

fn declaration_problems(
    source: &str,
    analysis: &Analysis,
    signatures: &BTreeMap<String, Signature>,
) -> Vec<Problem> {
    analysis
        .symbols
        .iter()
        .filter(|symbol| symbol.kind == SymbolKind::Local)
        .filter_map(|symbol| {
            let hint = symbol.hint.as_deref()?;
            let expected = hint_kinds(hint)?;
            let given = value_kinds(analysis, &symbol.value, signatures)?;

            expected.is_disjoint(&given).then(|| {
                warning(
                    source,
                    symbol.definition.start,
                    format!(
                        "'{}' is declared {hint} but is given {}",
                        symbol.name,
                        listed(&given)
                    ),
                )
            })
        })
        .collect()
}

struct Expected {
    target: String,
    parameters: Vec<(String, Option<Kinds>)>,
    literals_checked_elsewhere: bool,
}

fn expected_parameters(
    analysis: &Analysis,
    call: &Call,
    signatures: &BTreeMap<String, Signature>,
) -> Option<Expected> {
    let target = analysis.call_target(call);

    if target.contains(':') {
        return None;
    }

    if let Some(signature) = signatures.get(&target) {
        return Some(Expected {
            parameters: signature
                .params
                .iter()
                .map(|param| (param.name.clone(), param.kinds.clone()))
                .collect(),
            target,
            literals_checked_elsewhere: true,
        });
    }

    let symbol = analysis.symbols.get(call.symbol?)?;

    let Value::Function(names) = &symbol.value else {
        return None;
    };

    Some(Expected {
        parameters: names
            .iter()
            .zip(
                symbol
                    .parameter_hints
                    .iter()
                    .chain(std::iter::repeat(&None)),
            )
            .map(|(name, hint)| (name.clone(), hint.as_deref().and_then(hint_kinds)))
            .collect(),
        target,
        literals_checked_elsewhere: false,
    })
}

fn call_problems(
    source: &str,
    analysis: &Analysis,
    signatures: &BTreeMap<String, Signature>,
) -> Vec<Problem> {
    let mut problems = Vec::new();

    for call in &analysis.calls {
        let Some(expected) = expected_parameters(analysis, call, signatures) else {
            continue;
        };

        for (index, (argument, (name, kinds))) in
            call.arguments.iter().zip(&expected.parameters).enumerate()
        {
            if name == "..." {
                break;
            }

            if expected.literals_checked_elsewhere && !matches!(argument.value, Value::Symbol(_)) {
                continue;
            }

            let (Some(kinds), Some(given)) =
                (kinds, value_kinds(analysis, &argument.value, signatures))
            else {
                continue;
            };

            if kinds.is_disjoint(&given) {
                problems.push(warning(
                    source,
                    argument.span.start,
                    format!(
                        "{}: argument {} '{name}' expects {}, got {} from '{}'",
                        expected.target,
                        index + 1,
                        listed(kinds),
                        listed(&given),
                        argument.text
                    ),
                ));
            }
        }
    }

    problems
}

pub fn type_problems(source: &str, modules: ReadModule) -> Vec<Problem> {
    let analysis = analyse(source);
    let signatures = sdk_signatures();
    let mut problems = declaration_problems(source, &analysis, signatures);
    problems.extend(call_problems(source, &analysis, signatures));
    problems.extend(certain_problems(source, modules));
    problems.sort_by_key(|problem| problem.line);
    problems
}
