use crate::lint::{Fix, Problem, Severity};
use crate::syntax::concrete::{Node, parse};

const KEYWORD: &str = "class";
const CONSTRUCTOR: &str = "__construct";
const CHANGERS: [&str; 5] = ["insert", "remove", "sort", "clear", "move"];

struct Class<'s, 't> {
    source: &'s str,
    node: Node<'t>,
}

fn descendants<'t>(node: Node<'t>, kinds: &[&str], found: &mut Vec<Node<'t>>) {
    if kinds.contains(&node.kind()) {
        found.push(node);
    }

    for child in node.children() {
        descendants(child, kinds, found);
    }
}

fn found_in<'t>(node: Node<'t>, kinds: &[&str]) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    descendants(node, kinds, &mut found);
    found
}

fn indent_at(source: &str, start: usize) -> &str {
    let line = &source[source[..start].rfind('\n').map_or(0, |at| at + 1)..];

    &line[..line.len() - line.trim_start_matches(['\t', ' ']).len()]
}

impl<'t> Class<'_, 't> {
    fn text(&self, node: Node) -> &str {
        &self.source[node.start_byte()..node.end_byte()]
    }

    fn members(&self, kind: &str) -> impl Iterator<Item = Node<'t>> {
        self.node
            .children_by_field_name("member")
            .into_iter()
            .filter(move |member| member.kind() == kind)
    }

    fn is_static(&self, field: Node) -> bool {
        field
            .child_by_field_name("modifier")
            .is_some_and(|modifier| self.text(modifier) == "static")
    }

    fn constructor(&self) -> Option<Node<'t>> {
        self.members("method_declaration").find(|method| {
            method
                .child_by_field_name("name")
                .is_some_and(|name| self.text(name) == CONSTRUCTOR)
        })
    }

    fn assigned(&self, node: Node<'t>) -> Vec<&str> {
        found_in(
            node,
            &["assignment_statement", "compound_assignment_statement"],
        )
        .into_iter()
        .filter_map(|assignment| assignment.child(0))
        .flat_map(|targets| match targets.kind() {
            "variable_list" => targets.named_children(),
            _ => vec![targets],
        })
        .map(|target| self.text(target))
        .collect()
    }

    /// Whether a method puts something in the table in `field`.
    fn is_changed(&self, field: &str) -> bool {
        let is_inside = |target: &str| {
            target
                .strip_prefix(field)
                .is_some_and(|rest| rest.starts_with(['.', '[', '?']))
        };

        let changes = |call: Node| {
            let Some(callee) = call.child_by_field_name("name") else {
                return false;
            };

            let callee = self.text(callee);
            let changer = callee
                .rsplit_once([':', '.'])
                .filter(|(_, name)| CHANGERS.contains(name));
            let first = call
                .child_by_field_name("arguments")
                .and_then(|arguments| arguments.named_children().first().copied())
                .map(|first| self.text(first));

            changer.is_some_and(|(owner, _)| {
                owner == field || owner == "table" && first == Some(field)
            })
        };

        self.assigned(self.node).into_iter().any(is_inside)
            || found_in(self.node, &["function_call"])
                .into_iter()
                .any(changes)
    }

    /// Where a constructor creates the table instead, and what to write there.
    fn creation(&self, field: Node, assignment: &str) -> Option<(usize, String)> {
        let indent = indent_at(self.source, field.start_byte());

        if let Some(constructor) = self.constructor() {
            let first = constructor
                .child_by_field_name("body")
                .and_then(|body| body.child(0));

            return Some(match first {
                Some(first) => {
                    let start = first.start_byte();
                    let indent = indent_at(self.source, start);
                    (start, format!("{assignment}\n{indent}"))
                }
                None => {
                    let start = constructor.child_by_field_name("parameters")?.end_byte();
                    (start, format!("\n{indent}\t{assignment}"))
                }
            });
        }

        if self.node.child_by_field_name("parent").is_some() {
            return None;
        }

        let last = self.node.children_by_field_name("member").pop()?;

        Some((
            last.end_byte(),
            format!("\n\n{indent}fn {CONSTRUCTOR}()\n{indent}\t{assignment}\n{indent}end"),
        ))
    }

    fn fix(&self, field: Node, name: Node, value: Node) -> Option<Fix> {
        let assignment = format!("self.{} = {}", self.text(name), self.text(value));
        let declared = field.child_by_field_name("type").unwrap_or(name).end_byte();
        let (created, creation) = self.creation(field, &assignment)?;
        let source = self.source;

        let (start, end, replacement) = if created < declared {
            let between = &source[created..declared];
            (created, value.end_byte(), format!("{creation}{between}"))
        } else {
            let between = &source[value.end_byte()..created];
            (declared, created, format!("{between}{creation}"))
        };

        Some(Fix {
            start,
            end,
            replacement,
            title: Some("Create the table in the constructor".to_owned()),
        })
    }

    fn problem(&self, field: Node) -> Option<Problem> {
        let name = field.child_by_field_name("name")?;
        let value = field
            .child_by_field_name("value")
            .filter(|value| value.kind() == "table_constructor")?;
        let held = format!("self.{}", self.text(name));
        let is_replaced = self
            .constructor()
            .is_some_and(|constructor| self.assigned(constructor).contains(&held.as_str()));
        let is_empty = value.named_children().is_empty();

        if self.is_static(field) || is_replaced || !is_empty && !self.is_changed(&held) {
            return None;
        }

        let problem = Problem::marking(
            self.source,
            field.start_byte(),
            field.end_byte(),
            Severity::Warning,
            format!(
                "Every object of this class shares the table in '{}'; create it in the constructor, or write 'static' if that is meant",
                self.text(name)
            ),
        );

        Some(match self.fix(field, name, value) {
            Some(fix) => problem.with_fix(fix),
            None => problem,
        })
    }
}

