use core::ffi::c_int;

use super::resource::{argument_bytes, host_functions, push_bytes};
use crate::api::{self as lua, LuaState};
use crate::handle::Lua;
use crate::host::api::{Outcome, type_name};

const PARSE_DEPTH: usize = 200;
const ENCODE_DEPTH: usize = 200;
const INDENT: usize = 4;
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

fn replace(text: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;

    while at < text.len() {
        if text[at..].starts_with(from) {
            out.extend_from_slice(to);
            at += from.len();
        } else {
            out.push(text[at]);
            at += 1;
        }
    }

    out
}

fn unescape(text: &[u8]) -> Vec<u8> {
    if !text.contains(&b'&') {
        return text.to_vec();
    }

    [
        (&b"&amp;"[..], &b"&"[..]),
        (b"&lt;", b"<"),
        (b"&gt;", b">"),
        (b"&#34;", b"\""),
    ]
    .iter()
    .fold(text.to_vec(), |text, (from, to)| replace(&text, from, to))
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
                Some(Some(value))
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
                let value = self.attribute_value()?;
                let name = core::mem::take(&mut name);
                match value {
                    Some(value) => tag.attributes.push((name, value)),
                    None => self.bare_attribute(tag, name),
                }
                continue;
            }

            if !matches!(byte, b' ' | b'/' | b'>') {
                name.push(byte);
                self.at += 1;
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

        match self.peek() {
            None => return Ok(None),
            Some(b'<') => self.at += 1,
            Some(_) => return Ok(Some(self.text_node())),
        }

        let Some(name) = self.take_until(|byte| matches!(byte, b' ' | b'/' | b'>')) else {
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
                text.push(byte);
                self.at += 1;
                continue;
            }

            if let Some(data) = rest.strip_prefix(b"<![CDATA[") {
                let end = data.windows(3).position(|three| three == b"]]>");
                text.extend_from_slice(&data[..end.unwrap_or(0)]);
                self.at = end.map_or(self.text.len(), |end| self.at + 9 + end + 3);
                continue;
            }

            push_text(tag, &mut text);

            if rest.starts_with(b"</") {
                let name = &rest[2..];
                let length = name
                    .iter()
                    .position(|byte| *byte == b'>')
                    .unwrap_or(name.len());

                if name[..length] == tag.name[..] {
                    self.at = (self.at + 2 + length + 1).min(self.text.len());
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
        tag.children.push(Node::Text(unescape(text)));
        text.clear();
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
        let quote = if value.contains(&b'"') { b'\'' } else { b'"' };
        out.push(b' ');
        out.extend_from_slice(name);
        out.extend([b'=', quote]);
        out.extend_from_slice(value);
        out.push(quote);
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

fn read_node(lua: &mut Lua, depth: usize) -> Result<Node, String> {
    if depth == 0 {
        return Err(TOO_DEEP.to_owned());
    }

    let state = lua.as_ptr();

    if lua.kind(-1) == lua::TSTRING {
        return Ok(Node::Text(unescape(argument_bytes(lua, -1)?)));
    }

    if lua.kind(-1) == lua::TTABLE {
        unsafe {
            lua::lua_checkstack(state, 8);
            lua::push_str(state, "tag");
            lua::lua_rawget(state, -2);
        }

        if lua.kind(-1) == lua::TSTRING {
            let mut tag = Tag {
                name: argument_bytes(lua, -1)?.to_vec(),
                ..Tag::default()
            };
            lua.pop(1);

            each_entry(lua, "attributes", |lua| {
                unsafe { lua::lua_pushvalue(state, -2) };
                let name = argument_bytes(lua, -1)?.to_vec();
                let value = argument_bytes(lua, -2)?.to_vec();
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
        type_name(lua.kind(-1))
    ))
}

fn each_entry(
    lua: &mut Lua,
    field: &str,
    mut visit: impl FnMut(&mut Lua) -> Result<(), String>,
) -> Result<(), String> {
    let state = lua.as_ptr();

    unsafe {
        lua::push_str(state, field);
        lua::lua_rawget(state, -2);
    }

    if lua.kind(-1) == lua::TTABLE {
        lua.push_nil();

        while unsafe { lua::lua_next(state, -2) } != 0 {
            visit(lua)?;
            lua.pop(1);
        }
    }

    lua.pop(1);
    Ok(())
}

fn push_tag(state: *mut LuaState, tag: &Tag) {
    unsafe {
        lua::lua_checkstack(state, 6);
        lua::lua_createtable(state, 0, 3);
        lua::push_bytes(state, &tag.name);
        lua::lua_setfield(state, -2, c"tag".as_ptr());

        if !tag.attributes.is_empty() {
            lua::new_table(state);
            for (name, value) in &tag.attributes {
                lua::push_bytes(state, name);
                lua::push_bytes(state, value);
                lua::lua_rawset(state, -3);
            }
            lua::lua_setfield(state, -2, c"attributes".as_ptr());
        }

        if !tag.children.is_empty() {
            lua::new_table(state);
            for (position, child) in (1..).zip(&tag.children) {
                match child {
                    Node::Tag(tag) => push_tag(state, tag),
                    Node::Text(text) => lua::push_bytes(state, text),
                }
                lua::lua_rawseti(state, -2, position);
            }
            lua::lua_setfield(state, -2, c"children".as_ptr());
        }

        if lua::luaL_newmetatable(state, c"astral:xml_node".as_ptr()) != 0 {
            lua::lua_pushcclosure(state, xml_child, 0);
            lua::lua_setfield(state, -2, c"__index".as_ptr());
        }
        lua::lua_setmetatable(state, -2);
    }
}

fn child_named(lua: &mut Lua) -> Outcome {
    let state = lua.as_ptr();

    unsafe {
        lua::push_str(state, "children");
        lua::lua_rawget(state, 1);
    }

    if lua.kind(-1) != lua::TTABLE {
        return Ok(0);
    }

    lua.push_nil();

    while unsafe { lua::lua_next(state, -2) } != 0 {
        if lua.kind(-1) == lua::TTABLE {
            let same = unsafe {
                lua::push_str(state, "tag");
                lua::lua_rawget(state, -2);
                lua::lua_rawequal(state, 2, -1) != 0
            };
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
    let state = lua.as_ptr();
    let pretty = lua.kind(2) == lua::TBOOLEAN && lua.to_bool(2);
    unsafe { lua::lua_pushvalue(state, 1) };
    let mut out = Vec::new();

    match read_node(lua, ENCODE_DEPTH)? {
        Node::Tag(tag) => encode_tag(&tag, pretty, 0, &mut out),
        Node::Text(text) => escape(&text, &mut out),
    }

    push_bytes(lua, &out)
}

fn decode(lua: &mut Lua) -> Outcome {
    let mode = if unsafe { lua::lua_gettop(lua.as_ptr()) } >= 2 {
        Mode::named(argument_bytes(lua, 2)?)?
    } else {
        Mode::Xml
    };
    let root = parse(argument_bytes(lua, 1)?, mode)?;
    push_tag(lua.as_ptr(), &root);
    Ok(1)
}

host_functions! {
    xml_child => child_named;
    xml_encode => encode;
    xml_decode => decode;
}

/// Opens Pluto's `xml` library: `encode` and `decode`.
pub unsafe extern "C" fn open_xml(state: *mut LuaState) -> c_int {
    unsafe { super::library(state, &[(c"encode", xml_encode), (c"decode", xml_decode)]) }
}
