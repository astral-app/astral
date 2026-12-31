use std::fmt::Write;
use std::path::Path;

use astral_tools_build::repo;

const USAGE: &str = "usage: astral yoga-cases <yoga/tests/generated>";
const TABLE: &str = "crates/yoga/tests/cases.txt";
const TEST_START: &str = "TEST(YogaTest, ";
const SETTER: &str = "YGNodeStyleSet";
const GRID: &str = "Grid";
const DIRECTIONS: [&str; 2] = ["YGDirectionLTR", "YGDirectionRTL"];
const SIDES: [&str; 4] = ["Left", "Top", "Width", "Height"];
const KEYWORDS: [&str; 4] = ["Auto", "MaxContent", "FitContent", "Stretch"];
const INDENT: &str = "  ";

pub struct Table {
    pub cases: usize,
    pub boxes: usize,
    pub grid_cases: usize,
    pub text: String,
}

struct Node<'a> {
    name: &'a str,
    depth: usize,
    children: usize,
    properties: Vec<String>,
    boxes: [[Option<f32>; 4]; 2],
}

#[derive(Default)]
struct Case<'a> {
    options: Vec<String>,
    nodes: Vec<Node<'a>>,
    layouts: usize,
}

struct Call<'a> {
    declared: Option<&'a str>,
    name: &'a str,
    arguments: Vec<&'a str>,
}

fn split_outside(text: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut start, mut depth, mut quoted) = (0, 0_usize, false);

    for (index, letter) in text.char_indices() {
        match letter {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth = depth.saturating_sub(1),
            _ if letter == separator && !quoted && depth == 0 => {
                parts.push(text[start..index].trim());
                start = index + letter.len_utf8();
            }
            _ => {}
        }
    }

    parts.push(text[start..].trim());
    parts.retain(|part| !part.is_empty());
    parts
}

fn call(statement: &str) -> Option<Call<'_>> {
    let (head, rest) = statement.split_once('(')?;

    let (declared, name) = match head.split_once('=') {
        Some((left, name)) => (left.split_whitespace().last(), name.trim()),
        None => (None, head.trim()),
    };

    Some(Call {
        declared,
        name,
        arguments: split_outside(rest.strip_suffix(')')?, ','),
    })
}

pub fn snake_case(name: &str) -> String {
    let mut snake = String::new();

    for (index, letter) in name.char_indices() {
        if letter.is_uppercase() && index > 0 {
            snake.push('_');
        }

        snake.extend(letter.to_lowercase());
    }

    snake
}

fn number(text: &str) -> Result<f32, String> {
    text.trim_end_matches('f')
        .parse()
        .map_err(|_| format!("{text} is not a number"))
}

fn after_prefix(value: &str, prefixes: &[&str]) -> Option<String> {
    prefixes
        .iter()
        .find_map(|prefix| value.strip_prefix(prefix))
        .map(snake_case)
}

fn keyword(value: &str) -> Option<String> {
    after_prefix(
        value,
        &[
            "YGAlign",
            "YGBoxSizing",
            "YGDisplay",
            "YGFlexDirection",
            "YGJustify",
            "YGOverflow",
            "YGPositionType",
            "YGWrap",
        ],
    )
}

fn property(setter: &str, arguments: &[&str]) -> Result<String, String> {
    let (name, unit) = match setter.strip_suffix("Percent") {
        Some(name) => (name, "%"),
        None => (setter, ""),
    };

    let sizing = KEYWORDS
        .iter()
        .find_map(|word| setter.strip_suffix(word).map(|name| (name, *word)));
    let place = arguments
        .first()
        .and_then(|argument| after_prefix(argument, &["YGEdge", "YGGutter"]));
    let values = &arguments[usize::from(place.is_some())..];
    let place = place.map_or_else(String::new, |place| format!(".{place}"));

    match (values, sizing) {
        ([], Some((name, word))) => Ok(format!("{}{place}={}", snake_case(name), snake_case(word))),
        ([value], _) => {
            let value = match keyword(value) {
                Some(word) => word,
                None => format!("{}{unit}", number(value)?),
            };

            Ok(format!("{}{place}={value}", snake_case(name)))
        }
        _ => Err(format!("{SETTER}{setter} has unknown arguments")),
    }
}

