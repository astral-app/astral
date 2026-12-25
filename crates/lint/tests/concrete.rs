use std::path::{Path, PathBuf};

use astral_lint::syntax::concrete::{Span, TokenKind, errors, highlight, parse, tokens};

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
    let tree = parse(PLUTO);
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
fn every_prefix_of_an_addon_parses_and_highlights() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/addons");
    let mut found = Vec::new();
    sources(&root, &mut found);

    for path in found.iter().take(12) {
        let source = std::fs::read_to_string(path).unwrap();
        let cuts = (0..source.len())
            .step_by(97)
            .filter(|cut| source.is_char_boundary(*cut));

        for cut in cuts {
            let prefix = &source[..cut];
            let tree = parse(prefix);

            assert_eq!(tree.root_node().end_byte(), prefix.len());
            assert!(
                highlight(prefix)
                    .iter()
                    .all(|span| span.end <= prefix.len())
            );
        }
    }
}

#[test]
fn block_strings_and_comments_match_their_level() {
    let source = "--[==[ a ]] still ]=] comment ]==]\nlocal text = [=[ x ]] y ]=]\nlocal plain = [[z]]\n--[[ ]]\n";
    let tree = parse(source);
    let root = tree.root_node();
    let tree_text = root.to_sexp();

    assert!(!root.has_error(), "{tree_text}");
    assert_eq!(tree.comments().len(), 2, "{tree_text}");
    assert_eq!(
        tree_text
            .matches("(string content: (string_content)")
            .count(),
        2,
        "{tree_text}"
    );

    assert!(!errors("local text = [==[ never closed ]=]\n").is_empty());
}

#[test]
fn unfinished_code_still_gives_a_tree() {
    let source = "local fn greet(name)\n\tprint($\"hi {name}\")\n\tlocal x = \n";
    let tree = parse(source);
    let root = tree.root_node();

    assert!(root.has_error());
    assert!(
        root.to_sexp().contains("function_declaration"),
        "{}",
        root.to_sexp()
    );
    assert!(
        root.to_sexp().contains("interpolation"),
        "{}",
        root.to_sexp()
    );
}

#[test]
fn defer_and_try_are_words_only_where_they_open_something() {
    let source = "local fn save()\n\tdefer print(1) end\n\tlocal v = try load(2)\n\treturn try box:open(v)\nend\nlocal defer, try = 1, 2\nprint(defer, try)\n";
    let tree = parse(source);
    let shape = tree.root_node().to_sexp();

    assert!(!tree.root_node().has_error(), "{shape}");
    assert_eq!(shape.matches("defer_statement").count(), 1, "{shape}");
    assert_eq!(shape.matches("try_expression").count(), 2, "{shape}");
}

#[test]
fn record_is_a_word_only_where_it_declares_a_type() {
    let source = "record Point { x: number, label: ?string, }\nlocal p = Point { x = 1 }\nlocal record = p\nrecord.x = 2\nprint(record)\n";
    let tree = parse(source);
    let shape = tree.root_node().to_sexp();

    assert!(!tree.root_node().has_error(), "{shape}");
    assert_eq!(shape.matches("record_declaration").count(), 1, "{shape}");
    assert_eq!(shape.matches("record_field").count(), 2, "{shape}");
}

#[test]
fn is_is_a_word_only_where_it_tests_for_a_record() {
    let source = "record Point { x: number }\nif not p is Point and f(p).x is Point then print(p) end\nlocal is = 1\nis = 2\nprint(is, t.is)\n";
    let tree = parse(source);
    let shape = tree.root_node().to_sexp();

    assert!(!tree.root_node().has_error(), "{shape}");
    assert_eq!(shape.matches("record_test").count(), 2, "{shape}");
}

#[test]
fn match_is_a_word_only_where_it_opens_arms() {
    let source = "match (event) do\ncase { type = 1, author = { name, bot = true }, content is string } if #content > 1 then\n\treturn name\ncase { a }, is Point, _ then\n\tmatch a do case 1 then print(a) end\ncase if_value then\nend\nlocal match = string.match\nmatch(a, b)\nmatch.x = 1\ndo local case = 1 end\n";
    let tree = parse(source);
    let shape = tree.root_node().to_sexp();

    assert!(!tree.root_node().has_error(), "{shape}");

    for (kind, count) in [
        ("match_statement", 2),
        ("match_arm", 4),
        ("pattern: (table_pattern", 2),
        ("pattern_field", 6),
        ("type_pattern", 1),
        ("wildcard", 1),
    ] {
        assert_eq!(shape.matches(kind).count(), count, "{kind} in {shape}");
    }
}

#[test]
fn a_block_after_a_call_is_its_last_argument() {
    let source = "after(500) do\n\tprint(1)\nend\nlocal v = box:run(1, 2) do return 3 end\nwhile (f() do end) do f() do end end\n";
    let tree = parse(source);
    let shape = tree.root_node().to_sexp();

    assert!(!tree.root_node().has_error(), "{shape}");
    assert_eq!(shape.matches("function_definition").count(), 4, "{shape}");

    let source = "f()\ndo end\nwhile f(x) do end\nfor v in f() do end\nfor i = 1, f() do end\nswitch f() do case 1: end\nmatch f() do case 1 then end\n";
    let tree = parse(source);
    let shape = tree.root_node().to_sexp();

    assert!(!tree.root_node().has_error(), "{shape}");
    assert!(!shape.contains("function_definition"), "{shape}");
}

