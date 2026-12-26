use crate::syntax::concrete::{Node, parse};

/// The names `is` takes besides records.
pub const TYPE_NAMES: [&str; 11] = [
    "number", "int", "integer", "float", "table", "string", "boolean", "bool", "nil", "userdata",
    "function",
];

type Syntax = (&'static str, &'static str);

const DEFER: Syntax = ("0.14.0", "defer");
const TRY: Syntax = ("0.14.0", "try");
const RECORD: Syntax = ("0.15.0", "record");
const IS: Syntax = ("0.16.0", "is");
const TYPE_TEST: Syntax = ("0.19.0", "is with a type name");
const MATCH: Syntax = ("0.19.0", "match");
const TRAILING_BLOCK: Syntax = ("0.19.0", "a block after a call");
const RECORD_COPY: Syntax = ("0.19.0", "'..' in a record");

const MATCH_VALUE: Syntax = ("0.23.0", "a match that gives a value");
const TEMPLATE_FORMAT: Syntax = ("0.23.0", "a format in a text template");
const TEMPLATE_TABLE: Syntax = ("0.23.0", "'{' inside the braces of a text template");

const SAFE_CHAIN: Syntax = ("0.26.0", "a chain that goes on after '?'");
const SAFE_ASSIGNMENT: Syntax = ("0.26.0", "an assignment to a field after '?'");
const SHORT_FIELD: Syntax = ("0.26.0", "a field that ends with '='");
const GUARD: Syntax = ("0.26.0", "'else' after a local");

const LIST: Syntax = ("0.28.0", "a list made by a loop");
const APPEND: Syntax = ("0.28.0", "'[] ='");
const NAMED_TYPE: Syntax = ("0.28.0", "type");
const LIST_TYPE: Syntax = ("0.28.0", "'[]' in a type");
const CHOICE: Syntax = ("0.28.0", "a text as a type");
const TYPE_ELSEWHERE: Syntax = ("0.28.0", "'.' in a type");
const EXPORTED_TYPE: Syntax = ("0.28.0", "'export' before a type");
const GROUPED_TYPE: Syntax = ("0.28.0", "'()' in a type");

const DURATION: Syntax = ("0.29.0", "a number with a unit of time");
const UNPACKED_PARAMETER: Syntax = ("0.29.0", "a parameter in braces");

const SHORT_CHOICE: Syntax = ("0.34.0", "a choice without its enum");

fn is_safe_step(node: Node) -> bool {
    match node.kind() {
        "safe_index_expression" => true,
        "bracket_index_expression" => node.child(1).is_some_and(|symbol| symbol.kind() == "?"),
        "function_call" => node
            .child_by_field_name("name")
            .and_then(|name| name.child(1))
            .is_some_and(|symbol| symbol.kind() == "?:"),
        _ => false,
    }
}

/// Whether `node` is the next step of a chain, and only runs when `?` before it found a value.
fn goes_on_after_safe_step(node: Node) -> bool {
    let is_plain = match node.kind() {
        "dot_index_expression" => true,
        "bracket_index_expression" => !is_safe_step(node),
        "method_index_expression" => node.child(1).is_some_and(|symbol| symbol.kind() == ":"),
        "function_call" => true,
        _ => false,
    };

    is_plain && node.child(0).is_some_and(is_safe_step)
}

fn is_duration(number: Node, source: &str) -> bool {
    let text = &source[number.start_byte()..number.end_byte()];

    !text.starts_with("0x") && !text.starts_with("0X") && text.ends_with(['s', 'm', 'h', 'd'])
}

fn is_target(node: Node) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };

    node.field_name() == Some("name")
        && (parent.kind() == "variable_list" || parent.kind() == "compound_assignment_statement")
}

fn is_short(field: Node) -> bool {
    field
        .child(1)
        .is_some_and(|value| value.field_name() == Some("value"))
}

fn tests_type_name(test: Node, source: &str) -> bool {
    test.child_by_field_name("record")
        .is_some_and(|name| TYPE_NAMES.contains(&&source[name.start_byte()..name.end_byte()]))
}

fn is_plain_type(statement: Node, source: &str) -> bool {
    statement
        .child(0)
        .is_some_and(|word| &source[word.start_byte()..word.end_byte()] == "type")
}

