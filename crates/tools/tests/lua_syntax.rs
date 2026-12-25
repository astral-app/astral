use std::path::{Path, PathBuf};

use astral_lint::format::indented;
use astral_lint::syntax::lexer::{Kind, tokenize};
use astral_lint::syntax::tree::{Block, Statement};
use astral_lint::syntax::{parse, print};

fn uses_platform_constants(path: &Path) -> bool {
    let source = std::fs::read_to_string(path).unwrap_or_default();
    source.contains("ASTRAL_IOS") || source.contains("ASTRAL_ANDROID")
}

fn plugin_sources() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/addons/plugins");
    let mut found = Vec::new();
    let mut pending = vec![root];

    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory).expect("plugin folder") {
            let path = entry.expect("entry").path();
            let tests = path.file_name().is_some_and(|name| name == "tests");

            if path.is_dir() && !tests {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "lua")
                && !uses_platform_constants(&path)
            {
                found.push(path);
            }
        }
    }

    found.sort();

    found
}

fn code_tokens(source: &str) -> Vec<String> {
    let tokens = tokenize(source).expect("tokens");
    let texts: Vec<String> = tokens
        .iter()
        .filter(|token| token.kind != Kind::End)
        .map(|token| {
            if token.text == "function" {
                "fn".to_owned()
            } else {
                token.text.clone()
            }
        })
        .collect();

    texts
        .iter()
        .enumerate()
        .filter(|(index, text)| {
            let next = texts.get(index + 1).map(String::as_str);
            !(matches!(text.as_str(), "," | ";") && matches!(next, Some("}")))
                && text.as_str() != ";"
        })
        .map(|(_, text)| text.clone())
        .collect()
}

fn comment_count(source: &str) -> usize {
    tokenize(source)
        .expect("tokens")
        .iter()
        .map(|token| token.comments.len())
        .sum()
}

fn without_spans(block: &mut Block) {
    let json = serde_json::to_string(block).expect("json");
    let mut value: serde_json::Value = serde_json::from_str(&json).expect("value");
    strip(&mut value);
    *block = serde_json::from_value(value).expect("block");
}

fn strip(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            map.remove("span");
            map.values_mut().for_each(strip);
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(strip),
        _ => {}
    }
}

#[test]
fn every_plugin_reprints_from_its_spans_with_only_its_indentation_put_right() {
    let mut failures = Vec::new();

    for path in plugin_sources() {
        let source = std::fs::read_to_string(&path).expect("source");

        let block = match parse(&source) {
            Ok(block) => block,
            Err(error) => {
                failures.push(format!("{}: {error}", path.display()));
                continue;
            }
        };

        if print(&block, Some(&source)) != indented(&source) {
            failures.push(format!("{}: span reprint differs", path.display()));
        }
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_plugin_prints_canonically_with_the_same_code_and_comments() {
    let mut failures = Vec::new();

    for path in plugin_sources() {
        let source = std::fs::read_to_string(&path).expect("source");

        let Ok(mut block) = parse(&source) else {
            continue;
        };

        let printed = print(&block, None);

        if code_tokens(&printed) != code_tokens(&source) {
            failures.push(format!("{}: tokens differ", path.display()));
            continue;
        }

        if comment_count(&printed) != comment_count(&source) {
            failures.push(format!("{}: comments differ", path.display()));
            continue;
        }

        let mut reparsed = parse(&printed).expect("reparse");
        without_spans(&mut block);
        without_spans(&mut reparsed);

        if reparsed != block {
            failures.push(format!("{}: tree differs after reprint", path.display()));
        }
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_statement_without_a_span_prints_canonically_among_kept_ones() {
    let source = "local a = 1\nif a then\n\tprint(  a  )\nend\n";
    let mut block = parse(source).expect("parse");
    let edited: &mut Statement = &mut block.statements[1];
    edited.span = None;
    assert_eq!(
        print(&block, Some(source)),
        "local a = 1\nif a then\n\tprint(  a  )\nend\n"
    );
}
