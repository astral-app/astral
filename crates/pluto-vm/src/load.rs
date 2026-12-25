use crate::shared::{Hint, ProtoRef, SharedCode};
use crate::text::Str;

use crate::value::Value;

pub const PF_VAHID: u8 = 1;
pub const PF_VATAB: u8 = 2;

pub(crate) const HEADER: &[u8] = b"\x1bLua\x55";
pub(crate) const LUAC_DATA: &[u8] = b"\x19\x93\r\n\x1a\n";
pub(crate) const NUMBER_CHECKS: &[u8] = b"\x04\x88\xa9\xff\xff\x04\x78\x56\x34\x12\x08\x88\xa9\xff\xff\xff\xff\xff\xff\x08\0\0\0\0\0\x28\x77\xc0";
pub(crate) const NIL: u8 = 0;
pub(crate) const FALSE: u8 = 1;
pub(crate) const TRUE: u8 = 17;
pub(crate) const INTEGER: u8 = 3;
pub(crate) const FLOAT: u8 = 19;
pub(crate) const SHORT_STRING: u8 = 4;
pub(crate) const LONG_STRING: u8 = 20;
const ABSOLUTE_LINE: i8 = -0x80;

pub struct UpvalueInfo {
    pub instack: bool,
    pub index: usize,
    pub kind: u8,
    pub name: Option<Str>,
}

pub struct LocalInfo {
    pub name: Str,
    pub start: usize,
    pub end: usize,
}

pub struct Proto {
    pub source: Str,
    pub line_defined: i32,
    pub last_line_defined: i32,
    pub params: usize,
    pub flag: u8,
    pub max_stack: usize,
    pub quick_size: usize,
    pub code: Vec<u32>,
    pub fast_code: Box<[std::cell::Cell<u32>]>,
    pub slot_hints: Box<[Hint]>,
    pub constants: Vec<Value>,
    pub constant_hashes: Vec<u64>,
    pub upvalues: Vec<UpvalueInfo>,
    pub protos: Vec<ProtoRef>,
    pub line_info: Vec<i8>,
    pub absolute_lines: Vec<(usize, i32)>,
    pub locals: Vec<LocalInfo>,
    pub format: u8,
    pub(crate) is_shared: bool,
    #[cfg_attr(
        not(all(
            target_arch = "aarch64",
            any(target_os = "macos", target_os = "linux", target_os = "android")
        )),
        allow(dead_code)
    )]
    pub(crate) jit: crate::jit::Loops,
}

impl Proto {
    pub fn nth_active_local(&self, pc: usize, number: usize) -> Option<Str> {
        self.active_locals(pc).nth(number.checked_sub(1)?).cloned()
    }

    pub(crate) fn active_locals(&self, pc: usize) -> impl Iterator<Item = &Str> {
        self.locals
            .iter()
            .filter(move |local| local.start <= pc && pc < local.end)
            .map(|local| &local.name)
    }

    /// The line of the instruction before `next`; a vararg function's own first one has no line.
    pub fn running_line(&self, next: usize) -> Option<i32> {
        self.line(next.saturating_sub(1))
            .filter(|line| *line > 0)
            .or_else(|| self.line(next))
    }

    /// The lines that have code, here and in the functions inside.
    pub fn lines_with_code(&self) -> std::collections::BTreeSet<i32> {
        let own_first = usize::from(self.flag & (PF_VAHID | PF_VATAB) != 0);
        let own = (own_first..self.code.len()).filter_map(|pc| self.line(pc));
        let inner = self.protos.iter().flat_map(|proto| proto.lines_with_code());

        own.chain(inner).collect()
    }

    pub fn line(&self, pc: usize) -> Option<i32> {
        if self.line_info.is_empty() {
            return None;
        }

        let (mut at, mut line) = match self
            .absolute_lines
            .iter()
            .rev()
            .find(|(start, _)| *start <= pc)
        {
            Some(&(start, line)) => (start, line),
            None => (usize::MAX, self.line_defined),
        };

        while at != pc {
            at = at.wrapping_add(1);
            let delta = *self.line_info.get(at)?;

            if delta != ABSOLUTE_LINE {
                line += i32::from(delta);
            }
        }

        Some(line)
    }

