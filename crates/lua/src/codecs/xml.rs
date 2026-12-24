use core::ffi::c_int;

use crate::api::{self as lua, Outcome};
use crate::handle::Lua;

const PARSE_DEPTH: usize = 200;
const ENCODE_DEPTH: usize = 200;
const INDENT: usize = 4;
const NODE_STEPS: usize = 16;
const TEXT_STEPS: usize = 2;
const PARSE_STEPS: usize = 32;
const COMMENT_START: &[u8] = b"<!--";
const COMMENT_END: &[u8] = b"-->";
const LONGEST_ENTITY: usize = 10;
const TOO_DEEP: &str = "xml is nested too deeply";

const VOID_TAGS: [&[u8]; 15] = [
    b"area", b"base", b"br", b"col", b"embed", b"hr", b"img", b"input", b"keygen", b"link",
    b"meta", b"param", b"source", b"track", b"wbr",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Xml,
    Lax,
    Html,
}

impl Mode {
    fn named(name: &[u8]) -> Result<Mode, String> {
        match name {
            b"xml" => Ok(Mode::Xml),
            b"lax" => Ok(Mode::Lax),
            b"html" => Ok(Mode::Html),
            other => Err(format!(
                "unknown parser mode '{}'",
                String::from_utf8_lossy(other)
            )),
        }
    }

