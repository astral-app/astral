use astral_pluto_vm::marks::{self, Marks};

use crate::wire::tag::Tag;
use core::ffi::{c_char, c_int};
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use crate::api as lua;
use crate::handle::Lua;
use crate::host;
use crate::host::drawing::{self, Part};
use crate::host::hooks::{busy, running_plugins};
use crate::support::bridge::bytes;

struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
    failed: bool,
}

impl Reader<'_> {
    fn need(&mut self, count: usize) -> bool {
        if self.failed || self.bytes.len() - self.offset < count {
            self.failed = true;
        }

        !self.failed
    }

    fn u8(&mut self) -> u8 {
        if !self.need(1) {
            return 0;
        }

        self.offset += 1;

        self.bytes[self.offset - 1]
    }

    fn u16(&mut self) -> u16 {
        if !self.need(2) {
            return 0;
        }

        self.offset += 2;

        u16::from_ne_bytes([self.bytes[self.offset - 2], self.bytes[self.offset - 1]])
    }

    fn u32(&mut self) -> u32 {
        if !self.need(4) {
            return 0;
        }

        self.offset += 4;

        u32::from_ne_bytes(
            self.bytes[self.offset - 4..self.offset]
                .try_into()
                .unwrap_or_default(),
        )
    }

    fn advance(&mut self, count: usize) {
        if self.need(count) {
            self.offset += count;
        }
    }

    fn skip(&mut self, tag: u8, depth: u32) {
        if depth > 8 {
            self.failed = true;
            return;
        }

        match Tag::parse(tag) {
            Some(Tag::Null | Tag::False | Tag::True) => {}
            Some(Tag::Int) => self.advance(4),
            Some(Tag::Long | Tag::Double) => self.advance(8),
            Some(Tag::String) => {
                let size = self.u32() as usize;
                self.advance(size);
            }
            Some(Tag::Array) => {
                let count = self.u32();

                for _ in 0..count {
                    if self.failed {
                        break;
                    }

                    let tag = self.u8();
                    self.skip(tag, depth + 1);
                }
            }
            Some(Tag::Map) => {
                let count = self.u32();

                for _ in 0..count {
                    if self.failed {
                        break;
                    }

                    self.u16();
                    let tag = self.u8();
                    self.skip(tag, depth + 1);
                }
            }
            Some(Tag::Quad) => self.advance(16),
            Some(Tag::Object) => {
                let count = self.u32();

                for _ in 0..count {
                    if self.failed {
                        break;
                    }

                    let length = self.u32() as usize;
                    self.advance(length);
                    let tag = self.u8();
                    self.skip(tag, depth + 1);
                }
            }
            Some(Tag::Words) => {
                let count = self.u32() as usize;
                self.advance(count * 4);
            }
            _ => self.failed = true,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Text,
    Color,
    Integer,
    Number,
    Flag,
}

fn fields() -> [(&'static str, u16, Kind); 12] {
    let properties = crate::wire::properties::current();

    [
        ("text", properties.text, Kind::Text),
        ("link", properties.link, Kind::Text),
        ("font", properties.font, Kind::Text),
        ("color", properties.color, Kind::Color),
        ("weight", properties.weight, Kind::Integer),
        ("bg", properties.bg, Kind::Integer),
        ("bg_radius", properties.bg_radius, Kind::Number),
        ("scale", properties.scale, Kind::Number),
        ("advance", properties.advance, Kind::Number),
        ("bold", properties.bold, Kind::Flag),
        ("strike", properties.strike, Kind::Flag),
        ("underline", properties.underline, Kind::Flag),
    ]
}

static DETAILED_FLAGS: Mutex<BTreeMap<u16, Vec<u8>>> = Mutex::new(BTreeMap::new());

fn is_detailed(tag: u8) -> bool {
    tag == Tag::Map || tag == Tag::Object
}

fn learn_flag(key: u16, value: &[u8]) {
    let mut detailed = DETAILED_FLAGS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);

    if value.first().is_some_and(|tag| is_detailed(*tag)) {
        detailed.insert(key, value.to_vec());
    } else {
        detailed.remove(&key);
    }
}

fn learned_flag(key: u16) -> Option<Vec<u8>> {
    DETAILED_FLAGS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key)
        .cloned()
}

fn original_field(name: &str) -> String {
    format!("_{name}")
}

/// A flag in the form Discord uses: yes or no, or a detailed value that is left out when it is off.
fn flag_value(lua: &mut Lua, name: &str, key: u16) -> Option<Vec<u8>> {
    let on = lua.to_bool(-1);
    lua.get_field(-2, &original_field(name));
    let original = lua.bytes(-1).map(<[u8]>::to_vec);
    lua.pop(1);

    match (original.or_else(|| learned_flag(key)), on) {
        (Some(detailed), true) => Some(detailed),
        (Some(_), false) => None,
        (None, _) => Some(vec![Tag::flag(on) as u8]),
    }
}

