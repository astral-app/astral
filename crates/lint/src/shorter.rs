use std::fmt::Write as _;

use crate::analysis::{Analysis, analyse};
use crate::syntax::concrete::{Node, parse};

/// What `type` can give that `is` also takes.
const TYPES: [&str; 7] = [
    "number", "table", "string", "boolean", "nil", "userdata", "function",
];

const MOST_ROUNDS: usize = 16;
const NAMES: [&str; 2] = ["identifier", "dot_index_expression"];

const TESTED: [&str; 5] = [
    "identifier",
    "dot_index_expression",
    "bracket_index_expression",
    "function_call",
    "parenthesized_expression",
];

const NEVER_FALSE: [&str; 6] = [
    "string",
    "interpolated_string",
    "number",
    "table_constructor",
    "true",
    "function_definition",
];

const ARITHMETIC: [&str; 7] = ["+", "-", "*", "/", "//", "%", ".."];

/// A piece of code that has a shorter form with the same meaning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shorter {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

struct Reader<'t> {
    source: &'t str,
    analysis: Analysis,
    found: Vec<Shorter>,
}

fn is_plain_name(node: Node) -> bool {
    NAMES.contains(&node.kind()) && node.child_by_field_name("table").is_none_or(is_plain_name)
}

fn descends(node: Node, matches: &dyn Fn(Node) -> bool) -> bool {
    matches(node) || node.children().any(|child| descends(child, matches))
}

impl<'t> Reader<'t> {
    fn text(&self, node: Node) -> &'t str {
        &self.source[node.start_byte()..node.end_byte()]
    }

    fn operator(&self, node: Node) -> Option<&'t str> {
        Some(self.text(node.child_by_field_name("operator")?))
    }

    fn sides<'n>(&self, node: Node<'n>, operator: &str) -> Option<(Node<'n>, Node<'n>)> {
        (node.kind() == "binary_expression" && self.operator(node)? == operator).then_some((
            node.child_by_field_name("left")?,
            node.child_by_field_name("right")?,
        ))
    }

    fn put(&mut self, node: Node, text: String) {
        self.found.push(Shorter {
            start: node.start_byte(),
            end: node.end_byte(),
            text,
        });
    }

    /// `names[#names + 1]` as the only target of an assignment.
    fn appended(&self, node: Node) -> Option<String> {
        let targets = node
            .parent()
            .filter(|targets| targets.kind() == "variable_list")?;
        let is_only = targets.named_children().len() == 1
            && targets.parent()?.kind() == "assignment_statement";
        let table = node.child_by_field_name("table")?;
        let (length, one) = self.sides(node.child_by_field_name("field")?, "+")?;
        let counts = length.kind() == "unary_expression"
            && self.operator(length)? == "#"
            && self.text(length.child_by_field_name("operand")?) == self.text(table);

        (is_only && is_plain_name(table) && counts && self.text(one) == "1")
            .then(|| format!("{}[]", self.text(table)))
    }

    /// `type(value) == "table"`, unless `type` is a name of the file.
    fn type_test(&self, node: Node) -> Option<String> {
        let sign = self.operator(node)?;

        let is_negated = match sign {
            "==" => false,
            "!=" | "~=" => true,
            _ => return None,
        };

        let (call, name) = self.sides(node, sign)?;
        let callee = call.child_by_field_name("name")?;
        let arguments = call.child_by_field_name("arguments")?.named_children();

        let [value] = arguments.as_slice() else {
            return None;
        };

        let name = self.text(name).trim_matches(['"', '\'']);

        if call.kind() != "function_call"
            || self.text(callee) != "type"
            || self.analysis.symbol_at(callee.start_byte()).is_some()
            || !TYPES.contains(&name)
            || !TESTED.contains(&value.kind())
        {
            return None;
        }

        let test = format!("{} is {name}", self.text(*value));

        Some(if is_negated {
            format!("not ({test})")
        } else {
            test
        })
    }

    fn is_never_false(&self, node: Node) -> bool {
        match node.kind() {
            "parenthesized_expression" => node
                .named_children()
                .first()
                .is_some_and(|inner| self.is_never_false(*inner)),
            "binary_expression" => self
                .operator(node)
                .is_some_and(|operator| ARITHMETIC.contains(&operator)),
            "dot_index_expression" => {
                let mut parts = self.text(node).split('.');
                parts.next() == Some("astral")
                    && parts.all(|part| part.starts_with(|first: char| first.is_ascii_uppercase()))
            }
            "choice_expression" => true,
            kind => NEVER_FALSE.contains(&kind),
        }
    }

    /// `on and "On" or "Off"`, when the part after `and` can be neither false nor nil.
    fn ternary(&self, node: Node) -> Option<String> {
        let (both, otherwise) = self.sides(node, "or")?;
        let (condition, value) = self.sides(both, "and")?;
        let parent = node.parent()?.kind();
        let is_whole = !matches!(
            parent,
            "binary_expression"
                | "unary_expression"
                | "ternary_expression"
                | "interpolation"
                | "case_clause"
                | "hash_bang"
        );
        let calls_method = descends(value, &|inner| inner.kind() == "method_index_expression");
        let falls_back = descends(node, &|inner| inner.kind() == "??");

        (is_whole && !calls_method && !falls_back && self.is_never_false(value)).then(|| {
            format!(
                "{} ? {} : {}",
                self.text(condition),
                self.text(value),
                self.text(otherwise)
            )
        })
    }

    /// A setting read with a fallback, which `astral.settings.get` already returns when nothing is saved.
    fn read_setting(&self, node: Node) -> Option<Shorter> {
        let words = |node: Node| {
            self.text(node)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };

        let siblings = node.parent()?.named_children();
        let at = siblings
            .iter()
            .position(|sibling| sibling.start_byte() == node.start_byte())?;

        let [read, check, answer, ..] = siblings.get(at..)? else {
            return None;
        };

        let read = words(*read);
        let (name, call) = read.strip_prefix("local ")?.split_once(" = ")?;
        let fallback = call
            .strip_prefix("astral.settings.get(")?
            .strip_suffix(')')?
            .split_once(", ")?
            .1;

        let is_plain = |text: &str| {
            !text.is_empty()
                && text
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.'))
        };

        let falls_back = words(*check) == format!("if {name} == nil then return {fallback} end");

        (is_plain(name)
            && is_plain(fallback)
            && falls_back
            && words(*answer) == format!("return {name}"))
        .then(|| Shorter {
            start: node.start_byte(),
            end: answer.end_byte(),
            text: format!("return {call}"),
        })
    }

    fn walk(&mut self, node: Node) {
        if let Some(read) = self.read_setting(node) {
            self.found.push(read);
            return;
        }

        let shorter = match node.kind() {
            "bracket_index_expression" => self.appended(node),
            "binary_expression" => self.type_test(node).or_else(|| self.ternary(node)),
            _ => None,
        };

        if let Some(text) = shorter {
            self.put(node, text);
            return;
        }

        for child in node.children() {
            self.walk(child);
        }
    }
}

