use crate::syntax::concrete::{Node, parse};

type Syntax = (&'static str, &'static str);

const DEFER: Syntax = ("0.14.0", "defer");
const TRY: Syntax = ("0.14.0", "try");
const RECORD: Syntax = ("0.15.0", "record");
const IS: Syntax = ("0.16.0", "is");

fn syntax_in(node: Node) -> Option<Syntax> {
    match node.kind() {
        "record_declaration" => Some(RECORD),
        kind => {
            let own = match kind {
                "defer_statement" => Some(DEFER),
                "try_expression" => Some(TRY),
                "record_test" => Some(IS),
                _ => None,
            };
            let inner = node.children().filter_map(syntax_in);

            own.into_iter()
                .chain(inner)
                .reduce(|newest, other| if other.0 > newest.0 { other } else { newest })
        }
    }
}

/// The API version that added the newest syntax in `source`, and the word it uses.
pub fn newest_syntax(source: &str) -> Option<Syntax> {
    if ![DEFER, TRY, RECORD, IS]
        .iter()
        .any(|(_, word)| source.contains(word))
    {
        return None;
    }

    syntax_in(parse(source).root_node())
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

        for source in [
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
