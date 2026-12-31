use std::ops::Range;

use crate::wire::cursor::Cursor;
use crate::wire::host_names;
use crate::wire::host_send::{HostValue, encode_value};
use crate::wire::tag::Tag;

pub const CALL: u8 = 1;
pub const EVENT: u8 = 3;
pub const BATCH: u8 = 4;
const HEADER: usize = 16;
const MAX_FIELDS: u32 = 64;
const MAX_HEADERS: u32 = 512;
const PAIR: u32 = 2;

struct Field {
    key: u16,
    value: Range<usize>,
}

/// A call or an event whose arguments are named fields.
pub struct Frame<'a> {
    pub module: u16,
    pub number: u16,
    bytes: &'a [u8],
    fields: Vec<Field>,
    end: usize,
}

struct Header {
    name: String,
    text: String,
    range: Range<usize>,
}

fn number_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

/// The number of the method or event a frame is about.
pub fn number_of(frame: &[u8]) -> Option<u16> {
    number_at(frame, 4)
}

fn text(cursor: &mut Cursor) -> Option<String> {
    let length = cursor.read32() as usize;

    Some(std::str::from_utf8(cursor.take(length)?).ok()?.to_owned())
}

fn headers_in(value: &[u8]) -> Option<Vec<Header>> {
    let mut cursor = Cursor::new(value, 0);
    let tag = cursor.read8();
    let count = cursor.read32();

    if count > MAX_HEADERS || !(tag == Tag::Object || tag == Tag::Array) {
        return None;
    }

    let mut headers = Vec::new();

    for _ in 0..count {
        let start = cursor.offset();

        if tag == Tag::Array
            && (cursor.read8() != Tag::Array
                || cursor.read32() != PAIR
                || cursor.read8() != Tag::String)
        {
            return None;
        }

        let name = text(&mut cursor)?;

        if cursor.read8() != Tag::String {
            return None;
        }

        headers.push(Header {
            name,
            text: text(&mut cursor)?,
            range: start..cursor.offset(),
        });
    }

    (!cursor.failed() && cursor.at_end()).then_some(headers)
}

fn encoded(value: &HostValue) -> Vec<u8> {
    let mut out = Vec::new();
    encode_value(&mut out, value);

    out
}

fn joined(head: &[u8], arguments: &[u8], body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER + arguments.len() + body.len());
    out.extend_from_slice(head);
    out.extend_from_slice(
        &u32::try_from(arguments.len())
            .unwrap_or(u32::MAX)
            .to_le_bytes(),
    );
    out.extend_from_slice(arguments);
    out.extend_from_slice(body);

    out
}

impl<'a> Frame<'a> {
    pub fn read(bytes: &'a [u8]) -> Option<Self> {
        let length = u32::from_le_bytes(bytes.get(12..HEADER)?.try_into().ok()?) as usize;
        let end = HEADER.checked_add(length)?;
        let mut cursor = Cursor::new(bytes.get(..end)?, HEADER);

        if cursor.read8() != Tag::Map {
            return None;
        }

        let count = cursor.read32();

        if count > MAX_FIELDS {
            return None;
        }

        let mut fields = Vec::new();

        for _ in 0..count {
            let key = cursor.read16();
            let start = cursor.offset();
            let tag = cursor.read8();
            cursor.skip_value(tag, 0);

            if cursor.failed() {
                return None;
            }

            fields.push(Field {
                key,
                value: start..cursor.offset(),
            });
        }

        (!cursor.failed() && cursor.offset() == end).then_some(Self {
            module: number_at(bytes, 2)?,
            number: number_at(bytes, 4)?,
            bytes,
            fields,
            end,
        })
    }

