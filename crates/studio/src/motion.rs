use std::collections::BTreeMap;

use astral_lint::syntax::concrete::{Node, parse};
use serde::{Deserialize, Serialize};

const ANIMATE: &str = "astral.ui.animate";
const ENTRANCE: &str = "astral.ui.entrance";
const THOUSANDTHS: f64 = 1000.0;

pub type Numbers = BTreeMap<String, f64>;

/// The numbers of an animation that the code names.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Motion {
    pub from: Numbers,
    pub to: Numbers,
    pub spring: Numbers,
}

/// A call that animates a view.
#[derive(Debug, PartialEq, Serialize)]
pub struct MotionCall {
    pub line: usize,
    /// What it animates, as the code writes it.
    pub what: String,
    /// Whether it plays as a view arrives and ends where Discord draws it.
    pub arrives: bool,
    pub motion: Motion,
    /// Parts worked out while the addon runs, which stay as they are.
    pub computed: Vec<String>,
}

#[derive(Deserialize)]
pub struct MotionEdit {
    pub source: String,
    pub call: usize,
    pub motion: Motion,
}

struct Table<'t> {
    node: Node<'t>,
    fields: Vec<(String, Node<'t>)>,
}

struct Found<'t> {
    call: Node<'t>,
    arguments: Vec<Node<'t>>,
    arrives: bool,
}

/// Replaces the bytes from the first to the second place with a text.
type Change = (usize, usize, String);

fn text_of<'s>(source: &'s str, node: Node) -> &'s str {
    &source[node.start_byte()..node.end_byte()]
}

fn written(value: f64) -> String {
    let rounded = (value * THOUSANDTHS).round() / THOUSANDTHS;

    (rounded + 0.0).to_string()
}

fn collect<'t>(source: &str, node: Node<'t>, found: &mut Vec<Found<'t>>) {
    if node.kind() == "function_call"
        && let Some(name) = node.child_by_field_name("name")
        && let Some(arguments) = node.child_by_field_name("arguments")
        && [ANIMATE, ENTRANCE].contains(&text_of(source, name))
    {
        found.push(Found {
            call: node,
            arguments: arguments
                .named_children()
                .into_iter()
                .filter(|argument| argument.kind() != "comment")
                .collect(),
            arrives: text_of(source, name) == ENTRANCE,
        });
    }

    for child in node.children() {
        collect(source, child, found);
    }
}

impl<'t> Table<'t> {
    fn read(source: &str, node: Node<'t>) -> Option<Self> {
        (node.kind() == "table_constructor").then(|| Self {
            node,
            fields: node
                .named_children()
                .into_iter()
                .filter(|child| child.kind() == "field")
                .filter_map(|field| {
                    let name = field.child_by_field_name("name")?;
                    let value = field.child_by_field_name("value")?;

                    (name.kind() == "identifier").then(|| (text_of(source, name).to_owned(), value))
                })
                .collect(),
        })
    }

    fn value(&self, name: &str) -> Option<Node<'t>> {
        self.fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, value)| *value)
    }

    fn add(&self, source: &str, fields: &[String], changes: &mut Vec<Change>) {
        if fields.is_empty() {
            return;
        }

        let inside = &source[self.node.start_byte() + 1..self.node.end_byte() - 1];
        let kept = inside.trim_end();
        let place = self.node.start_byte() + 1 + kept.len();

        let lead = match kept.chars().last() {
            None => " ",
            Some(',' | ';') => " ",
            Some(_) => ", ",
        };

        let close = if inside.len() == kept.len() { " " } else { "" };

        changes.push((place, place, format!("{lead}{}{close}", fields.join(", "))));
    }
}

fn number(source: &str, node: Node) -> Option<f64> {
    text_of(source, node)
        .replace(' ', "")
        .parse()
        .ok()
        .filter(|value: &f64| value.is_finite())
}

fn numbers(source: &str, part: &str, node: Option<Node>, computed: &mut Vec<String>) -> Numbers {
    let Some(node) = node.filter(|node| node.kind() != "nil") else {
        return Numbers::new();
    };

    let Some(table) = Table::read(source, node) else {
        computed.push(part.to_owned());
        return Numbers::new();
    };

    table
        .fields
        .iter()
        .filter_map(|(name, value)| {
            let number = number(source, *value);

            if number.is_none() {
                computed.push(format!("{part}.{name}"));
            }

            Some((name.clone(), number?))
        })
        .collect()
}

