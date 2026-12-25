use super::{Node, parse};

const BUILTIN_MODULES: [&str; 11] = [
    "table",
    "string",
    "math",
    "utf8",
    "coroutine",
    "os",
    "io",
    "debug",
    "package",
    "json",
    "crypto",
];

const BUILTIN_FUNCTIONS: [&str; 21] = [
    "assert",
    "collectgarbage",
    "error",
    "getmetatable",
    "ipairs",
    "load",
    "next",
    "pairs",
    "pcall",
    "print",
    "rawequal",
    "rawget",
    "rawlen",
    "rawset",
    "require",
    "select",
    "setmetatable",
    "tonumber",
    "tostring",
    "type",
    "xpcall",
];

const CONDITIONAL: [&str; 12] = [
    "if", "then", "elseif", "else", "switch", "case", "default", "$if", "$elseif", "$else", "$end",
    "match",
];

const REPEAT: [&str; 7] = ["for", "while", "repeat", "until", "do", "in", "as"];

const KEYWORDS: [&str; 15] = [
    "local", "global", "goto", "end", "class", "extends", "enum", "begin", "export", "new",
    "defer", "try", "record", "is", "use",
];

const DIRECTIVES: [&str; 6] = [
    "$alias",
    "$declare",
    "$define",
    "$haltcompiler",
    "$include",
    "$type",
];

const CAPTURE_NAMES: [&str; 33] = [
    "variable",
    "variable.builtin",
    "module",
    "constant",
    "type",
    "module.builtin",
    "property",
    "variable.parameter",
    "function",
    "function.method",
    "function.call",
    "function.method.call",
    "function.builtin",
    "attribute",
    "punctuation.bracket",
    "keyword.modifier",
    "keyword.return",
    "keyword.function",
    "keyword.conditional",
    "keyword.repeat",
    "keyword",
    "keyword.operator",
    "label",
    "operator",
    "punctuation.delimiter",
    "punctuation.special",
    "constant.builtin",
    "boolean",
    "number",
    "string",
    "string.escape",
    "comment",
    "keyword.directive",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub name: &'static str,
}

struct Capture {
    start: usize,
    end: usize,
    pattern: usize,
    name: &'static str,
}

pub fn capture_names() -> &'static [&'static str] {
    &CAPTURE_NAMES
}

fn is_constant_name(text: &str) -> bool {
    text.starts_with(|first: char| first.is_ascii_uppercase())
        && text
            .chars()
            .all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_')
}

fn is_type_name(text: &str) -> bool {
    let mut letters = text.chars();

    letters
        .next()
        .is_some_and(|first| first.is_ascii_uppercase())
        && letters
            .next()
            .is_some_and(|second| second.is_ascii_lowercase())
        && letters.all(|letter| letter.is_ascii_alphanumeric())
}

fn parent_kind(node: Node) -> &'static str {
    node.parent().map_or("", |parent| parent.kind())
}

fn is_field_of(node: Node, field: &str, parent: &str) -> bool {
    node.field_name() == Some(field) && parent_kind(node) == parent
}

fn named_by(node: Node, parent: &str) -> bool {
    is_field_of(node, "name", parent)
}