fn push_spans(lua: &mut Lua, bytes: &[u8]) -> bool {
    let mut reader = Reader {
        bytes,
        offset: 0,
        failed: false,
    };

    if reader.u8() != Tag::Array {
        return false;
    }

    let count = reader.u32();

    if count > 512 {
        return false;
    }

    let fields = fields();
    let background = crate::wire::properties::current().bg;
    lua.create_table(count as c_int, 0);

    for index in 0..count {
        if reader.failed {
            break;
        }

        if reader.u8() != Tag::Map {
            return false;
        }

        let entries = reader.u32();
        lua.create_table(0, 4);
        let mut extra = Vec::new();
        let mut extra_count = 0i64;

        for _ in 0..entries {
            if reader.failed {
                break;
            }

            let start = reader.offset;
            let key = reader.u16();
            let tag = reader.u8();
            let field = fields.iter().find(|(_, candidate, _)| *candidate == key);
            let value = reader.offset;
            reader.skip(tag, 0);

            if reader.failed {
                return false;
            }

            let pushed = match field {
                Some((_, _, Kind::Text)) if tag == Tag::String => {
                    lua.push_bytes(&bytes[value + 4..reader.offset]);
                    true
                }
                Some((_, _, Kind::Color)) if tag == Tag::Long => {
                    let wide =
                        i64::from_ne_bytes(bytes[value..value + 8].try_into().unwrap_or_default());
                    lua.push_integer(i64::from(wide as u32));
                    true
                }
                Some((_, field_key, Kind::Integer)) if tag == Tag::Int => {
                    let integer =
                        i32::from_ne_bytes(bytes[value..value + 4].try_into().unwrap_or_default());

                    let pushed = if *field_key == background {
                        i64::from(integer as u32)
                    } else {
                        i64::from(integer)
                    };

                    lua.push_integer(pushed);
                    true
                }
                Some((_, _, Kind::Number)) if tag == Tag::Double => {
                    lua.push_number(f64::from_ne_bytes(
                        bytes[value..value + 8].try_into().unwrap_or_default(),
                    ));

                    true
                }
                Some((_, _, Kind::Flag)) if tag == Tag::False || tag == Tag::True => {
                    learn_flag(key, &bytes[value - 1..value]);
                    lua.push_bool(tag == Tag::True);
                    true
                }
                Some((name, _, Kind::Flag)) if is_detailed(tag) => {
                    let detailed = &bytes[value - 1..reader.offset];
                    learn_flag(key, detailed);
                    lua.push_bytes(detailed);
                    lua.set_field(-2, &original_field(name));
                    lua.push_bool(true);
                    true
                }
                _ => false,
            };

            if pushed {
                lua.set_field(-2, field.map_or("", |(name, _, _)| name));
            } else {
                extra.extend_from_slice(&bytes[start..reader.offset]);
                extra_count += 1;
            }
        }

        if extra_count > 0 {
            lua.push_bytes(&extra);
            lua.set_field(-2, "_raw");
            lua.push_integer(extra_count);
            lua.set_field(-2, "_raw_count");
        }

        lua.raw_set_index(-2, i64::from(index) + 1);
    }

    !reader.failed
}