/// Tables that a class gives a field as its default, so that all its objects change the same one.
pub fn problems(source: &str) -> Vec<Problem> {
    if !source.contains(KEYWORD) {
        return Vec::new();
    }

    let tree = parse(source);

    found_in(tree.root_node(), &["class_declaration"])
        .into_iter()
        .flat_map(|node| {
            let class = Class { source, node };
            class
                .members("field_declaration")
                .filter_map(|field| class.problem(field))
                .collect::<Vec<Problem>>()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::problems;

    fn fixed(source: &str) -> Vec<String> {
        problems(source)
            .into_iter()
            .map(|problem| {
                problem.fix.map_or_else(String::new, |fix| {
                    format!(
                        "{}{}{}",
                        &source[..fix.start],
                        fix.replacement,
                        &source[fix.end..]
                    )
                })
            })
            .collect()
    }

    #[test]
    fn a_shared_table_moves_into_the_constructor() {
        for (source, wanted) in [
            (
                "class Cart\n\tpublic items = {}\n\n\tfn __construct(owner)\n\t\tself.owner = owner\n\tend\nend\n",
                "class Cart\n\tpublic items\n\n\tfn __construct(owner)\n\t\tself.items = {}\n\t\tself.owner = owner\n\tend\nend\n",
            ),
            (
                "class Cart\n\tfn __construct()\n\tend\n\n\titems: table = {}\nend\n",
                "class Cart\n\tfn __construct()\n\t\tself.items = {}\n\tend\n\n\titems: table\nend\n",
            ),
            (
                "class Cart\n\titems = {}\n\tcount = 0\nend\n",
                "class Cart\n\titems\n\tcount = 0\n\n\tfn __construct()\n\t\tself.items = {}\n\tend\nend\n",
            ),
            ("class Cart extends Base\n\titems = {}\nend\n", ""),
        ] {
            assert_eq!(fixed(source), [wanted]);
        }
    }

    #[test]
    fn a_filled_table_counts_only_when_a_method_changes_it() {
        for change in [
            "self.sizes.small = 2",
            "self.sizes[1] += 1",
            "table.insert(self.sizes, 1)",
            "self.sizes:insert(1)",
        ] {
            let source =
                format!("class A\n\tsizes = {{ 1 }}\n\tfn f()\n\t\t{change}\n\tend\nend\n");
            assert_eq!(problems(&source).len(), 1, "{change}");
        }

        for source in [
            "class A\n\tsizes = { 1 }\n\tfn f()\n\t\treturn self.sizes[1]\n\tend\nend\n",
            "class A\n\tstatic items = {}\nend\n",
            "class A\n\titems = {}\n\tfn __construct()\n\t\tself.items = {}\n\tend\nend\n",
            "class A\n\tcount = 1\nend\n",
            "local class = { items = {} }\n",
        ] {
            assert_eq!(problems(source).len(), 0, "{source}");
        }
    }
}
