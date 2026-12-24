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

const MATCH_VALUE: Syntax = ("0.22.0", "a match that gives a value");
const TEMPLATE_FORMAT: Syntax = ("0.22.0", "a format in a text template");
const TEMPLATE_TABLE: Syntax = ("0.22.0", "'{' inside the braces of a text template");

fn tests_type_name(test: Node, source: &str) -> bool {
    test.child_by_field_name("record")
        .is_some_and(|name| TYPE_NAMES.contains(&&source[name.start_byte()..name.end_byte()]))
}

fn is_trailing_block(function: Node) -> bool {
    function.child(0).is_some_and(|first| first.kind() == "do")
}

fn is_in_template(node: Node) -> bool {
    std::iter::successors(node.parent(), Node::parent).any(|outer| outer.kind() == "interpolation")
}

fn syntax_in(node: Node, source: &str) -> Option<Syntax> {
    match node.kind() {
        "record_declaration" => Some(RECORD),
        kind => {
            let own = match kind {
                "defer_statement" => Some(DEFER),
                "try_expression" => Some(TRY),
                "record_test" if tests_type_name(node, source) => Some(TYPE_TEST),
                "record_test" => Some(IS),
                "match_statement" => Some(MATCH),
                "match_expression" => Some(MATCH_VALUE),
                "record_copy" => Some(RECORD_COPY),
                "interpolation" if node.child_by_field_name("format").is_some() => {
                    Some(TEMPLATE_FORMAT)
                }
                "table_constructor" if is_in_template(node) => Some(TEMPLATE_TABLE),
                "function_definition" if is_trailing_block(node) => Some(TRAILING_BLOCK),
                _ => None,
            };

            let inner = node.children().filter_map(|child| syntax_in(child, source));

            own.into_iter()
                .chain(inner)
                .reduce(|newest, other| if other.0 > newest.0 { other } else { newest })
        }
    }
}

/// The API version that added the newest syntax in `source`, and the word it uses.
pub fn newest_syntax(source: &str) -> Option<Syntax> {
    syntax_in(parse(source).root_node(), source)
}

#[cfg(test)]
mod tests {
    use super::newest_syntax;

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
            assert_eq!(newest_syntax(source), Some(("0.22.0", name)), "{source}");
        }

        for (source, name) in [
            ("after(5) do f() end", "a block after a call"),
            ("while (f() do end) do end", "a block after a call"),
            ("p = Point { ..p, x = 1 }", "'..' in a record"),
        ] {
            assert_eq!(newest_syntax(source), Some(("0.19.0", name)), "{source}");
        }

        for source in [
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