    fn is_void(self, name: &[u8]) -> bool {
        self == Mode::Html && VOID_TAGS.contains(&name)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Node {
    Tag(Tag),
    Text(Vec<u8>),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Tag {
    pub name: Vec<u8>,
    pub attributes: Vec<(Vec<u8>, Vec<u8>)>,
    pub children: Vec<Node>,
}

impl Tag {
    fn is_metadata(&self) -> bool {
        matches!(self.name.first(), Some(b'?' | b'!'))
    }
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}

fn ends_name(byte: u8) -> bool {
    is_space(byte) || matches!(byte, b'/' | b'>')
}

/// The character an entity such as `lt` or `#34` stands for.
fn entity(name: &[u8]) -> Option<char> {
    match name {
        b"amp" => return Some('&'),
        b"lt" => return Some('<'),
        b"gt" => return Some('>'),
        b"quot" => return Some('"'),
        b"apos" => return Some('\''),
        _ => {}
    }

    let digits = core::str::from_utf8(name.strip_prefix(b"#")?).ok()?;

    let code = match digits.strip_prefix(['x', 'X']) {
        Some(digits) => u32::from_str_radix(digits, 16),
        None => digits.parse(),
    };

    char::from_u32(code.ok()?)
}

/// Replaces every entity once, so an escaped `&` never starts another one.
fn unescape(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text;

    while let Some(at) = rest.iter().position(|byte| *byte == b'&') {
        out.extend_from_slice(&rest[..at]);
        rest = &rest[at + 1..];

        let end = rest
            .iter()
            .take(LONGEST_ENTITY + 1)
            .position(|byte| *byte == b';');

        match end.and_then(|end| Some((end, entity(&rest[..end])?))) {
            Some((end, character)) => {
                out.extend_from_slice(character.encode_utf8(&mut [0; 4]).as_bytes());
                rest = &rest[end + 1..];
            }
            None => out.push(b'&'),
        }
    }

    out.extend_from_slice(rest);
    out
}

fn escape(text: &[u8], out: &mut Vec<u8>) {
    for byte in text {
        match byte {
            b'&' => out.extend_from_slice(b"&amp;"),
            b'<' => out.extend_from_slice(b"&lt;"),
            b'>' => out.extend_from_slice(b"&gt;"),
            other => out.push(*other),
        }
    }
}

fn escape_attribute(value: &[u8], out: &mut Vec<u8>) {
    for part in value.split_inclusive(|byte| *byte == b'"') {
        match part.strip_suffix(b"\"") {
            Some(before) => {
                escape(before, out);
                out.extend_from_slice(b"&quot;");
            }
            None => escape(part, out),
        }
    }
}

struct Parser<'a> {
    text: &'a [u8],
    at: usize,
    mode: Mode,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn skip_spaces(&mut self) {
        while self.peek().is_some_and(is_space) {
            self.at += 1;
        }
    }

    /// Goes past a comment, or to the end of the text when it has none.
    fn skip_comment(&mut self) -> bool {
        let Some(comment) = self.text[self.at..].strip_prefix(COMMENT_START) else {
            return false;
        };

        let end = comment
            .windows(COMMENT_END.len())
            .position(|part| part == COMMENT_END);
        self.at = end.map_or(self.text.len(), |end| {
            self.at + COMMENT_START.len() + end + COMMENT_END.len()
        });

        true
    }

    fn take_until(&mut self, stop: impl Fn(u8) -> bool) -> Option<Vec<u8>> {
        let length = self.text[self.at..].iter().position(|byte| stop(*byte))?;
        let taken = self.text[self.at..self.at + length].to_vec();
        self.at += length;
        Some(taken)
    }

    fn attribute_value(&mut self) -> Option<Option<Vec<u8>>> {
        match self.peek() {
            Some(quote @ (b'"' | b'\'')) => {
                self.at += 1;
                let value = self.take_until(|byte| byte == quote)?;
                self.at += 1;
                Some(Some(unescape(&value)))
            }
            Some(first) if first.is_ascii_alphanumeric() && self.mode != Mode::Xml => {
                Some(Some(self.take_until(|byte| !byte.is_ascii_alphanumeric())?))
            }
            _ => Some(None),
        }
    }

    /// Reads up to the end of an opening tag. `None` means the text ended first.
    fn attributes(&mut self, tag: &mut Tag) -> Option<bool> {
        let mut name = Vec::new();

        loop {
            let byte = self.peek()?;

            if byte == b'=' {
                self.at += 1;
                self.skip_spaces();
                let value = self.attribute_value()?;
                let name = core::mem::take(&mut name);

                match value {
                    Some(value) => tag.attributes.push((name, value)),
                    None => self.bare_attribute(tag, name),
                }

                continue;
            }

            if !ends_name(byte) {
                name.push(byte);
                self.at += 1;
                continue;
            }

            if is_space(byte) {
                self.skip_spaces();

                if self.peek() != Some(b'=') {
                    self.bare_attribute(tag, core::mem::take(&mut name));
                }

                continue;
            }

            self.bare_attribute(tag, core::mem::take(&mut name));
            self.at += 1;

            match byte {
                b'>' => return Some(false),
                b'/' if self.mode != Mode::Html && self.peek() == Some(b'>') => {
                    self.at += 1;
                    return Some(true);
                }
                _ => {}
            }
        }
    }

    fn bare_attribute(&self, tag: &mut Tag, name: Vec<u8>) {
        if !name.is_empty() && self.mode != Mode::Xml {
            tag.attributes.push((name, Vec::new()));
        }
    }

    fn text_node(&mut self) -> Node {
        let rest = &self.text[self.at..];
        let length = rest
            .iter()
            .position(|byte| *byte == b'<')
            .unwrap_or(rest.len());
        self.at += length;
        Node::Text(unescape(&rest[..length]))
    }

    fn node(&mut self, depth: usize) -> Result<Option<Node>, String> {
        if depth == 0 {
            return Err(TOO_DEEP.to_owned());
        }

        self.skip_spaces();

        if self.skip_comment() {
            return Ok(None);
        }

        match self.peek() {
            None => return Ok(None),
            Some(b'<') => self.at += 1,
            Some(_) => return Ok(Some(self.text_node())),
        }

        let Some(name) = self.take_until(ends_name) else {
            self.at = self.text.len();
            return Ok(None);
        };

        let mut tag = Tag {
            name,
            ..Tag::default()
        };

        match self.attributes(&mut tag) {
            None => {
                self.at = self.text.len();
                return Ok(Some(Node::Tag(tag)));
            }
            Some(true) => return Ok(Some(Node::Tag(tag))),
            Some(false) => {}
        }

        if !tag.is_metadata() && !self.mode.is_void(&tag.name) {
            self.children(&mut tag, depth)?;
        }

        Ok(Some(Node::Tag(tag)))
    }

    fn children(&mut self, tag: &mut Tag, depth: usize) -> Result<(), String> {
        let mut text = Vec::new();
        self.skip_spaces();

        while let Some(byte) = self.peek() {
            let rest = &self.text[self.at..];

            if byte != b'<' {
                let length = rest.iter().position(|byte| *byte == b'<');
                let length = length.unwrap_or(rest.len());
                text.extend(unescape(&rest[..length]));
                self.at += length;
                continue;
            }

            if let Some(data) = rest.strip_prefix(b"<![CDATA[") {
                let end = data.windows(3).position(|three| three == b"]]>");
                text.extend_from_slice(&data[..end.unwrap_or(0)]);
                self.at = end.map_or(self.text.len(), |end| self.at + 9 + end + 3);
                continue;
            }

            if self.skip_comment() {
                if text.is_empty() {
                    self.skip_spaces();
                }

                continue;
            }

            push_text(tag, &mut text);

            if let Some(name) = rest.strip_prefix(b"</") {
                let after = name
                    .strip_prefix(&tag.name[..])
                    .map(<[u8]>::trim_ascii_start)
                    .filter(|after| after.first().is_none_or(|byte| *byte == b'>'));

                if let Some(after) = after {
                    self.at = (self.text.len() - after.len() + 1).min(self.text.len());
                }

                return Ok(());
            }

            if let Some(child) = self.node(depth - 1)? {
                tag.children.push(child);
            }

            self.skip_spaces();
        }

        push_text(tag, &mut text);
        Ok(())
    }
}

fn push_text(tag: &mut Tag, text: &mut Vec<u8>) {
    if !text.is_empty() {
        tag.children.push(Node::Text(core::mem::take(text)));
    }
}

/// Parses a document into its root tag, leaving out `<?xml?>` and `<!DOCTYPE>`. Several roots are wrapped in a `body`.
pub fn parse(text: &[u8], mode: Mode) -> Result<Tag, String> {
    let mut parser = Parser { text, at: 0, mode };
    let mut nodes = Vec::new();

    while parser.at < text.len() {
        let before = parser.at;

        if let Some(node) = parser.node(PARSE_DEPTH)?
            && !matches!(&node, Node::Tag(tag) if tag.is_metadata())
        {
            nodes.push(node);
        }

        if parser.at == before {
            parser.at += 1;
        }
    }

    if nodes.len() == 1
        && let Some(Node::Tag(_)) = nodes.first()
        && let Some(Node::Tag(tag)) = nodes.pop()
    {
        return Ok(tag);
    }

    Ok(Tag {
        name: b"body".to_vec(),
        attributes: Vec::new(),
        children: nodes,
    })
}

fn encode_tag(tag: &Tag, pretty: bool, depth: usize, out: &mut Vec<u8>) {
    out.push(b'<');
    out.extend_from_slice(&tag.name);

    for (name, value) in &tag.attributes {
        out.push(b' ');
        out.extend_from_slice(name);
        out.extend_from_slice(b"=\"");
        escape_attribute(value, out);
        out.push(b'"');
    }

    out.push(b'>');

    let new_line = |out: &mut Vec<u8>, depth: usize| {
        if pretty {
            out.push(b'\n');
            out.resize(out.len() + depth * INDENT, b' ');
        }
    };

    for child in &tag.children {
        new_line(out, depth + 1);

        match child {
            Node::Tag(tag) => encode_tag(tag, pretty, depth + 1, out),
            Node::Text(text) => escape(text, out),
        }
    }

    if !tag.children.is_empty() {
        new_line(out, depth);
    }

    out.extend_from_slice(b"</");
    out.extend_from_slice(&tag.name);
    out.push(b'>');
}

fn push_member(lua: &mut Lua, index: c_int, field: &str) {
    let index = lua.absolute(index);
    lua.push_str(field);
    lua.raw_get(index);
}

fn read_node(lua: &mut Lua, depth: usize) -> Result<Node, String> {
    if depth == 0 {
        return Err(TOO_DEEP.to_owned());
    }

    lua.charge(NODE_STEPS)?;

    if lua.kind(-1) == lua::Type::String {
        return Ok(Node::Text(super::paid_bytes(lua, -1, TEXT_STEPS)?.to_vec()));
    }

    if lua.kind(-1) == lua::Type::Table {
        push_member(lua, -1, "tag");

        if lua.kind(-1) == lua::Type::String {
            let mut tag = Tag {
                name: super::paid_bytes(lua, -1, TEXT_STEPS)?.to_vec(),
                ..Tag::default()
            };

            lua.pop(1);

            each_entry(lua, "attributes", |lua| {
                lua.push_value(-2);
                let name = super::paid_bytes(lua, -1, TEXT_STEPS)?.to_vec();
                let value = super::paid_bytes(lua, -2, TEXT_STEPS)?.to_vec();
                tag.attributes.push((name, value));
                lua.pop(1);
                Ok(())
            })?;
            each_entry(lua, "children", |lua| {
                tag.children.push(read_node(lua, depth - 1)?);
                Ok(())
            })?;

            return Ok(Node::Tag(tag));
        }

        lua.pop(1);
    }

    Err(format!(
        "bad argument #1 (XML-castable type expected, got {})",
        lua.kind(-1).name()
    ))
}

fn each_entry(
    lua: &mut Lua,
    field: &str,
    mut visit: impl FnMut(&mut Lua) -> Result<(), String>,
) -> Result<(), String> {
    push_member(lua, -1, field);

    if lua.kind(-1) == lua::Type::Table {
        lua.push_nil();

        while lua.next(-2) {
            visit(lua)?;
            lua.pop(1);
        }
    }

    lua.pop(1);
    Ok(())
}

fn push_tag(lua: &mut Lua, tag: &Tag) {
    lua.create_table(0, 3);
    lua.push_bytes(&tag.name);
    lua.set_field(-2, "tag");

    if !tag.attributes.is_empty() {
        lua.new_table();

        for (name, value) in &tag.attributes {
            lua.push_bytes(name);
            lua.push_bytes(value);
            lua.raw_set(-3);
        }

        lua.set_field(-2, "attributes");
    }

    if !tag.children.is_empty() {
        lua.new_table();

        for (position, child) in (1..).zip(&tag.children) {
            match child {
                Node::Tag(tag) => push_tag(lua, tag),
                Node::Text(text) => lua.push_bytes(text),
            }

            lua.raw_set_index(-2, position);
        }

        lua.set_field(-2, "children");
    }

    if lua.new_metatable("astral:xml_node") {
        lua.push_function(child_named);
        lua.set_field(-2, "__index");
    }

    lua.set_metatable(-2);
}

fn child_named(lua: &mut Lua) -> Outcome {
    push_member(lua, 1, "children");

    if lua.kind(-1) != lua::Type::Table {
        return Ok(0);
    }

    lua.push_nil();

    while lua.next(-2) {
        lua.charge(1)?;

        if lua.kind(-1) == lua::Type::Table {
            push_member(lua, -1, "tag");
            let same = lua.raw_equal(2, -1);
            lua.pop(1);

            if same {
                return Ok(1);
            }
        }

        lua.pop(1);
    }

    Ok(0)
}

fn encode(lua: &mut Lua) -> Outcome {
    let pretty = lua.kind(2) == lua::Type::Boolean && lua.to_bool(2);
    lua.push_value(1);
    let mut out = Vec::new();

    match read_node(lua, ENCODE_DEPTH)? {
        Node::Tag(tag) => encode_tag(&tag, pretty, 0, &mut out),
        Node::Text(text) => escape(&text, &mut out),
    }

    lua.reserve(out.len())?;
    super::give(lua, &out)
}

fn decode(lua: &mut Lua) -> Outcome {
    let mode = if lua.top() >= 2 {
        Mode::named(lua.check_bytes(2)?)?
    } else {
        Mode::Xml
    };

    let root = parse(super::paid_bytes(lua, 1, PARSE_STEPS)?, mode)?;
    push_tag(lua, &root);
    Ok(1)
}

/// Opens Pluto's `xml` library: `encode` and `decode`.
pub fn open_xml(lua: &mut Lua) -> Outcome {
    super::library(lua, &[("encode", encode), ("decode", decode)])
}