impl<'a> Case<'a> {
    fn node(&mut self, name: &str) -> Result<&mut Node<'a>, String> {
        self.nodes
            .iter_mut()
            .find(|node| node.name == name)
            .ok_or_else(|| format!("{name} was never made"))
    }

    fn insert(&mut self, parent: &str, child: &str, index: &str) -> Result<(), String> {
        if self.nodes.last().is_none_or(|node| node.name != child) {
            return Err(format!("{child} is inserted after another node was made"));
        }

        let parent = self.node(parent)?;

        if index != parent.children.to_string() {
            return Err(format!("{child} is not inserted last"));
        }

        parent.children += 1;
        let depth = parent.depth + 1;
        self.node(child)?.depth = depth;

        Ok(())
    }

    fn expect(&mut self, value: &str, getter: &str) -> Result<(), String> {
        let getter = call(getter).ok_or_else(|| format!("{getter} is not a call"))?;
        let side = getter
            .name
            .strip_prefix("YGNodeLayoutGet")
            .and_then(|side| SIDES.iter().position(|known| *known == side))
            .ok_or_else(|| format!("{} is unknown", getter.name))?;
        let layout = self
            .layouts
            .checked_sub(1)
            .ok_or("a box is checked before any layout")?;
        let name = getter.arguments.first().copied().unwrap_or_default();
        let value = number(value)?;

        match self.node(name)?.boxes[layout][side].replace(value) {
            None => Ok(()),
            Some(_) => Err(format!("{name} is checked twice")),
        }
    }

    fn apply(&mut self, call: &Call<'a>) -> Result<(), String> {
        match (call.name, call.arguments.as_slice()) {
            (
                "YGConfigNew" | "YGConfigFree" | "YGNodeFreeRecursive" | "YGNodeSetMeasureFunc",
                _,
            ) => {}
            ("YGConfigSetErrata", [_, value]) => {
                let errata = after_prefix(value, &["YGErrata"])
                    .ok_or_else(|| format!("{value} is no errata"))?;
                self.options.push(format!("errata={errata}"));
            }
            ("YGConfigSetExperimentalFeatureEnabled", [_, value, "true"]) => {
                let feature = after_prefix(value, &["YGExperimentalFeature"])
                    .ok_or_else(|| format!("{value} is no feature"))?;
                self.options.push(format!("feature={feature}"));
            }
            ("YGNodeNewWithConfig", _) => self.nodes.push(Node {
                name: call.declared.ok_or("a node has no name")?,
                depth: 0,
                children: 0,
                properties: Vec::new(),
                boxes: Default::default(),
            }),
            ("YGNodeInsertChild", [parent, child, index]) => self.insert(parent, child, index)?,
            ("YGNodeSetContext", [node, text]) => {
                let start = text.find('"').ok_or("a context is not text")?;
                let property = format!("text={}", &text[start..]);
                self.node(node)?.properties.push(property);
            }
            ("YGNodeCalculateLayout", ["root", "YGUndefined", "YGUndefined", direction])
                if DIRECTIONS.get(self.layouts) == Some(direction) =>
            {
                self.layouts += 1;
            }
            ("ASSERT_FLOAT_EQ", [value, getter]) => self.expect(value, getter)?,
            (name, [node, arguments @ ..]) if name.starts_with(SETTER) => {
                let property = property(&name[SETTER.len()..], arguments)?;
                self.node(node)?.properties.push(property);
            }
            (name, _) => return Err(format!("{name} is unknown")),
        }

        Ok(())
    }

    fn write(&self, name: &str, table: &mut Table) -> Result<(), String> {
        let mut heading = vec![format!("case {name}")];
        heading.extend(self.options.iter().cloned());
        let _ = writeln!(table.text, "\n{}", heading.join(" "));

        for node in &self.nodes {
            let _ = write!(
                table.text,
                "{}{}",
                INDENT.repeat(node.depth),
                if node.properties.is_empty() {
                    "-".to_owned()
                } else {
                    node.properties.join(" ")
                }
            );

            for sides in node.boxes {
                let sides: Option<Vec<String>> = sides
                    .iter()
                    .map(|side| side.map(|value| value.to_string()))
                    .collect();
                let sides = sides.ok_or_else(|| format!("{} has an incomplete box", node.name))?;
                let _ = write!(table.text, " | {}", sides.join(" "));
                table.boxes += 1;
            }

            table.text.push('\n');
        }

        table.cases += 1;

        Ok(())
    }
}

fn convert_case(name: &str, body: &str, table: &mut Table) -> Result<(), String> {
    let mut case = Case::default();

    for statement in split_outside(body, ';') {
        let call = call(statement).ok_or_else(|| format!("{statement} is not a call"))?;
        case.apply(&call)?;
    }

    case.write(name, table)
}

/// Turns Yoga's generated C++ tests, given as file names and texts, into the table its Rust port is tested with.
pub fn convert(files: &[(String, String)]) -> Result<Table, String> {
    let mut table = Table {
        cases: 0,
        boxes: 0,
        grid_cases: 0,
        text: String::new(),
    };

    for (file, text) in files {
        for test in text.split(TEST_START).skip(1) {
            let (name, rest) = test
                .split_once(") {")
                .ok_or_else(|| format!("{file}: a test has no body"))?;
            let body = rest.rsplit_once("\n}").map_or(rest, |(body, _)| body);

            if body.contains(GRID) {
                table.grid_cases += 1;
                continue;
            }

            convert_case(name, body, &mut table)
                .map_err(|error| format!("{file}: {name}: {error}"))?;
        }
    }

    table.text = format!(
        "{} cases, {} boxes\n{}",
        table.cases, table.boxes, table.text
    );

    Ok(table)
}

fn generated_tests(folder: &Path) -> Result<Vec<(String, String)>, String> {
    let entries =
        std::fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut files = Vec::new();

    for path in entries.flatten().map(|entry| entry.path()) {
        if path.extension().is_some_and(|extension| extension == "cpp") {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            files.push((name.into_owned(), repo::read(&path)?));
        }
    }

    files.sort();

    if files.is_empty() {
        return Err(format!("{} has no .cpp files", folder.display()));
    }

    Ok(files)
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let [folder] = arguments else {
        return Err(USAGE.into());
    };

    let table = convert(&generated_tests(Path::new(folder))?)?;
    let path = repo::path(&[TABLE]);
    std::fs::write(&path, &table.text)
        .map_err(|error| format!("Failed to write {}: {error}", path.display()))?;
    println!(
        "{}: {} cases with {} boxes; left out {} that use grid",
        path.display(),
        table.cases,
        table.boxes,
        table.grid_cases
    );

    Ok(())
}