#[test]
fn a_record_can_start_as_a_copy() {
    let source = "local p = Point { ..old.p, x = a .. b }\n";
    let tree = parse(source);
    let shape = tree.root_node().to_sexp();

    assert!(!tree.root_node().has_error(), "{shape}");
    assert_eq!(shape.matches("record_copy").count(), 1, "{shape}");
}

#[test]
fn fields_name_the_parts_of_a_declaration() {
    let source = "local fn add(a: number, b = 1): number\n\treturn a + b\nend\n";
    let tree = parse(source);
    let function = tree.root_node().named_children()[0];
    let name = function.child_by_field_name("name").unwrap();
    let parameters = function.child_by_field_name("parameters").unwrap();

    assert_eq!(function.kind(), "function_declaration");
    assert_eq!(function.child(0).unwrap().kind(), "local");
    assert_eq!(&source[name.start_byte()..name.end_byte()], "add");
    assert_eq!(parameters.named_children().len(), 2);
    assert!(function.child_by_field_name("body").is_some());
    assert!(
        !tree.root_node().has_error(),
        "{}",
        tree.root_node().to_sexp()
    );
}

#[test]
fn a_zero_byte_in_text_ends_nothing() {
    for source in ["$\"\0", "$\"\0\"", "$'a\0b{1}\0'", "\"a\0b\"", "'\0", "\0"] {
        let found = tokens(source);
        assert!(found.len() <= source.len() + 1, "{source:?}: {found:?}");
        assert_eq!(found.last().map(|token| token.end), Some(source.len()));
        parse(source);
        highlight(source);
    }

    let words = tokens("\"a\0fn\"");
    assert_eq!(words[0].kind, TokenKind::QuotedString);
    assert!(words[0].closed);
}

#[test]
fn an_escape_without_its_digits_keeps_to_whole_characters() {
    for source in [
        "return $\"\\x\u{1f600}\"",
        "return $\"\\x1\u{e9}\"",
        "return \"\\x\u{1f600}\"",
    ] {
        for token in tokens(source) {
            assert!(source.get(token.start..token.end).is_some(), "{source:?}");
        }

        assert_eq!(errors(source), Vec::<[usize; 2]>::new(), "{source:?}");
        highlight(source);
    }
}

#[test]
fn a_match_that_gives_a_value_is_an_expression() {
    let source = "local label = match event do\ncase { bot = true } -> \"Bot\"\ncase { name } if #name > 0 -> name\ncase _ -> match a do case 1 -> 2 case _ -> 3 end\nend\nprint(match a do case _ -> 1 end)\n";
    let tree = parse(source);
    let shape = tree.root_node().to_sexp();

    assert!(!tree.root_node().has_error(), "{shape}");
    assert_eq!(shape.matches("(match_expression").count(), 3, "{shape}");
    assert!(!shape.contains("match_statement"), "{shape}");
}

#[test]
fn a_template_part_can_have_a_format_and_a_table() {
    let source = "local text = $\"{price:.2f} {#{ 1, 2 }} {a?.b or t[1]} {f('x:y'):02d} \\{no}\"\n";
    let tree = parse(source);
    let shape = tree.root_node().to_sexp();

    assert!(!tree.root_node().has_error(), "{shape}");
    assert_eq!(shape.matches("(interpolation_format").count(), 2, "{shape}");
    assert!(shape.contains("table_constructor"), "{shape}");
    assert_eq!(
        spanned(&highlight(source), source, ":.2f}"),
        ["punctuation.special"]
    );
}

#[test]
fn an_else_belongs_to_the_local_on_its_line_unless_an_if_needs_it() {
    let guards = |source: &str| {
        let tree = parse(source);
        let shape = tree.root_node().to_sexp();
        assert!(!tree.root_node().has_error(), "{source}\n{shape}");
        shape.matches("guard: (guard").count()
    };

    for source in [
        "local user = find(id) else return end\nprint(user)",
        "local a, b = f(\n\t1\n) else\n\tlog()\n\treturn\nend",
        "if on then\n\tlocal a = f() else return end\n\tprint(a)\nend",
        "for x in f() do local a = g(x) else continue end end",
    ] {
        assert_eq!(guards(source), 1, "{source}");
    }

    for source in [
        "if on then local a = 1 else return end",
        "if on then\n\tlocal a = 1 else return 2\nend\nreturn 3",
        "if on then\n\tlocal a = 1\nelse\n\treturn 2\nend",
    ] {
        assert_eq!(guards(source), 0, "{source}");
    }
}

#[test]
fn a_name_can_stand_for_a_field_and_a_variable() {
    let source = "local { name, who = author, [2] } = message";
    assert!(parse(source).root_node().has_error());

    for source in [
        "local card = { title=, body=; 1, last= }",
        "local { name, who = author, first = [\"first name\"] } = message",
        "local [first, second] = list",
        "greet(name = \"ada\", 2)",
    ] {
        let tree = parse(source);
        let shape = tree.root_node().to_sexp();
        assert!(!tree.root_node().has_error(), "{source}\n{shape}");
    }

    let source = "local card = { title= }";
    assert_eq!(spanned(&highlight(source), source, "title"), ["property"]);
}