    pub fn local_name(&self, register: usize, pc: usize) -> Option<&[u8]> {
        let mut remaining = register;

        for local in self.locals.iter().take_while(|local| local.start <= pc) {
            if pc < local.end {
                if remaining == 0 {
                    return Some(&local.name);
                }

                remaining -= 1;
            }
        }

        None
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    strings: Vec<Str>,
    format: u8,
    interner: &'a mut Interner,
}

pub(crate) const INTERNED_LENGTH: usize = 40;

#[derive(Default)]
pub struct Interner {
    strings: hashbrown::HashSet<Str>,
    prune_at: usize,
    shared: Option<&'static SharedCode>,
}

impl Interner {
    pub(crate) fn sharing(code: &'static SharedCode) -> Interner {
        Interner {
            shared: Some(code),
            ..Interner::default()
        }
    }

    pub(crate) fn into_strings(self) -> hashbrown::HashSet<Str> {
        self.strings
    }

    /// Swaps a name for the copy known here, or makes this one the known copy.
    pub(crate) fn adopt(&mut self, name: &mut Value) {
        let Some(text) = name.str_ref() else {
            return;
        };

        match self.known(&text).cloned() {
            Some(known) => *name = Value::Str(known),
            None => {
                self.strings.insert(Str::clone(&text));
            }
        }
    }

    /// The string plugin code already uses for these bytes.
    pub(crate) fn known(&self, bytes: &[u8]) -> Option<&Str> {
        self.shared
            .and_then(|code| code.string(bytes))
            .or_else(|| self.strings.get(bytes))
    }

