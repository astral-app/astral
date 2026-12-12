use std::path::{Path, PathBuf};

use astral_tree_sitter_pluto::{Span, errors, highlight, parse};

const PLUTO: &str = r#"local class Counter extends Base
	static count = 0
	fn __construct(start: number = 0)
		self.value = start
	end
end

enum Color begin
	Red,
	Green = 2,
end

$if ASTRAL_ANDROID then
	print("android")
$else
	print("ios")
$end

local counter = new Counter(1)
counter.value += 1
local label = $"count {counter.value}"
local pick = |a, b| -> a ?? b
local safe = counter?.value != nil ? "set" : "unset"
local default = { fn = pick }

switch counter.value do
	case 1, 2:
		print("small")
	default:
		continue
end

for counter as item do
	print(item)
end
"#;

fn spanned<'a>(spans: &'a [Span], source: &str, text: &str) -> Vec<&'a str> {
    spans
        .iter()
        .filter(|span| &source[span.start..span.end] == text)
        .map(|span| span.name)
        .collect()
}

fn sources(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
        let path = entry.path();

        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "lua") {
            found.push(path);
        }
    }
}

#[test]
fn pluto_syntax_parses_without_errors() {
    let tree = parse(PLUTO).unwrap();
    let root = tree.root_node();

    assert!(!root.has_error(), "{}", root.to_sexp());
    for kind in [
        "class_declaration",
        "enum_declaration",
        "compile_time_if_statement",
        "new_expression",
        "compound_assignment_statement",
        "interpolated_string",
        "lambda_expression",
        "ternary_expression",
        "safe_index_expression",
        "switch_statement",
        "default_clause",
        "for_as_clause",
    ] {
        assert!(root.to_sexp().contains(kind), "missing {kind}");
    }
}

#[test]
fn highlights_name_pluto_tokens() {
    let spans = highlight(PLUTO);

    assert_eq!(spanned(&spans, PLUTO, "class"), ["keyword"]);
    assert_eq!(spanned(&spans, PLUTO, "Counter")[0], "type");
    assert_eq!(
        spanned(&spans, PLUTO, "fn"),
        ["keyword.function", "property"]
    );
    assert_eq!(spanned(&spans, PLUTO, "start")[0], "variable.parameter");
    assert_eq!(spanned(&spans, PLUTO, "self"), ["variable.builtin"]);
    assert_eq!(spanned(&spans, PLUTO, "$if"), ["keyword.conditional"]);
    assert!(
        spanned(&spans, PLUTO, "print")
            .iter()
            .all(|name| *name == "function.builtin")
    );
    assert_eq!(spanned(&spans, PLUTO, "+="), ["operator"]);
    assert!(spanned(&spans, PLUTO, "{").contains(&"punctuation.special"));
}

#[test]
fn every_addon_parses() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/addons");
    let mut found = Vec::new();
    sources(&root, &mut found);
    assert!(found.len() > 100);

    let failing: Vec<String> = found
        .iter()
        .filter(|path| !errors(&std::fs::read_to_string(path).unwrap()).is_empty())
        .map(|path| path.display().to_string())
        .collect();

    assert!(failing.is_empty(), "{failing:#?}");
}

#[test]
fn block_strings_and_comments_match_their_level() {
    let source = "--[==[ a ]] still ]=] comment ]==]\nlocal text = [=[ x ]] y ]=]\nlocal plain = [[z]]\n--[[ ]]\n";
    let tree = parse(source).unwrap();
    let root = tree.root_node();
    let tree_text = root.to_sexp();

    assert!(!root.has_error(), "{tree_text}");
    assert_eq!(
        tree_text.matches("(comment content").count(),
        2,
        "{tree_text}"
    );
    assert_eq!(
        tree_text.matches("(string content").count(),
        2,
        "{tree_text}"
    );

    let broken = parse("local text = [==[ never closed ]=]\n").unwrap();
    assert!(broken.root_node().has_error());
}