    pub fn body(&self) -> &'a [u8] {
        &self.bytes[self.end..]
    }

    fn value(&self, field: &Field) -> &'a [u8] {
        &self.bytes[field.value.clone()]
    }

    /// The field Phoenix calls `name`, or its `nth` one of this kind while the names are unknown.
    fn position(&self, name: &str, tag: Tag, nth: usize) -> Option<usize> {
        let is_kind = |field: &Field| self.value(field).first() == Some(&(tag as u8));

        match host_names::number(name) {
            Some(key) => self
                .fields
                .iter()
                .position(|field| field.key == key && is_kind(field)),
            None => self
                .fields
                .iter()
                .enumerate()
                .filter(|(_, field)| is_kind(field))
                .nth(nth)
                .map(|(index, _)| index),
        }
    }

    pub fn integer(&self, name: &str, nth: usize) -> Option<i32> {
        let field = &self.fields[self.position(name, Tag::Int, nth)?];

        Some(i32::from_le_bytes(
            self.value(field).get(1..)?.try_into().ok()?,
        ))
    }

    pub fn text(&self, name: &str, nth: usize) -> Option<&'a str> {
        let field = &self.fields[self.position(name, Tag::String, nth)?];

        std::str::from_utf8(self.value(field).get(5..)?).ok()
    }

    fn headers_field(&self) -> Option<usize> {
        match host_names::number("headers") {
            Some(key) => self.fields.iter().position(|field| field.key == key),
            None => self
                .fields
                .iter()
                .position(|field| headers_in(self.value(field)).is_some()),
        }
    }

    pub fn headers(&self) -> Vec<(String, String)> {
        self.headers_field()
            .and_then(|index| headers_in(self.value(&self.fields[index])))
            .unwrap_or_default()
            .into_iter()
            .map(|header| (header.name, header.text))
            .collect()
    }

    fn kept_headers(&self, dropped: &[&str]) -> Option<(usize, Vec<u8>)> {
        let index = self.headers_field()?;
        let value = self.value(&self.fields[index]);
        let headers = headers_in(value)?;
        let kept: Vec<&Header> = headers
            .iter()
            .filter(|header| {
                !dropped
                    .iter()
                    .any(|name| header.name.eq_ignore_ascii_case(name))
            })
            .collect();
        let mut out = vec![value[0]];
        out.extend_from_slice(&u32::try_from(kept.len()).ok()?.to_le_bytes());

        for header in kept {
            out.extend_from_slice(&value[header.range.clone()]);
        }

        Some((index, out))
    }

    fn rebuilt(&self, changes: &[(usize, Vec<u8>)], body: &[u8]) -> Vec<u8> {
        let mut arguments = self.bytes[HEADER..HEADER + 5].to_vec();

        for (index, field) in self.fields.iter().enumerate() {
            arguments.extend_from_slice(&field.key.to_le_bytes());
            let changed = changes.iter().find(|(changed, _)| *changed == index);
            arguments.extend_from_slice(
                changed.map_or_else(|| self.value(field), |(_, value)| value.as_slice()),
            );
        }

        joined(&self.bytes[..12], &arguments, body)
    }

    pub fn with_body(&self, body: &[u8]) -> Vec<u8> {
        self.rebuilt(&[], body)
    }

    pub fn with_identifier(&self, identifier: i32) -> Option<Vec<u8>> {
        let index = self.position("id", Tag::Int, 0)?;

        Some(self.rebuilt(
            &[(index, encoded(&HostValue::Int(identifier)))],
            self.body(),
        ))
    }

    /// The same reply with another status and body, without the headers that described the old one.
    pub fn with_reply(&self, status: i32, body: &[u8], dropped: &[&str]) -> Option<Vec<u8>> {
        let index = self.position("status", Tag::Int, 1)?;
        let mut changes = vec![(index, encoded(&HostValue::Int(status)))];
        changes.extend(self.kept_headers(dropped));

        Some(self.rebuilt(&changes, body))
    }
}

/// An event as the phone sends it, or `None` while Phoenix's names are unknown.
pub fn event(name: &str, fields: Vec<(u16, Vec<u8>)>, body: &[u8]) -> Option<Vec<u8>> {
    let mut head = vec![EVENT, 0, 0, 0];
    head.extend_from_slice(&host_names::number(name)?.to_le_bytes());
    head.extend_from_slice(&[0; 6]);
    let mut arguments = vec![Tag::Map as u8];
    arguments.extend_from_slice(&u32::try_from(fields.len()).ok()?.to_le_bytes());

    for (key, value) in fields {
        arguments.extend_from_slice(&key.to_le_bytes());
        arguments.extend_from_slice(&value);
    }

    Some(joined(&head, &arguments, body))
}

pub fn field(name: &str, value: &HostValue) -> Option<(u16, Vec<u8>)> {
    Some((host_names::number(name)?, encoded(value)))
}

pub fn headers_value(headers: &[(String, String)]) -> Vec<u8> {
    let mut named: Vec<(String, &str)> = Vec::new();

    for (name, value) in headers {
        let name = name.to_ascii_lowercase();
        named.retain(|(known, _)| *known != name);
        named.push((name, value));
    }

    let mut out = vec![Tag::Object as u8];
    out.extend_from_slice(&u32::try_from(named.len()).unwrap_or_default().to_le_bytes());

    for (name, value) in named {
        out.extend_from_slice(&u32::try_from(name.len()).unwrap_or_default().to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        encode_value(&mut out, &HostValue::Text(value.to_owned()));
    }

    out
}