    pub(crate) fn intern(&mut self, bytes: &[u8]) -> Str {
        if bytes.len() > INTERNED_LENGTH {
            return Str::from(bytes);
        }

        if let Some(existing) = self.known(bytes) {
            return existing.clone();
        }

        if self.strings.len() >= self.prune_at {
            self.strings.retain(|string| Str::strong_count(string) > 1);
            self.prune_at = (self.strings.len() * 2).max(1024);
        }

        let string: Str = Str::from(bytes);
        self.strings.insert(string.clone());
        string
    }
}

fn fail<T>(message: &str) -> Result<T, String> {
    Err(format!("bad bytecode: {message}"))
}

impl Reader<'_> {
    fn take(&mut self, count: usize) -> Result<&[u8], String> {
        let end = self
            .at
            .checked_add(count)
            .filter(|end| *end <= self.bytes.len());

        let Some(end) = end else {
            return fail("truncated");
        };

        let slice = &self.bytes[self.at..end];
        self.at = end;

        Ok(slice)
    }

    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn varint(&mut self) -> Result<u64, String> {
        let mut value: u64 = 0;

        loop {
            let byte = self.byte()?;

            if value > u64::MAX >> 7 {
                return fail("integer overflow");
            }

            value = (value << 7) | u64::from(byte & 0x7f);

            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
    }

    fn size(&mut self) -> Result<usize, String> {
        let size = usize::try_from(self.varint()?).or_else(|_| fail("size overflow"))?;

        if size > self.bytes.len() {
            return fail("size past the chunk");
        }

        Ok(size)
    }

    fn integer(&mut self) -> Result<i64, String> {
        let encoded = self.varint()?;

        Ok(if encoded & 1 == 0 {
            (encoded >> 1) as i64
        } else {
            !((encoded >> 1) as i64)
        })
    }

    fn align(&mut self) -> Result<(), String> {
        let padding = (4 - self.at % 4) % 4;
        self.take(padding).map(|_| ())
    }

    fn u32_le(&mut self) -> Result<u32, String> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn string(&mut self) -> Result<Option<Str>, String> {
        let size = self.size()?;

        if size == 0 {
            let index = self.size()?;

            return match index {
                0 => Ok(None),
                _ => match self.strings.get(index - 1) {
                    Some(string) => Ok(Some(string.clone())),
                    None => fail("bad string reference"),
                },
            };
        }

        let start = self.at;
        self.take(size)?;
        let string = self.interner.intern(&self.bytes[start..start + size - 1]);
        self.strings.push(string.clone());

        Ok(Some(string))
    }

    fn constant(&mut self) -> Result<Value, String> {
        Ok(match self.byte()? {
            NIL => Value::Nil,
            FALSE => Value::Bool(false),
            TRUE => Value::Bool(true),
            INTEGER => Value::Int(self.integer()?),
            FLOAT => {
                let bytes = self.take(8)?;
                Value::Float(f64::from_le_bytes(bytes.try_into().unwrap_or([0; 8])))
            }
            SHORT_STRING | LONG_STRING => match self.string()? {
                Some(string) => Value::Str(string),
                None => return fail("null string constant"),
            },
            _ => return fail("bad constant tag"),
        })
    }

    fn function(&mut self, parent_source: &Str, depth: usize) -> Result<Proto, String> {
        if depth > 200 {
            return fail("functions nested too deeply");
        }

        let line_defined = self.varint()? as i32;
        let last_line_defined = self.varint()? as i32;
        let params = usize::from(self.byte()?);
        let flag = self.byte()?;
        let max_stack = usize::from(self.byte()?);
        let code_length = self.size()?;
        self.align()?;
        let code = (0..code_length)
            .map(|_| self.u32_le())
            .collect::<Result<Vec<_>, _>>()?;
        let constant_count = self.size()?;
        let constants = (0..constant_count)
            .map(|_| self.constant())
            .collect::<Result<Vec<_>, _>>()?;
        let upvalue_count = self.size()?;
        let mut upvalues = Vec::with_capacity(upvalue_count);

        for _ in 0..upvalue_count {
            let instack = self.byte()? != 0;
            let index = usize::from(self.byte()?);
            let kind = self.byte()?;
            upvalues.push(UpvalueInfo {
                instack,
                index,
                kind,
                name: None,
            });
        }

        let proto_count = self.size()?;
        let mut children = Vec::with_capacity(proto_count);
        let mut pending = Vec::with_capacity(proto_count);

        for _ in 0..proto_count {
            pending.push(self.function(parent_source, depth + 1)?);
        }

        let source = self.string()?.unwrap_or_else(|| parent_source.clone());

        for mut child in pending {
            if child.source.is_empty() {
                child.source = source.clone();
            }

            children.push(ProtoRef::new(child));
        }

        let line_count = self.size()?;
        let line_info = self
            .take(line_count)?
            .iter()
            .map(|byte| *byte as i8)
            .collect();
        let absolute_count = self.size()?;
        let mut absolute_lines = Vec::with_capacity(absolute_count);

        if absolute_count > 0 {
            self.align()?;

            for _ in 0..absolute_count {
                let pc = self.u32_le()? as usize;
                let line = self.u32_le()? as i32;
                absolute_lines.push((pc, line));
            }
        }

        let local_count = self.size()?;
        let mut locals = Vec::with_capacity(local_count);

        for _ in 0..local_count {
            let name = self.string()?.unwrap_or_else(|| Str::from(&b"?"[..]));
            let start = self.varint()? as usize;
            let end = self.varint()? as usize;
            locals.push(LocalInfo { name, start, end });
        }

        let name_count = self.size()?;

        for index in 0..name_count {
            let name = self.string()?;

            if let Some(upvalue) = upvalues.get_mut(index) {
                upvalue.name = name;
            }
        }

        Ok(Proto {
            source,
            line_defined,
            last_line_defined,
            params,
            flag,
            max_stack,
            quick_size: quick_frame_size(flag, max_stack),
            slot_hints: code.iter().map(|_| Hint::unknown()).collect(),
            fast_code: crate::fuse::fast_code(&code)
                .iter()
                .map(|word| std::cell::Cell::new(*word))
                .collect(),
            code,
            constant_hashes: constants
                .iter()
                .map(|constant| crate::table::hash_key(constant).unwrap_or_default())
                .collect(),
            constants,
            upvalues,
            protos: children,
            line_info,
            absolute_lines,
            locals,
            format: self.format,
            is_shared: false,
            jit: Default::default(),
        })
    }
}

fn quick_frame_size(flag: u8, max_stack: usize) -> usize {
    if flag & (PF_VAHID | PF_VATAB) != 0 {
        return usize::MAX / 2;
    }

    max_stack.max(crate::vm::REGISTER_REACH) + 1
}

pub fn load(bytes: &[u8], interner: &mut Interner) -> Result<ProtoRef, String> {
    read(bytes, interner).map(ProtoRef::new)
}

pub(crate) fn read(bytes: &[u8], interner: &mut Interner) -> Result<Proto, String> {
    astral_pluto::verify(bytes).map_err(|error| format!("bad bytecode: {error}"))?;

    let mut reader = Reader {
        bytes,
        at: 0,
        strings: Vec::new(),
        format: 0,
        interner,
    };

    if reader.take(HEADER.len())? != HEADER {
        return fail("not a Pluto 5.5 chunk");
    }

    reader.format = reader.byte()?;

    if reader.take(LUAC_DATA.len())? != LUAC_DATA {
        return fail("corrupted");
    }

    reader.take(NUMBER_CHECKS.len())?;
    reader.byte()?;
    let empty: Str = Str::from(&b""[..]);

    reader.function(&empty, 0)
}