/// What a type has that older versions of astral can't read.
fn new_in_type(node: Node) -> Option<Syntax> {
    let is_type = node.kind() == "type";
    let mut before = "|";

    for child in node
        .children()
        .skip_while(|child| !is_type && child.field_name() != Some("record"))
    {
        match child.kind() {
            "[" => return Some(LIST_TYPE),
            "." if is_type => return Some(TYPE_ELSEWHERE),
            "string" if is_type => return Some(CHOICE),
            "(" if is_type && matches!(before, "|" | "?") => return Some(GROUPED_TYPE),
            kind => before = kind,
        }
    }

    None
}

fn exports_type(node: Node) -> bool {
    node.named_children()
        .iter()
        .any(|child| matches!(child.kind(), "record_declaration" | "type_statement"))
}

fn is_trailing_block(function: Node) -> bool {
    function.child(0).is_some_and(|first| first.kind() == "do")
}

fn is_in_template(node: Node) -> bool {
    std::iter::successors(node.parent(), Node::parent).any(|outer| outer.kind() == "interpolation")
}

fn syntax_in(node: Node, source: &str) -> Option<Syntax> {
    let own = match node.kind() {
        "export_statement" if exports_type(node) => Some(EXPORTED_TYPE),
        "record_declaration" => Some(RECORD),
        "defer_statement" => Some(DEFER),
        "try_expression" => Some(TRY),
        "type_statement" if is_plain_type(node, source) => Some(NAMED_TYPE),
        "type" | "record_test" | "type_pattern" | "pattern_field"
            if new_in_type(node).is_some() =>
        {
            new_in_type(node)
        }
        "record_test" if tests_type_name(node, source) => Some(TYPE_TEST),
        "record_test" => Some(IS),
        "match_statement" => Some(MATCH),
        "match_expression" => Some(MATCH_VALUE),
        "record_copy" => Some(RECORD_COPY),
        "interpolation" if node.child_by_field_name("format").is_some() => Some(TEMPLATE_FORMAT),
        "table_constructor" if is_in_template(node) => Some(TEMPLATE_TABLE),
        "function_definition" if is_trailing_block(node) => Some(TRAILING_BLOCK),
        "guard" => Some(GUARD),
        "number" if is_duration(node, source) => Some(DURATION),
        "destructured_parameter" => Some(UNPACKED_PARAMETER),
        "choice_expression" => Some(SHORT_CHOICE),
        "list_expression" => Some(LIST),
        "append_expression" => Some(APPEND),
        "field" if is_short(node) => Some(SHORT_FIELD),
        _ if is_safe_step(node) && is_target(node) => Some(SAFE_ASSIGNMENT),
        _ if goes_on_after_safe_step(node) => Some(SAFE_CHAIN),
        _ => None,
    };

    let inner = node.children().filter_map(|child| syntax_in(child, source));

    own.into_iter()
        .chain(inner)
        .reduce(|newest, other| if other.0 > newest.0 { other } else { newest })
}

/// The API version that added the newest syntax in `source`, and the word it uses.
pub fn newest_syntax(source: &str) -> Option<Syntax> {
    syntax_in(parse(source).root_node(), source)
}

#[cfg(test)]
mod tests {
    use super::newest_syntax;

    #[test]
    fn a_choice_without_its_enum_is_syntax_only_where_a_value_starts() {
        for source in [
            "f({ type = .Text })",
            "local a = on ? .Center : .Start",
            "match kind do case .Reply then f() end",
            "return a == .Text",
        ] {
            assert!(
                crate::syntax::concrete::errors(source).is_empty(),
                "{source}"
            );
            assert_eq!(
                newest_syntax(source).map(|found| found.0),
                Some("0.34.0"),
                "{source}"
            );
        }

        for source in [
            "local a = b.Text",
            "local a = b\n.Text",
            "local a = f().Text",
        ] {
            assert_eq!(newest_syntax(source), None, "{source}");
        }
    }

