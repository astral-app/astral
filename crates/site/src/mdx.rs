use std::collections::{BTreeSet, HashMap};

use markdown::mdast::{
    AlignKind, AttributeContent, AttributeValue, Code, Heading, InlineCode, List, ListItem, Node,
    Table,
};
use markdown::{Constructs, ParseOptions};
use serde_json::Value;

use crate::highlight::highlighted;
use crate::mdast_text::to_string;
use crate::slug::Slugger;

const COMPONENT_TAGS: [&str; 2] = ["a", "pre"];
const TABLE_TAGS: [&str; 5] = ["table", "tbody", "thead", "tfoot", "tr"];
const ITALIC: u64 = 1;
const BOLD: u64 = 2;
const UNDERLINE: u64 = 4;

#[derive(Clone, Debug, PartialEq)]
pub enum Prop {
    Text(String),
    Style(Vec<(String, String)>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Attribute {
    Spread(String),
    Bare(String),
    Literal(String, String),
    Expression(String, String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Hast {
    Element {
        tag: String,
        props: Vec<(String, Prop)>,
        children: Vec<Hast>,
    },
    Text(String),
    Jsx {
        name: Option<String>,
        attributes: Vec<Attribute>,
        children: Vec<Hast>,
    },
    Expression(String),
}

fn element(tag: &str, props: Vec<(&str, Prop)>, children: Vec<Hast>) -> Hast {
    Hast::Element {
        tag: tag.to_owned(),
        props: props
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
        children,
    }
}

fn text(value: &str) -> Prop {
    Prop::Text(value.to_owned())
}

pub fn parse(source: &str) -> Result<Node, String> {
    let options = ParseOptions {
        constructs: Constructs {
            frontmatter: true,
            gfm_autolink_literal: true,
            gfm_footnote_definition: true,
            gfm_label_start_footnote: true,
            gfm_strikethrough: true,
            gfm_table: true,
            gfm_task_list_item: true,
            ..Constructs::mdx()
        },
        ..ParseOptions::default()
    };

    markdown::to_mdast(source, &options).map_err(|message| message.to_string())
}

fn is_markdown_whitespace(value: &str) -> bool {
    value
        .chars()
        .all(|character| matches!(character, ' ' | '\t' | '\n' | '\r' | '\u{c}'))
}

fn unravelled(node: &Node) -> Option<Vec<&Node>> {
    let Node::Paragraph(paragraph) = node else {
        return None;
    };
    let mut has_jsx = false;

    for child in &paragraph.children {
        match child {
            Node::MdxJsxTextElement(_) | Node::MdxTextExpression(_) => has_jsx = true,
            Node::Text(text) if is_markdown_whitespace(&text.value) => {}
            _ => return None,
        }
    }

    has_jsx.then(|| {
        paragraph
            .children
            .iter()
            .filter(
                |child| !matches!(child, Node::Text(text) if is_markdown_whitespace(&text.value)),
            )
            .collect()
    })
}

fn flattened(children: &[Node]) -> Vec<&Node> {
    children
        .iter()
        .flat_map(|child| unravelled(child).unwrap_or_else(|| vec![child]))
        .collect()
}

fn trim_line(line: &str, start: bool, end: bool) -> &str {
    let line = if start {
        line.trim_start_matches([' ', '\t'])
    } else {
        line
    };

    if end {
        line.trim_end_matches([' ', '\t'])
    } else {
        line
    }
}

fn trim_lines(value: &str) -> String {
    let mut result = String::new();
    let mut rest = value;
    let mut first = true;

    while let Some(index) = rest.find(['\n', '\r']) {
        let ending = if rest[index..].starts_with("\r\n") {
            2
        } else {
            1
        };
        result.push_str(trim_line(&rest[..index], !first, true));
        result.push_str(&rest[index..index + ending]);
        rest = &rest[index + ending..];
        first = false;
    }

    result.push_str(trim_line(rest, !first, false));
    result
}

fn wrap(nodes: Vec<Hast>, loose: bool) -> Vec<Hast> {
    let mut result = Vec::new();

    if loose {
        result.push(Hast::Text("\n".to_owned()));
    }

    for (index, node) in nodes.into_iter().enumerate() {
        if index > 0 {
            result.push(Hast::Text("\n".to_owned()));
        }
        result.push(node);
    }

    if loose && result.len() > 1 {
        result.push(Hast::Text("\n".to_owned()));
    }

    result
}

fn trim_markdown_space_start(nodes: &mut [Hast]) {
    let [node] = nodes else {
        return;
    };
    let target = match node {
        Hast::Text(value) => Some(value),
        Hast::Element { children, .. } => match children.first_mut() {
            Some(Hast::Text(value)) => Some(value),
            _ => None,
        },
        _ => None,
    };

    if let Some(value) = target {
        *value = value.trim_start_matches([' ', '\t']).to_owned();
    }
}

fn normalize_uri(url: &str) -> String {
    let bytes = url.as_bytes();
    let mut result = String::new();
    let mut index = 0;

    while index < bytes.len() {
        let byte = bytes[index];
        let valid_escape = byte == b'%'
            && index + 2 < bytes.len()
            && bytes[index + 1].is_ascii_hexdigit()
            && bytes[index + 2].is_ascii_hexdigit();
        let allowed = byte.is_ascii_alphanumeric()
            || matches!(byte, b'!' | b'#' | b'$' | b'&'..=b';' | b'=' | b'?'..=b'Z' | b'_' | b'a'..=b'z' | b'~');

        if valid_escape {
            result.push_str(&url[index..index + 3]);
            index += 3;
        } else if allowed {
            result.push(char::from(byte));
            index += 1;
        } else {
            result.push_str(&format!("%{byte:02X}"));
            index += 1;
        }
    }

    result
}

fn run_style(run: &Value) -> Prop {
    let token = run.get(1).and_then(Value::as_str).unwrap_or("foreground");
    let flags = run.get(2).and_then(Value::as_u64).unwrap_or(0);
    let mut style = vec![("color".to_owned(), format!("var(--shiki-{token})"))];

    if flags & ITALIC != 0 {
        style.push(("font-style".to_owned(), "italic".to_owned()));
    }
    if flags & BOLD != 0 {
        style.push(("font-weight".to_owned(), "bold".to_owned()));
    }
    if flags & UNDERLINE != 0 {
        style.push(("text-decoration".to_owned(), "underline".to_owned()));
    }

    Prop::Style(style)
}

fn run_spans(runs: &[Value]) -> Vec<Hast> {
    runs.iter()
        .map(|run| {
            let value = run.get(0).and_then(Value::as_str).unwrap_or_default();
            element(
                "span",
                vec![("style", run_style(run))],
                vec![Hast::Text(value.to_owned())],
            )
        })
        .collect()
}

fn highlighted_lines(code: &str, language: &str) -> Vec<Vec<Value>> {
    highlighted(code, language)
        .get("lines")
        .and_then(Value::as_array)
        .map(|lines| {
            lines
                .iter()
                .map(|line| line.as_array().cloned().unwrap_or_default())
                .collect()
        })
        .unwrap_or_default()
}

fn title_of(meta: &str) -> String {
    let Some(rest) = meta.strip_prefix("title=") else {
        return meta.to_owned();
    };

    for quote in ['"', '\''] {
        if rest.len() >= 2 && rest.starts_with(quote) && rest.ends_with(quote) {
            return rest[1..rest.len() - 1].to_owned();
        }
    }

    meta.to_owned()
}

fn code_block(code: &Code) -> Hast {
    let language = code
        .lang
        .as_deref()
        .filter(|lang| !lang.is_empty())
        .unwrap_or("text");
    let mut props = vec![
        ("class", text("shiki astral")),
        (
            "style",
            Prop::Style(vec![
                (
                    "background-color".to_owned(),
                    "var(--shiki-background)".to_owned(),
                ),
                ("color".to_owned(), "var(--shiki-foreground)".to_owned()),
            ]),
        ),
        ("tabindex", text("0")),
        ("data-language", text(language)),
    ];
    let meta = code.meta.as_deref().map(str::trim).unwrap_or_default();

    if !meta.is_empty() {
        props.push(("data-title", Prop::Text(title_of(meta))));
    }

    let lines = highlighted_lines(&code.value, language);
    let mut children = Vec::new();

    for (index, runs) in lines.iter().enumerate() {
        if index > 0 {
            children.push(Hast::Text("\n".to_owned()));
        }
        children.push(element(
            "span",
            vec![("class", text("line"))],
            run_spans(runs),
        ));
    }

    element(
        "pre",
        props,
        vec![element(
            "code",
            vec![("class", Prop::Text(format!("language-{language}")))],
            children,
        )],
    )
}

fn inline_language(value: &str) -> Option<(&str, &str)> {
    let open = value.strip_suffix('}')?.rfind("{:")?;
    let language = &value[open + 2..value.len() - 1];

    (!language.is_empty()
        && language
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-')))
    .then(|| (&value[..open], language))
}

fn inline_code(code: &InlineCode) -> Hast {
    let value = code.value.replace("\r\n", " ").replace(['\n', '\r'], " ");

    match inline_language(&value) {
        Some((source, language)) => {
            let runs = highlighted_lines(source, language)
                .into_iter()
                .next()
                .unwrap_or_default();
            element(
                "code",
                vec![("class", text("shiki-inline"))],
                run_spans(&runs),
            )
        }
        None => element("code", vec![], vec![Hast::Text(value)]),
    }
}

fn list_item_loose(item: &ListItem) -> bool {
    item.spread
}

fn list_loose(list: &List) -> bool {
    list.spread
        || list
            .children
            .iter()
            .any(|child| matches!(child, Node::ListItem(item) if list_item_loose(item)))
}

fn is_paragraph(node: &Hast) -> bool {
    matches!(node, Hast::Element { tag, .. } if tag == "p")
}

fn jsx_attributes(attributes: &[AttributeContent]) -> Vec<Attribute> {
    attributes
        .iter()
        .map(|attribute| match attribute {
            AttributeContent::Expression(expression) => Attribute::Spread(expression.value.clone()),
            AttributeContent::Property(property) => match &property.value {
                None => Attribute::Bare(property.name.clone()),
                Some(AttributeValue::Literal(value)) => {
                    Attribute::Literal(property.name.clone(), value.clone())
                }
                Some(AttributeValue::Expression(expression)) => {
                    Attribute::Expression(property.name.clone(), expression.value.clone())
                }
            },
        })
        .collect()
}

fn align_style(align: Option<&AlignKind>) -> Vec<(&'static str, Prop)> {
    let value = match align {
        Some(AlignKind::Left) => "left",
        Some(AlignKind::Right) => "right",
        Some(AlignKind::Center) => "center",
        _ => return vec![],
    };

    vec![(
        "style",
        Prop::Style(vec![("text-align".to_owned(), value.to_owned())]),
    )]
}

struct Converter<'a> {
    definitions: HashMap<String, (&'a str, Option<&'a str>)>,
    slug: Slugger,
    level: usize,
}

impl<'a> Converter<'a> {
    fn collect_definitions(&mut self, node: &'a Node) {
        if let Node::Definition(definition) = node {
            self.definitions
                .entry(definition.identifier.to_lowercase())
                .or_insert((definition.url.as_str(), definition.title.as_deref()));
        }

        for child in node.children().into_iter().flatten() {
            self.collect_definitions(child);
        }
    }

    fn all(&mut self, children: &[Node]) -> Result<Vec<Hast>, String> {
        self.level += 1;
        let mut values = Vec::new();
        let mut after_break = false;

        for node in flattened(children) {
            let mut result = self.one(node)?;

            if after_break {
                trim_markdown_space_start(&mut result);
            }

            after_break = matches!(node, Node::Break(_));
            values.extend(result);
        }

        self.level -= 1;
        Ok(values)
    }

    fn heading(&mut self, node: &Node, heading: &Heading) -> Result<Hast, String> {
        let tag = format!("h{}", heading.depth);
        let children = self.all(&heading.children)?;

        if self.level != 1 {
            return Ok(element(&tag, vec![], children));
        }

        let id = self.slug.slug(&to_string(node));

        if heading.depth != 2 && heading.depth != 3 {
            return Ok(element(&tag, vec![("id", Prop::Text(id))], children));
        }

        let anchor = element(
            "a",
            vec![
                ("href", Prop::Text(format!("#{id}"))),
                ("class", text("doc-anchor")),
            ],
            children,
        );

        Ok(element(
            &tag,
            vec![
                ("id", Prop::Text(id)),
                ("class", Prop::Text(format!("doc-{tag}"))),
            ],
            vec![anchor],
        ))
    }

    fn list(&mut self, list: &List) -> Result<Hast, String> {
        let loose = list_loose(list);
        let mut items = Vec::new();

        for child in &list.children {
            let Node::ListItem(item) = child else {
                items.extend(self.one(child)?);
                continue;
            };
            items.push(self.list_item(item, loose)?);
        }

        let mut props = vec![];
        if let Some(start) = list.start.filter(|start| *start != 1) {
            props.push(("start", Prop::Text(start.to_string())));
        }

        let tag = if list.ordered { "ol" } else { "ul" };
        Ok(element(tag, props, wrap(items, true)))
    }

    fn list_item(&mut self, item: &ListItem, loose: bool) -> Result<Hast, String> {
        if item.checked.is_some() {
            return Err("task list items are not supported in the docs".to_owned());
        }

        let results = self.all(&item.children)?;
        let tail_needs_break = results
            .last()
            .is_some_and(|tail| loose || !is_paragraph(tail));
        let mut children = Vec::new();

        for (index, child) in results.into_iter().enumerate() {
            if loose || index != 0 || !is_paragraph(&child) {
                children.push(Hast::Text("\n".to_owned()));
            }

            match child {
                Hast::Element {
                    tag,
                    children: inner,
                    ..
                } if tag == "p" && !loose => children.extend(inner),
                other => children.push(other),
            }
        }

        if tail_needs_break {
            children.push(Hast::Text("\n".to_owned()));
        }

        Ok(element("li", vec![], children))
    }

    fn table(&mut self, table: &Table) -> Result<Hast, String> {
        let mut rows = Vec::new();

        for (row_index, row) in table.children.iter().enumerate() {
            let Node::TableRow(row) = row else {
                continue;
            };
            let tag = if row_index == 0 { "th" } else { "td" };
            let length = if table.align.is_empty() {
                row.children.len()
            } else {
                table.align.len()
            };
            let mut cells = Vec::new();

            for cell_index in 0..length {
                let children = match row.children.get(cell_index) {
                    Some(Node::TableCell(cell)) => self.all(&cell.children)?,
                    _ => vec![],
                };
                cells.push(element(
                    tag,
                    align_style(table.align.get(cell_index)),
                    children,
                ));
            }

            rows.push(element("tr", vec![], wrap(cells, true)));
        }

        let mut content = Vec::new();
        let mut rows = rows.into_iter();

        if let Some(head) = rows.next() {
            content.push(element("thead", vec![], wrap(vec![head], true)));
        }

        let body: Vec<Hast> = rows.collect();
        if !body.is_empty() {
            content.push(element("tbody", vec![], wrap(body, true)));
        }

        Ok(element(
            "div",
            vec![("class", text("doc-table"))],
            vec![element("table", vec![], wrap(content, true))],
        ))
    }

    fn reference(&mut self, identifier: &str) -> Option<(&'a str, Option<&'a str>)> {
        self.definitions.get(&identifier.to_lowercase()).copied()
    }

    fn link_props(url: &str, title: Option<&str>, key: &'static str) -> Vec<(&'static str, Prop)> {
        let mut props = vec![(key, Prop::Text(normalize_uri(url)))];

        if let Some(title) = title {
            props.push(("title", text(title)));
        }

        props
    }

    fn one(&mut self, node: &Node) -> Result<Vec<Hast>, String> {
        let single = |hast: Hast| Ok(vec![hast]);

        match node {
            Node::Paragraph(paragraph) => {
                let children = self.all(&paragraph.children)?;
                single(element("p", vec![], children))
            }
            Node::Heading(heading) => {
                let hast = self.heading(node, heading)?;
                single(hast)
            }
            Node::ThematicBreak(_) => single(element("hr", vec![], vec![])),
            Node::Blockquote(quote) => {
                let children = self.all(&quote.children)?;
                single(element("blockquote", vec![], wrap(children, true)))
            }
            Node::List(list) => {
                let hast = self.list(list)?;
                single(hast)
            }
            Node::ListItem(item) => {
                let loose = list_item_loose(item);
                let hast = self.list_item(item, loose)?;
                single(hast)
            }
            Node::Code(code) => single(code_block(code)),
            Node::InlineCode(code) => single(inline_code(code)),
            Node::Emphasis(emphasis) => {
                let children = self.all(&emphasis.children)?;
                single(element("em", vec![], children))
            }
            Node::Strong(strong) => {
                let children = self.all(&strong.children)?;
                single(element("strong", vec![], children))
            }
            Node::Delete(delete) => {
                let children = self.all(&delete.children)?;
                single(element("del", vec![], children))
            }
            Node::Break(_) => Ok(vec![
                element("br", vec![], vec![]),
                Hast::Text("\n".to_owned()),
            ]),
            Node::Text(value) => single(Hast::Text(trim_lines(&value.value))),
            Node::Link(link) => {
                let children = self.all(&link.children)?;
                single(element(
                    "a",
                    Self::link_props(&link.url, link.title.as_deref(), "href"),
                    children,
                ))
            }
            Node::Image(image) => {
                let mut props = vec![
                    ("src", Prop::Text(normalize_uri(&image.url))),
                    ("alt", text(&image.alt)),
                ];
                if let Some(title) = &image.title {
                    props.push(("title", text(title)));
                }
                single(element("img", props, vec![]))
            }
            Node::LinkReference(link) => {
                let children = self.all(&link.children)?;
                match self.reference(&link.identifier) {
                    Some((url, title)) => {
                        single(element("a", Self::link_props(url, title, "href"), children))
                    }
                    None => {
                        let mut reverted = vec![Hast::Text("[".to_owned())];
                        reverted.extend(children);
                        reverted.push(Hast::Text("]".to_owned()));
                        Ok(reverted)
                    }
                }
            }
            Node::ImageReference(image) => match self.reference(&image.identifier) {
                Some((url, title)) => {
                    let mut props = vec![
                        ("src", Prop::Text(normalize_uri(url))),
                        ("alt", text(&image.alt)),
                    ];
                    if let Some(title) = title {
                        props.push(("title", text(title)));
                    }
                    single(element("img", props, vec![]))
                }
                None => single(Hast::Text(format!("![{}]", image.alt))),
            },
            Node::Table(table) => {
                let hast = self.table(table)?;
                single(hast)
            }
            Node::MdxJsxFlowElement(jsx) => {
                let children = self.all(&jsx.children)?;
                single(Hast::Jsx {
                    name: jsx.name.clone(),
                    attributes: jsx_attributes(&jsx.attributes),
                    children,
                })
            }
            Node::MdxJsxTextElement(jsx) => {
                let children = self.all(&jsx.children)?;
                single(Hast::Jsx {
                    name: jsx.name.clone(),
                    attributes: jsx_attributes(&jsx.attributes),
                    children,
                })
            }
            Node::MdxFlowExpression(expression) => {
                single(Hast::Expression(expression.value.clone()))
            }
            Node::MdxTextExpression(expression) => {
                single(Hast::Expression(expression.value.clone()))
            }
            Node::Definition(_) | Node::Yaml(_) | Node::Toml(_) => Ok(vec![]),
            other => Err(format!("{} is not supported in the docs", node_kind(other))),
        }
    }
}

fn node_kind(node: &Node) -> &'static str {
    match node {
        Node::MdxjsEsm(_) => "import/export",
        Node::Html(_) => "raw HTML",
        Node::FootnoteDefinition(_) | Node::FootnoteReference(_) => "a footnote",
        Node::Math(_) | Node::InlineMath(_) => "math",
        _ => "this markdown",
    }
}

pub fn to_hast(source: &str) -> Result<Vec<Hast>, String> {
    let tree = parse(source)?;
    let mut converter = Converter {
        definitions: HashMap::new(),
        slug: Slugger::default(),
        level: 0,
    };
    converter.collect_definitions(&tree);
    let children = converter.all(tree.children().map_or(&[], Vec::as_slice))?;

    Ok(wrap(children, false))
}

fn is_identifier(name: &str) -> bool {
    let mut characters = name.chars();

    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_' || first == '$')
        && characters.all(|character| {
            character.is_ascii_alphanumeric() || character == '_' || character == '$'
        })
}

fn quoted(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_owned())
}

fn attribute_value(value: &str) -> String {
    let plain = !value.contains(['"', '&', '{', '}', '<', '>', '\n', '\r', '\\']);

    if plain {
        format!("\"{value}\"")
    } else {
        format!("{{{}}}", quoted(value))
    }
}

fn style_object(style: &[(String, String)]) -> String {
    let entries: Vec<String> = style
        .iter()
        .map(|(key, value)| {
            let key = if is_identifier(key) {
                key.clone()
            } else {
                quoted(key)
            };
            format!("{key}: {}", quoted(value))
        })
        .collect();

    format!("{{{{{}}}}}", entries.join(", "))
}

fn is_whitespace_text(node: &Hast) -> bool {
    matches!(node, Hast::Text(value) if is_markdown_whitespace(value))
}

fn printed(child: &Hast, drop_whitespace: bool) -> bool {
    match child {
        Hast::Text(value) if value.is_empty() => false,
        _ => !(drop_whitespace && is_whitespace_text(child)),
    }
}

fn print_children(children: &[Hast], drop_whitespace: bool, out: &mut String) {
    for child in children {
        if printed(child, drop_whitespace) {
            print(child, out);
        }
    }
}

fn print_tag(
    name: &str,
    attributes: &[String],
    children: &[Hast],
    drop_whitespace: bool,
    out: &mut String,
) {
    out.push('<');
    out.push_str(name);

    for attribute in attributes {
        out.push(' ');
        out.push_str(attribute);
    }

    let has_children = children.iter().any(|child| printed(child, drop_whitespace));

    if !has_children {
        out.push_str(if name.is_empty() { "></>" } else { " />" });
        return;
    }

    out.push('>');
    print_children(children, drop_whitespace, out);
    out.push_str("</");
    out.push_str(name);
    out.push('>');
}

fn print(node: &Hast, out: &mut String) {
    match node {
        Hast::Text(value) => {
            out.push('{');
            out.push_str(&quoted(value));
            out.push('}');
        }
        Hast::Expression(value) => {
            out.push('{');
            out.push_str(value);
            out.push('}');
        }
        Hast::Element {
            tag,
            props,
            children,
        } => {
            let name = if COMPONENT_TAGS.contains(&tag.as_str()) {
                format!("_components.{tag}")
            } else {
                tag.clone()
            };
            let attributes: Vec<String> = props
                .iter()
                .map(|(key, value)| match value {
                    Prop::Text(value) => format!("{key}={}", attribute_value(value)),
                    Prop::Style(style) => format!("{key}={}", style_object(style)),
                })
                .collect();
            print_tag(
                &name,
                &attributes,
                children,
                TABLE_TAGS.contains(&tag.as_str()),
                out,
            );
        }
        Hast::Jsx {
            name,
            attributes,
            children,
        } => {
            let attributes: Vec<String> = attributes
                .iter()
                .map(|attribute| match attribute {
                    Attribute::Spread(value) => format!("{{{value}}}"),
                    Attribute::Bare(name) => name.clone(),
                    Attribute::Literal(name, value) => format!("{name}={}", attribute_value(value)),
                    Attribute::Expression(name, value) => format!("{name}={{{value}}}"),
                })
                .collect();
            print_tag(
                name.as_deref().unwrap_or_default(),
                &attributes,
                children,
                false,
                out,
            );
        }
    }
}

fn collect_components(nodes: &[Hast], components: &mut BTreeSet<String>) {
    for node in nodes {
        match node {
            Hast::Jsx { name, children, .. } => {
                if let Some(base) = name.as_deref().and_then(|name| name.split('.').next())
                    && base.starts_with(|character: char| character.is_ascii_uppercase())
                {
                    components.insert(base.to_owned());
                }
                collect_components(children, components);
            }
            Hast::Element { children, .. } => collect_components(children, components),
            Hast::Text(_) | Hast::Expression(_) => {}
        }
    }
}

fn module(content: &str, components: &BTreeSet<String>) -> String {
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let destructure = if names.is_empty() {
        String::new()
    } else {
        format!(", {{{}}} = _components", names.join(", "))
    };
    let checks: String = names
        .iter()
        .map(|name| format!("  if (!{name}) _missingMdxReference({});\n", quoted(name)))
        .collect();
    let missing = if names.is_empty() {
        ""
    } else {
        "function _missingMdxReference(id) {\n  throw new Error(\"Expected component `\" + id + \"` to be defined: you likely forgot to import, pass, or provide it.\");\n}\n"
    };

    format!(
        "function _createMdxContent(props) {{\n  const _components = {{a: \"a\", pre: \"pre\", ...props.components}}{destructure};\n{checks}  return <>{content}</>;\n}}\nexport default function MDXContent(props = {{}}) {{\n  const {{wrapper: MDXLayout}} = props.components || {{}};\n  return MDXLayout ? <MDXLayout {{...props}}><_createMdxContent {{...props}} /></MDXLayout> : _createMdxContent(props);\n}}\n{missing}"
    )
}

pub fn compile(source: &str) -> Result<String, String> {
    let hast = to_hast(source)?;
    let mut components = BTreeSet::new();
    collect_components(&hast, &mut components);
    let mut content = String::new();
    print_children(&hast, false, &mut content);

    Ok(module(&content, &components))
}

pub fn compile_json(source: &str) -> String {
    match compile(source) {
        Ok(code) => serde_json::json!({ "code": code }).to_string(),
        Err(error) => serde_json::json!({ "error": error }).to_string(),
    }
}