impl<'t> Found<'t> {
    fn options(&self, source: &str) -> Option<Table<'t>> {
        Table::read(source, *self.arguments.get(1)?)
    }

    fn parts(&self, source: &str) -> [(&'static str, Option<Node<'t>>); 3] {
        if self.arrives {
            let options = self.options(source);
            let part = |name| options.as_ref().and_then(|options| options.value(name));

            return [
                ("from", part("from")),
                ("to", None),
                ("spring", part("spring")),
            ];
        }

        [
            ("from", self.arguments.get(3).copied()),
            ("to", self.arguments.get(1).copied()),
            ("spring", self.arguments.get(2).copied()),
        ]
    }

    fn read(&self, source: &str) -> MotionCall {
        let mut computed = Vec::new();
        let [from, to, spring] = self
            .parts(source)
            .map(|(part, node)| numbers(source, part, node, &mut computed));

        if self.arrives && self.arguments.len() > 1 && self.options(source).is_none() {
            computed.extend(["from".to_owned(), "spring".to_owned()]);
        }

        MotionCall {
            line: source[..self.call.start_byte()].matches('\n').count() + 1,
            what: self
                .arguments
                .first()
                .map_or_else(String::new, |what| text_of(source, *what).to_owned()),
            arrives: self.arrives,
            motion: Motion { from, to, spring },
            computed,
        }
    }

    fn missing(&self, source: &str, parts: &BTreeMap<&str, String>, changes: &mut Vec<Change>) {
        if parts.is_empty() {
            return;
        }

        if self.arrives {
            let fields: Vec<String> = parts
                .iter()
                .map(|(part, table)| format!("{part} = {table}"))
                .collect();

            match self.arguments.get(1) {
                Some(node) => {
                    if let Some(options) = Table::read(source, *node) {
                        options.add(source, &fields, changes);
                    }
                }
                None => self.append(&[format!("{{ {} }}", fields.join(", "))], changes),
            }

            return;
        }

        let mut appended = Vec::new();
        let last = parts
            .keys()
            .map(|part| if *part == "from" { 3 } else { 2 })
            .max()
            .unwrap_or_default();

        for (place, part) in [(2, "spring"), (3, "from")] {
            let table = parts.get(part);

            match (self.arguments.get(place), table) {
                (Some(node), Some(table)) => {
                    changes.push((node.start_byte(), node.end_byte(), table.clone()));
                }
                (None, _) if place <= last => {
                    appended.push(table.cloned().unwrap_or_else(|| "nil".to_owned()));
                }
                _ => {}
            }
        }

        self.append(&appended, changes);
    }

    fn append(&self, arguments: &[String], changes: &mut Vec<Change>) {
        if let Some(last) = self.arguments.last().filter(|_| !arguments.is_empty()) {
            let place = last.end_byte();
            changes.push((place, place, format!(", {}", arguments.join(", "))));
        }
    }

    fn write(&self, source: &str, motion: &Motion) -> Vec<Change> {
        let before = self.read(source);
        let mut changes = Vec::new();
        let mut missing = BTreeMap::new();

        for (part, node) in self.parts(source) {
            let (old, new) = match part {
                "from" => (&before.motion.from, &motion.from),
                "to" => (&before.motion.to, &motion.to),
                _ => (&before.motion.spring, &motion.spring),
            };

            let is_computed = |name: &str| {
                before
                    .computed
                    .iter()
                    .any(|computed| computed == part || *computed == format!("{part}.{name}"))
            };

            let changed: Vec<(&String, String)> = new
                .iter()
                .filter(|(name, value)| !is_computed(name) && old.get(*name) != Some(*value))
                .map(|(name, value)| (name, written(*value)))
                .collect();

            if changed.is_empty() {
                continue;
            }

            let named = |(name, value): &(&String, String)| format!("{name} = {value}");

            let Some(table) = node.and_then(|node| Table::read(source, node)) else {
                let fields: Vec<String> = changed.iter().map(named).collect();
                missing.insert(part, format!("{{ {} }}", fields.join(", ")));
                continue;
            };

            let mut added = Vec::new();

            for change in &changed {
                match table.value(change.0) {
                    Some(value) => {
                        changes.push((value.start_byte(), value.end_byte(), change.1.clone()));
                    }
                    None => added.push(named(change)),
                }
            }

            table.add(source, &added, &mut changes);
        }

        self.missing(source, &missing, &mut changes);

        changes
    }
}

