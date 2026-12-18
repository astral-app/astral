use std::collections::HashMap;

use crate::proto::{Constant, Proto};
use crate::strings::{StrId, Strings};

const LUA_VNIL: u8 = 0;
const LUA_VFALSE: u8 = 1;
const LUA_VTRUE: u8 = 17;
const LUA_VNUMINT: u8 = 3;
const LUA_VNUMFLT: u8 = 19;
const LUA_VSHRSTR: u8 = 4;
const LUA_VLNGSTR: u8 = 20;

struct Dumper<'a> {
    strings: &'a Strings,
    out: Vec<u8>,
    seen: HashMap<StrId, u64>,
}

impl Dumper<'_> {
    fn byte(&mut self, value: u8) {
        self.out.push(value);
    }

    fn align(&mut self, align: usize) {
        let padding = align - self.out.len() % align;
        if padding < align {
            self.out.extend(std::iter::repeat_n(0, padding));
        }
    }

    fn varint(&mut self, mut value: u64) {
        let mut buffer = [0u8; 10];
        let mut n = 1;
        let last = buffer.len() - 1;
        buffer[last] = (value & 0x7f) as u8;
        value >>= 7;
        while value != 0 {
            n += 1;
            buffer[buffer.len() - n] = ((value & 0x7f) as u8) | 0x80;
            value >>= 7;
        }
        let start = buffer.len() - n;
        self.out.extend_from_slice(&buffer[start..]);
    }

    fn int(&mut self, value: i32) {
        self.varint(value as u32 as u64);
    }

    fn integer(&mut self, value: i64) {
        let encoded = if value >= 0 {
            2u64.wrapping_mul(value as u64)
        } else {
            2u64.wrapping_mul(!(value as u64)).wrapping_add(1)
        };
        self.varint(encoded);
    }

    fn string(&mut self, id: Option<StrId>) {
        let Some(id) = id else {
            self.varint(0);
            self.varint(0);
            return;
        };
        if let Some(index) = self.seen.get(&id).copied() {
            self.varint(0);
            self.varint(index);
            return;
        }
        let bytes = self.strings.get(id);
        self.varint(bytes.len() as u64 + 1);
        self.out.extend_from_slice(bytes);
        self.out.push(0);
        let index = self.seen.len() as u64 + 1;
        self.seen.insert(id, index);
    }

    fn function(&mut self, f: &Proto) {
        self.int(f.linedefined);
        self.int(f.lastlinedefined);
        self.byte(f.numparams);
        self.byte(f.flag);
        self.byte(f.maxstacksize);
        self.int(f.code.len() as i32);
        self.align(4);
        for instruction in &f.code {
            self.out.extend_from_slice(&instruction.to_le_bytes());
        }
        self.int(f.k.len() as i32);
        for constant in &f.k {
            match *constant {
                Constant::Nil => self.byte(LUA_VNIL),
                Constant::False => self.byte(LUA_VFALSE),
                Constant::True => self.byte(LUA_VTRUE),
                Constant::Int(value) => {
                    self.byte(LUA_VNUMINT);
                    self.integer(value);
                }
                Constant::Float(value) => {
                    self.byte(LUA_VNUMFLT);
                    self.out.extend_from_slice(&value.to_le_bytes());
                }
                Constant::Str(id) => {
                    self.byte(if self.strings.is_short(id) {
                        LUA_VSHRSTR
                    } else {
                        LUA_VLNGSTR
                    });
                    self.string(Some(id));
                }
            }
        }
        self.int(f.upvalues.len() as i32);
        for upvalue in &f.upvalues {
            self.byte(u8::from(upvalue.instack));
            self.byte(upvalue.idx);
            self.byte(upvalue.kind);
        }
        self.int(f.p.len() as i32);
        for child in &f.p {
            self.function(child);
        }
        self.string(f.source);
        self.int(f.lineinfo.len() as i32);
        for line in &f.lineinfo {
            self.byte(*line as u8);
        }
        self.int(f.abslineinfo.len() as i32);
        if !f.abslineinfo.is_empty() {
            self.align(4);
            for (pc, line) in &f.abslineinfo {
                self.out.extend_from_slice(&pc.to_le_bytes());
                self.out.extend_from_slice(&line.to_le_bytes());
            }
        }
        self.int(f.locvars.len() as i32);
        for local in &f.locvars {
            self.string(local.varname);
            self.int(local.startpc);
            self.int(local.endpc);
        }
        self.int(f.upvalues.len() as i32);
        for upvalue in &f.upvalues {
            self.string(upvalue.name);
        }
    }
}

fn vm_compatibility(f: &Proto, compatible: &mut bool, min_version: &mut u8) {
    if !f.lua_vm_compatible {
        *compatible = false;
        *min_version = (*min_version).max(f.min_required_version);
    }
    for child in &f.p {
        vm_compatibility(child, compatible, min_version);
    }
}

pub fn dump(strings: &Strings, f: &Proto) -> Vec<u8> {
    let mut dumper = Dumper {
        strings,
        out: Vec::new(),
        seen: HashMap::new(),
    };
    let mut compatible = true;
    let mut min_version = 0;
    vm_compatibility(f, &mut compatible, &mut min_version);
    dumper.out.extend_from_slice(b"\x1bLua");
    dumper.byte(0x55);
    dumper.byte(if compatible { 0 } else { b'P' | min_version });
    dumper.out.extend_from_slice(b"\x19\x93\r\n\x1a\n");
    dumper.byte(4);
    dumper.out.extend_from_slice(&(-0x5678i32).to_le_bytes());
    dumper.byte(4);
    dumper.out.extend_from_slice(&0x1234_5678u32.to_le_bytes());
    dumper.byte(8);
    dumper.out.extend_from_slice(&(-0x5678i64).to_le_bytes());
    dumper.byte(8);
    dumper.out.extend_from_slice(&(-370.5f64).to_le_bytes());
    dumper.byte(f.upvalues.len() as u8);
    dumper.function(f);
    dumper.out
}