fn encode_spans(lua: &mut Lua, index: c_int) -> Option<Vec<u8>> {
    let index = lua.absolute(index);

    if !lua.is_table(index) {
        return None;
    }

    let count = lua.len(index);

    if !(0..=512).contains(&count) {
        return None;
    }

    let fields = fields();
    let mut out = vec![Tag::Array as u8];
    out.extend_from_slice(&(count as u32).to_ne_bytes());

    for position in 1..=count {
        lua.raw_get_index(index, position);

        if !lua.is_table(-1) {
            lua.pop(1);
            return None;
        }

        let mut entries = Vec::new();
        let mut entry_count: u32 = 0;

        for (name, key, kind) in fields {
            lua.get_field(-1, name);

            if lua.kind(-1) != lua::Type::Nil {
                match kind {
                    Kind::Text => {
                        if lua.kind(-1) == lua::Type::String
                            && let Some(text) = lua.bytes(-1).filter(|text| text.len() <= 8192)
                        {
                            entries.extend_from_slice(&key.to_ne_bytes());
                            entries.push(Tag::String as u8);
                            entries.extend_from_slice(&(text.len() as u32).to_ne_bytes());
                            entries.extend_from_slice(text);
                            entry_count += 1;
                        }
                    }
                    Kind::Color => {
                        lua.pop(1);

                        if let Some(color) = patch_color(lua, name) {
                            entries.extend_from_slice(&key.to_ne_bytes());
                            entries.push(Tag::Long as u8);
                            entries.extend_from_slice(&i64::from(color).to_ne_bytes());
                            entry_count += 1;
                        }

                        lua.push_nil();
                    }
                    Kind::Integer => {
                        if lua.is_integer(-1) {
                            entries.extend_from_slice(&key.to_ne_bytes());
                            entries.push(Tag::Int as u8);
                            entries.extend_from_slice(&(lua.to_integer(-1) as i32).to_ne_bytes());
                            entry_count += 1;
                        }
                    }
                    Kind::Number => {
                        let value = lua.to_number(-1);

                        if lua.is_number(-1) && value.is_finite() {
                            entries.extend_from_slice(&key.to_ne_bytes());
                            entries.push(Tag::Double as u8);
                            entries.extend_from_slice(&value.to_ne_bytes());
                            entry_count += 1;
                        }
                    }
                    Kind::Flag => {
                        if let Some(value) = flag_value(lua, name, key) {
                            entries.extend_from_slice(&key.to_ne_bytes());
                            entries.extend_from_slice(&value);
                            entry_count += 1;
                        }
                    }
                }
            }

            lua.pop(1);
        }

        lua.get_field(-1, "_raw");
        lua.get_field(-2, "_raw_count");

        if lua.kind(-2) == lua::Type::String && lua.is_integer(-1) {
            entries.extend_from_slice(lua.bytes(-2).unwrap_or_default());
            entry_count += lua.to_integer(-1) as u32;
        }

        lua.pop(3);
        out.push(Tag::Map as u8);
        out.extend_from_slice(&entry_count.to_ne_bytes());
        out.extend_from_slice(&entries);
    }

    Some(out)
}

fn patch_color(lua: &mut Lua, field: &str) -> Option<u32> {
    lua.get_field(-1, field);
    let value = lua.to_integer(-1);
    let valid = lua.is_integer(-1) && (0..=i64::from(u32::MAX)).contains(&value);
    lua.pop(1);

    valid.then_some(value as u32)
}

unsafe extern "C" {
    fn malloc(size: usize) -> *mut core::ffi::c_void;
}

pub unsafe fn astral_lua_span_transform(
    message_id: u64,
    spans: *const u8,
    length: usize,
    transformed: *mut *mut u8,
    transformed_length: *mut usize,
) -> c_int {
    if spans.is_null() || transformed.is_null() || transformed_length.is_null() {
        return 0;
    }

    let Some(_held) = host::try_lock() else {
        return busy(-1);
    };

    let mut current = bytes(spans.cast(), length).to_vec();
    let mut changed = false;
    let message = message_id.to_string();
    let author = crate::wire::commands::astral_wire_message_author(message_id);

    let channel = crate::wire::ids::current_channel();

    for plugin in running_plugins() {
        if !host::scopes::allows_channel(unsafe { (*plugin).identifier() }, channel) {
            continue;
        }

        let mut index = 0;

        while index < unsafe { (*plugin).text_transforms.len() } {
            let reference = unsafe { (&(*plugin).text_transforms)[index] };
            index += 1;
            let mut lua = unsafe { Lua::from_raw((*plugin).state()) };
            let top = lua.top();
            let _marks = marks::Scope::with(Marks::MESSAGE);
            lua.push_reference(reference);

            if !push_spans(&mut lua, &current) {
                lua.set_top(top);
                return c_int::from(changed);
            }

            lua.create_table(0, 2);
            lua.push_str(&message);
            lua.set_field(-2, "message_id");

            if author != 0 {
                lua.push_str(&author.to_string());
                lua.set_field(-2, "author_id");
            }

            if drawing::call(plugin, reference, 2, Part::TextTransform) == host::Stage::Failed {
                lua.set_top(top);
                host::draw_failed(plugin);
                break;
            }

            if let Some(next) = encode_spans(&mut lua, -1).filter(|next| *next != current) {
                current = next;
                changed = true;
            }

            lua.set_top(top);
        }
    }

    if !changed {
        return 0;
    }

    let buffer = unsafe { malloc(current.len()) }.cast::<u8>();

    if buffer.is_null() {
        return 0;
    }

    unsafe {
        core::ptr::copy_nonoverlapping(current.as_ptr(), buffer, current.len());
        *transformed = buffer;
        *transformed_length = current.len();
    }

    1
}

pub fn unused(_: *const c_char) {}