    #[test]
    fn finds_the_words_only_where_they_are_syntax() {
        for source in [
            "defer print(1) end",
            "if on then defer print(1) end end",
            "\tdefer\n\t\tprint(1)\n\tend",
        ] {
            assert_eq!(newest_syntax(source), Some(("0.14.0", "defer")), "{source}");
        }

        for source in ["local v = try f()", "try box:open(1)", "return 1 + try f()"] {
            assert_eq!(newest_syntax(source), Some(("0.14.0", "try")), "{source}");
        }

        for source in [
            "record Point { x: number }",
            "local v = try f()\nrecord Point { x: number, next: ?Point }",
        ] {
            assert_eq!(
                newest_syntax(source),
                Some(("0.15.0", "record")),
                "{source}"
            );
        }

        for source in [
            "record Point { x: number }\nprint(p is Point)",
            "if not (f() is Point) then return end",
        ] {
            assert_eq!(newest_syntax(source), Some(("0.16.0", "is")), "{source}");
        }

        for source in ["print(x is string)", "f = f() is nil"] {
            assert_eq!(
                newest_syntax(source),
                Some(("0.19.0", "is with a type name")),
                "{source}"
            );
        }

        for source in [
            "match x do case 1 then f() end",
            "if on then match (x) do case { a = { b } } then f(b) case _ then end end",
        ] {
            assert_eq!(newest_syntax(source), Some(("0.19.0", "match")), "{source}");
        }

        for (source, name) in [
            (
                "a = match x do case 1 -> f(_) end",
                "a match that gives a value",
            ),
            ("a = $\"{x:.2f}\"", "a format in a text template"),
            (
                "a = $\"{#{ 1, 2 }}\"",
                "'{' inside the braces of a text template",
            ),
        ] {
            assert_eq!(newest_syntax(source), Some(("0.23.0", name)), "{source}");
        }

        for (source, name) in [
            ("v = a?.b.c", "a chain that goes on after '?'"),
            ("a?.b:c()", "a chain that goes on after '?'"),
            ("v = a?[1].c", "a chain that goes on after '?'"),
            ("v = a?:b().c", "a chain that goes on after '?'"),
            ("a?.b = 1", "an assignment to a field after '?'"),
            ("v = { b= }", "a field that ends with '='"),
            ("local v = f() else return end", "'else' after a local"),
        ] {
            assert_eq!(newest_syntax(source), Some(("0.26.0", name)), "{source}");
        }

        for (source, name) in [
            ("v = [for x in list -> x]", "a list made by a loop"),
            (
                "v = [for i = 1, 3 if i > 1 -> f(i)]",
                "a list made by a loop",
            ),
            ("list[] = 1", "'[] ='"),
            ("a?.b.list[] = 1", "'[] ='"),
            ("type Id = string", "type"),
            ("record A { b: string[] }", "'[]' in a type"),
            ("if a is string[] then end", "'[]' in a type"),
            ("local function f(a: \"x\" | \"y\") end", "a text as a type"),
            ("local a: users.User = 1", "'.' in a type"),
            ("export record A { b: string }", "'export' before a type"),
            ("export type A = string", "'export' before a type"),
            ("local a: (string | int)? = 1", "'()' in a type"),
        ] {
            assert_eq!(newest_syntax(source), Some(("0.28.0", name)), "{source}");
        }

        for (source, name) in [
            ("wait(1.5s)", "a number with a unit of time"),
            ("local function f({ a }) end", "a parameter in braces"),
            ("f(|[a, b], c| -> a)", "a parameter in braces"),
        ] {
            assert_eq!(newest_syntax(source), Some(("0.29.0", name)), "{source}");
        }

        for (source, name) in [
            ("after(5) do f() end", "a block after a call"),
            ("while (f() do end) do end", "a block after a call"),
            ("p = Point { ..p, x = 1 }", "'..' in a record"),
        ] {
            assert_eq!(newest_syntax(source), Some(("0.19.0", name)), "{source}");
        }

        for source in [
            "v = a?.b?.c or a?:b() or (a?.b).c",
            "v = 0xad + 5 local { a } = b",
            "v = { b = 1, c = b == a }",
            "if on then local v = f() else return end",
            "f()\ndo end",
            "while f(x) do end for v in f() do end for i = 1, f() do end for f() as v do end",
            "t = { a .. b }",
            "t = { $\"{x:lower()}\", $\"{on ? a:d}\" }",
            "match(x)",
            "local match = string.match\nmatch(x, y)\ndo f() end",
            "match.x = 1",
            "local a = match\nswitch a do case 1: f() end",
            "local a = switch b do case 1 -> 2 default -> 3 end",
            "local is = 1\nprint(is)",
            "is(1)",
            "local record = 1\nprint(record)",
            "record.x = 1",
            "record({ x = 1 })",
            "local defer = 1\nprint(defer)",
            "local try = 1\nprint(try)",
            "util.try (1)",
            "defer(1)",
            "try(f)",
            "-- try this",
            "print('try this')",
        ] {
            assert_eq!(newest_syntax(source), None, "{source}");
        }
    }
}