/// The code that can be written shorter, without pieces inside one another.
pub fn shorter(source: &str) -> Vec<Shorter> {
    let mut reader = Reader {
        source,
        analysis: analyse(source),
        found: Vec::new(),
    };

    reader.walk(parse(source).root_node());
    reader.found
}

/// `source` with everything written the short way.
pub fn shortened(source: &str) -> String {
    let mut text = source.to_owned();

    for _ in 0..MOST_ROUNDS {
        let found = shorter(&text);

        if found.is_empty() {
            break;
        }

        let mut written = String::with_capacity(text.len());
        let mut from = 0;

        for piece in found {
            let _ = write!(written, "{}{}", &text[from..piece.start], piece.text);
            from = piece.end;
        }

        written.push_str(&text[from..]);
        text = written;
    }

    text
}

#[cfg(test)]
mod tests {
    use super::shortened;

    fn becomes(source: &str, wanted: &str) {
        assert_eq!(shortened(source), wanted);
    }

    fn stays(source: &str) {
        becomes(source, source);
    }

    #[test]
    fn adding_to_a_list_needs_no_count() {
        becomes("rows[#rows + 1] = row", "rows[] = row");
        becomes("self.rows[#self.rows + 1] = f(x)", "self.rows[] = f(x)");
        stays("rows[#others + 1] = row");
        stays("rows[#rows + 2] = row");
        stays("rows[#rows + 1], count = row, 1");
        stays("made()[#made() + 1] = row");
        stays("print(rows[#rows + 1])");
    }

    #[test]
    fn asking_for_a_type_uses_plain_words() {
        becomes(
            "if type(x.y) == \"table\" and z then end",
            "if x.y is table and z then end",
        );
        assert!(crate::keywords::long_keywords("return x is function").is_empty());
        becomes("return type(x) != 'string'", "return not (x is string)");
        becomes("return type(f(1)) ~= \"nil\"", "return not (f(1) is nil)");
        stays("return type(x) == \"thread\"");
        stays("return type(a + b) == \"number\"");
        stays("local fn type(x) return x.type end\nreturn type(x) == \"table\"");
        stays("return type(x) == wanted");
        stays("return type(x) == \"int\"");
    }

    #[test]
    fn a_setting_falls_back_by_itself() {
        becomes(
            "local fn setting(key, fallback)\n\tlocal value = astral.settings.get(key, fallback)\n\tif value == nil then\n\t\treturn fallback\n\tend\n\treturn value\nend",
            "local fn setting(key, fallback)\n\treturn astral.settings.get(key, fallback)\nend",
        );
        stays(
            "local fn setting(key, fallback)\n\tlocal value = astral.settings.get(key, other)\n\tif value == nil then\n\t\treturn fallback\n\tend\n\treturn value\nend",
        );
    }

    #[test]
    fn a_choice_between_values_only_changes_when_it_is_safe() {
        becomes(
            "local a = on and \"On\" or \"Off\"",
            "local a = on ? \"On\" : \"Off\"",
        );
        becomes(
            "return type(x) == \"string\" and { x } or x",
            "return x is string ? { x } : x",
        );
        becomes("f(a and 1 or (b and 2 or 3))", "f(a ? 1 : (b ? 2 : 3))");
        stays("return a and b or c");
        stays("return a and nil or c");
        stays("return a and f() or c");
        stays("return x .. (a and b or c)");
        stays("return not a and 1 or 2 or 3");
        stays("return a and \"x\" .. b:name() or c");
        stays("return $\"{a and 1 or 2}\"");
    }
}
