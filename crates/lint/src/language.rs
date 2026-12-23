use crate::syntax::concrete::{Node, parse};

const DEFER_AND_TRY: &str = "0.14.0";

fn word_in(node: Node) -> Option<&'static str> {
    match node.kind() {
        "defer_statement" => Some("defer"),
        "try_expression" => Some("try"),
        _ => node.children().find_map(word_in),
    }
}

/// The API version that added the newest syntax in `source`, and the word it uses.
pub fn newest_syntax(source: &str) -> Option<(&'static str, &'static str)> {
    if !source.contains("defer") && !source.contains("try") {
        return None;
    }

    word_in(parse(source).root_node()).map(|word| (DEFER_AND_TRY, word))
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