/// Lists the calls in a file that animate a view, in the order they are written.
pub fn calls(source: &str) -> Vec<MotionCall> {
    let tree = parse(source);
    let mut found = Vec::new();
    collect(source, tree.root_node(), &mut found);

    found.iter().map(|call| call.read(source)).collect()
}

/// Writes an animation's numbers into its call and leaves the rest of the file alone.
pub fn write(edit: &MotionEdit) -> Result<String, String> {
    let tree = parse(&edit.source);
    let mut found = Vec::new();
    collect(&edit.source, tree.root_node(), &mut found);
    let call = found.get(edit.call).ok_or("that animation is gone")?;
    let mut changes = call.write(&edit.source, &edit.motion);
    changes.sort_by_key(|(start, _, _)| std::cmp::Reverse(*start));

    Ok(changes
        .into_iter()
        .fold(edit.source.clone(), |mut source, (start, end, text)| {
            source.replace_range(start..end, &text);
            source
        }))
}

#[cfg(test)]
mod tests {
    use super::{Motion, MotionEdit, Numbers, calls, write};

    const SOURCE: &str = "local size = 2\nastral.ui.animate(node, { scale = 1.2, opacity = size }, { stiffness = 200 })\nfn arrive()\n\tastral.ui.entrance(\"message.\", { from = { translate_y = -20 } })\n\tastral.ui.animate(node.id, { rotation = 90 })\n\tastral.ui.entrance(\"toast\")\nend\n";

    fn numbers(values: &[(&str, f64)]) -> Numbers {
        values
            .iter()
            .map(|(name, value)| ((*name).to_owned(), *value))
            .collect()
    }

    fn changed(call: usize, change: impl FnOnce(&mut Motion)) -> String {
        let mut motion = calls(SOURCE)[call].motion.clone();
        change(&mut motion);

        write(&MotionEdit {
            source: SOURCE.to_owned(),
            call,
            motion,
        })
        .expect("the changed code")
    }

    #[test]
    fn finds_what_the_code_animates() {
        let found = calls(SOURCE);
        let lines: Vec<(usize, &str, bool)> = found
            .iter()
            .map(|call| (call.line, call.what.as_str(), call.arrives))
            .collect();

        assert_eq!(
            lines,
            [
                (2, "node", false),
                (4, "\"message.\"", true),
                (5, "node.id", false),
                (6, "\"toast\"", true)
            ]
        );
        assert_eq!(found[0].motion.to, numbers(&[("scale", 1.2)]));
        assert_eq!(found[0].motion.spring, numbers(&[("stiffness", 200.0)]));
        assert_eq!(found[0].computed, ["to.opacity"]);
        assert_eq!(found[1].motion.from, numbers(&[("translate_y", -20.0)]));
    }

    #[test]
    fn the_same_numbers_change_nothing() {
        for call in 0..4 {
            assert_eq!(changed(call, |_| {}), SOURCE);
        }
    }

    #[test]
    fn writes_only_the_numbers_that_changed() {
        let code = changed(0, |motion| {
            motion.to.insert("scale".to_owned(), 1.5);
            motion.to.insert("opacity".to_owned(), 0.0);
            motion.to.insert("translate_x".to_owned(), 12.0);
            motion.spring.insert("damping".to_owned(), 14.123_456);
        });

        assert_eq!(
            code,
            SOURCE.replace(
                "{ scale = 1.2, opacity = size }, { stiffness = 200 }",
                "{ scale = 1.5, opacity = size, translate_x = 12 }, { stiffness = 200, damping = 14.123 }"
            )
        );
    }

    #[test]
    fn adds_the_parts_a_call_leaves_out() {
        let from = |motion: &mut Motion| {
            motion.from.insert("opacity".to_owned(), 0.0);
        };

        assert!(changed(0, from).contains("{ stiffness = 200 }, { opacity = 0 })"));
        assert!(changed(2, from).contains("{ rotation = 90 }, nil, { opacity = 0 })"));
        assert!(changed(3, from).contains("\"toast\", { from = { opacity = 0 } })"));
        assert!(changed(1, from).contains("{ from = { translate_y = -20, opacity = 0 } })"));
        assert!(
            changed(1, |motion| {
                motion.spring.insert("stiffness".to_owned(), 90.0);
            })
            .contains("{ from = { translate_y = -20 }, spring = { stiffness = 90 } })")
        );
    }
}
