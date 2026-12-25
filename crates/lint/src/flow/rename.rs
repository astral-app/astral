use serde_json::Value;

use crate::analysis::{Analysis, Span, SymbolKind, analyse};
use crate::syntax::lexer::is_keyword;

/// The statement and the binding a pointer to a local's name is about.
pub fn binding(pointer: &str) -> Option<(&str, usize)> {
    let (statement, rest) = pointer.rsplit_once("/bindings/")?;
    let index = rest.strip_suffix("/name")?.parse().ok()?;
    Some((statement, index))
}

fn check(name: &str) -> Result<(), String> {
    let mut symbols = name.chars();
    let letter = |symbol: char| symbol.is_ascii_alphabetic() || symbol == '_';
    let valid = symbols.next().is_some_and(letter)
        && symbols.all(|symbol| letter(symbol) || symbol.is_ascii_digit());

    if !valid {
        return Err(format!(
            "“{name}” can't be a name. Start with a letter and use only letters, digits and _."
        ));
    }

    if is_keyword(name) {
        return Err(format!(
            "“{name}” is a word Lua uses itself, so pick another name."
        ));
    }

    Ok(())
}

fn wiring(analysis: &Analysis) -> (usize, Vec<usize>) {
    let references = analysis
        .references
        .iter()
        .map(|reference| reference.symbol)
        .collect();

    (analysis.symbols.len(), references)
}

fn replaced(source: &str, spans: &[Span], name: &str) -> String {
    let mut text = String::with_capacity(source.len());
    let mut from = 0;

    for span in spans {
        text.push_str(&source[from..span.start]);
        text.push_str(name);
        from = span.end;
    }

    text.push_str(&source[from..]);
    text
}

/// Renames the local a statement makes, and every use of it.
pub fn local(source: &str, statement: &Value, index: usize, name: &str) -> Result<String, String> {
    check(name)?;

    let gone = || "This value isn't in the code anymore.".to_owned();
    let old = statement["bindings"][index]["name"]
        .as_str()
        .ok_or_else(gone)?;
    let offset = |at: usize| usize::try_from(statement["span"][at].as_u64()?).ok();
    let (start, end) = offset(0).zip(offset(1)).ok_or_else(gone)?;
    let analysis = analyse(source);
    let symbol = (0..analysis.symbols.len())
        .filter(|&at| {
            let symbol = &analysis.symbols[at];
            symbol.name == old
                && matches!(symbol.kind, SymbolKind::Local | SymbolKind::Function)
                && (start..end).contains(&symbol.definition.start)
        })
        .min_by_key(|&at| analysis.symbols[at].definition.start)
        .ok_or_else(gone)?;
    let mut spans = analysis.occurrences(symbol);

    spans.sort_by_key(|span| span.start);
    spans.dedup();

    let renamed = replaced(source, &spans, name);

    if wiring(&analyse(&renamed)) == wiring(&analysis) {
        Ok(renamed)
    } else {
        Err(format!(
            "“{name}” is already used for something else here, so pick another name."
        ))
    }
}