fn identifier_patterns(node: Node, text: &str, found: &mut Vec<(usize, &'static str)>) {
    found.push((0, "variable"));

    if text == "self" {
        found.push((1, "variable.builtin"));
    }

    if text == "astral" {
        found.push((2, "module"));
    }

    if is_constant_name(text) {
        found.push((3, "constant"));
    }

    if is_type_name(text) {
        found.push((4, "type"));
    }

    if BUILTIN_MODULES.contains(&text) {
        found.push((5, "module.builtin"));
    }

    if is_field_of(node, "field", "dot_index_expression") {
        found.push((6, "property"));
    }

    if is_field_of(node, "field", "safe_index_expression") {
        found.push((7, "property"));
    }

    if is_field_of(node, "name", "field") {
        found.push((8, "property"));
    }

    if is_field_of(node, "name", "parameter") || named_by(node, "named_argument") {
        found.push((9, "variable.parameter"));
    }

    if parent_kind(node) == "lambda_parameters" {
        found.push((10, "variable.parameter"));
    }

    let named_in = |kind: &str| {
        named_by(node, kind)
            || is_field_of(node, "field", "dot_index_expression")
                && node.parent().is_some_and(|index| named_by(index, kind))
    };

    let method_in = |kind: &str| {
        is_field_of(node, "method", "method_index_expression")
            && node.parent().is_some_and(|index| named_by(index, kind))
    };

    if named_in("function_declaration") {
        found.push((11, "function"));
    }

    if method_in("function_declaration") {
        found.push((11, "function.method"));
    }

    if is_field_of(node, "name", "method_declaration") {
        found.push((12, "function.method"));
    }

    if named_in("function_call") {
        found.push((13, "function.call"));
    }

    if method_in("function_call") {
        found.push((13, "function.method.call"));
    }

    if named_by(node, "function_call") && BUILTIN_FUNCTIONS.contains(&text) {
        found.push((14, "function.builtin"));
    }

    if is_field_of(node, "name", "class_declaration") || is_field_of(node, "name", "type_statement")
    {
        found.push((15, "type"));
    }

    if ["enum_declaration", "record_declaration"]
        .iter()
        .any(|declaration| is_field_of(node, "name", declaration))
        || ["record_test", "type_pattern", "pattern_field"]
            .iter()
            .any(|test| is_field_of(node, "record", test))
    {
        found.push((16, "type"));
    }

    if is_field_of(node, "name", "enum_member") {
        found.push((17, "constant"));
    }

    if is_field_of(node, "class", "new_expression") {
        found.push((18, "type"));
    }

    if parent_kind(node) == "type" {
        found.push((19, "type"));
    }

    if ["field_declaration", "record_field", "shape_field"]
        .iter()
        .any(|declaration| is_field_of(node, "name", declaration))
    {
        found.push((20, "property"));
    }

    if named_by(node, "pattern_field")
        && node
            .parent()
            .is_some_and(|field| field.child_by_field_name("value").is_some())
    {
        found.push((20, "property"));
    }

    if in_declared_attribute(node) {
        found.push((21, "attribute"));
    }
}

fn in_declared_attribute(node: Node) -> bool {
    node.parent()
        .filter(|attribute| attribute.kind() == "attribute")
        .is_some_and(|attribute| parent_kind(attribute) == "variable_list")
}

fn anonymous_patterns(node: Node, found: &mut Vec<(usize, &'static str)>) {
    let kind = node.kind();
    let parent = parent_kind(node);

    if matches!(kind, "<" | ">") && in_declared_attribute(node) {
        found.push((21, "punctuation.bracket"));
    }

    if kind == "return" {
        found.push((23, "keyword.return"));
    }

    if matches!(kind, "function" | "fn") {
        found.push((24, "keyword.function"));
    }

    if CONDITIONAL.contains(&kind) {
        found.push((25, "keyword.conditional"));
    }

    if REPEAT.contains(&kind) {
        found.push((26, "keyword.repeat"));
    }

    if KEYWORDS.contains(&kind) {
        found.push((27, "keyword"));
    }

    if matches!(kind, "and" | "or" | "not" | "instanceof")
        || parent == "membership_expression" && kind == "in"
    {
        found.push((29, "keyword.operator"));
    }

    if node.field_name() == Some("operator") {
        match parent {
            "binary_expression" => found.push((31, "operator")),
            "unary_expression" => found.push((32, "operator")),
            "compound_assignment_statement" => found.push((33, "operator")),
            _ => {}
        }
    }

    if parent == "ternary_expression" && matches!(kind, "?" | ":") {
        found.push((34, "operator"));
    }

    if matches!(kind, "=" | "->" | "|>" | ":=" | "++") {
        found.push((35, "operator"));
    }

    if matches!(parent, "lambda_expression" | "pipe_arguments") && kind == "|" {
        found.push((36, "punctuation.bracket"));
    }

    if matches!(kind, ";" | ":" | "," | "." | "?.") {
        found.push((37, "punctuation.delimiter"));
    }

    if matches!(kind, "(" | ")" | "[" | "]" | "{" | "}") {
        found.push((38, "punctuation.bracket"));
    }

    if kind == "$" || DIRECTIVES.contains(&kind) {
        found.push((48, "keyword.directive"));
    }

    if parent == "interpolation" && matches!(kind, "{" | "}") {
        found.push((39, "punctuation.special"));
    }
}

fn named_patterns(node: Node, found: &mut Vec<(usize, &'static str)>) {
    if node.field_name() == Some("operator") {
        match parent_kind(node) {
            "binary_expression" => found.push((31, "operator")),
            "unary_expression" => found.push((32, "operator")),
            "compound_assignment_statement" => found.push((33, "operator")),
            _ => {}
        }
    }

    let pattern = match node.kind() {
        "modifier" => (22, "keyword.modifier"),
        "break_statement" | "continue_statement" => (28, "keyword"),
        "label_statement" => (30, "label"),
        "vararg_expression" => (40, "constant"),
        "nil" => (41, "constant.builtin"),
        "false" | "true" => (42, "boolean"),
        "number" => (43, "number"),
        "string" => (44, "string"),
        "interpolated_string" => (45, "string"),
        "interpolation_format" => (39, "punctuation.special"),
        "escape_sequence" => (46, "string.escape"),
        "constant_name" => (14, "function.builtin"),
        "used_word" => (27, "keyword"),
        "alias_word" => (0, "variable"),
        "hash_bang_line" => (48, "keyword.directive"),
        _ => return,
    };

    found.push(pattern);
}

fn collect(node: Node, source: &str, captures: &mut Vec<Capture>) {
    let mut found = Vec::new();

    if !node.is_missing() {
        if node.kind() == "identifier" {
            identifier_patterns(
                node,
                &source[node.start_byte()..node.end_byte()],
                &mut found,
            );
        } else if node.is_named() {
            named_patterns(node, &mut found);
        } else {
            anonymous_patterns(node, &mut found);
        }
    }

    captures.extend(found.into_iter().map(|(pattern, name)| Capture {
        start: node.start_byte(),
        end: node.end_byte(),
        pattern,
        name,
    }));

    for child in node.children() {
        collect(child, source, captures);
    }
}

fn runs(source: &str, mut captures: Vec<Capture>) -> Vec<Span> {
    captures.sort_by(|left, right| {
        (right.end - right.start)
            .cmp(&(left.end - left.start))
            .then(left.pattern.cmp(&right.pattern))
    });

    let mut paint: Vec<Option<&'static str>> = vec![None; source.len()];

    for capture in &captures {
        paint[capture.start..capture.end].fill(Some(capture.name));
    }

    let mut spans: Vec<Span> = Vec::new();
    let mut start = 0;

    for index in 1..=paint.len() {
        if index < paint.len() && paint[index] == paint[start] {
            continue;
        }

        if let Some(name) = paint[start] {
            spans.push(Span {
                start,
                end: index,
                name,
            });
        }

        start = index;
    }

    spans
}

pub fn highlight(source: &str) -> Vec<Span> {
    let tree = parse(source);
    let mut captures = Vec::new();

    collect(tree.root_node(), source, &mut captures);
    captures.extend(tree.comments().iter().map(|&[start, end]| Capture {
        start,
        end,
        pattern: 47,
        name: "comment",
    }));
    runs(source, captures)
}
