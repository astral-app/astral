use std::collections::HashMap;

use crate::load::{
    FALSE, FLOAT, HEADER, INTEGER, INTERNED_LENGTH, LONG_STRING, LUAC_DATA, NIL, NUMBER_CHECKS,
    Proto, SHORT_STRING, TRUE,
};
use crate::text::Str;
use crate::value::{Kind, Value};

const VARINT_BITS: u32 = 7;
const VARINT_MORE: u8 = 0x80;

struct Writer {
    out: Vec<u8>,
    seen: HashMap<Str, u64>,
    strip: bool,
}

impl Writer {
    fn varint(&mut self, value: u64) {
        let groups = (u64::BITS - value.leading_zeros())
            .div_ceil(VARINT_BITS)
            .max(1);

        for group in (0..groups).rev() {
            let bits = (value >> (group * VARINT_BITS)) as u8 & !VARINT_MORE;
            self.out
                .push(if group == 0 { bits } else { bits | VARINT_MORE });
        }
    }

    fn size(&mut self, size: usize) {
        self.varint(size as u64);
    }

    fn line(&mut self, line: i32) {
        self.varint(u64::from(line as u32));
    }

    fn align(&mut self) {
        self.out.resize(self.out.len().next_multiple_of(4), 0);
    }

    fn string(&mut self, string: Option<&Str>) {
        let Some(string) = string else {
            self.varint(0);
            self.varint(0);
            return;
        };

        if let Some(index) = self.seen.get(string).copied() {
            self.varint(0);
            self.varint(index);
            return;
        }

        self.size(string.len() + 1);
        self.out.extend_from_slice(string);
        self.out.push(0);
        let index = self.seen.len() as u64 + 1;
        self.seen.insert(string.clone(), index);
    }

    fn constant(&mut self, constant: &Value) {
        match constant.kind() {
            Kind::Bool(false) => self.out.push(FALSE),
            Kind::Bool(true) => self.out.push(TRUE),
            Kind::Int(value) => {
                self.out.push(INTEGER);
                self.varint(((value << 1) ^ (value >> (i64::BITS - 1))) as u64);
            }
            Kind::Float(value) => {
                self.out.push(FLOAT);
                self.out.extend_from_slice(&value.to_le_bytes());
            }
            Kind::Str(string) => {
                let is_short = string.len() <= INTERNED_LENGTH;
                self.out
                    .push(if is_short { SHORT_STRING } else { LONG_STRING });
                self.string(Some(&string));
            }
            _ => self.out.push(NIL),
        }
    }

    fn function(&mut self, proto: &Proto) {
        self.line(proto.line_defined);
        self.line(proto.last_line_defined);
        self.out
            .extend([proto.params as u8, proto.flag, proto.max_stack as u8]);
        self.size(proto.code.len());
        self.align();

        for instruction in &proto.code {
            self.out.extend_from_slice(&instruction.to_le_bytes());
        }

        self.size(proto.constants.len());

        for constant in &proto.constants {
            self.constant(constant);
        }

        self.size(proto.upvalues.len());

        for upvalue in &proto.upvalues {
            self.out
                .extend([u8::from(upvalue.instack), upvalue.index as u8, upvalue.kind]);
        }

        self.size(proto.protos.len());

        for child in &proto.protos {
            self.function(child);
        }

        if self.strip {
            self.string(None);
            self.out.extend([0; 4]);
        } else {
            self.debug_information(proto);
        }
    }

    fn debug_information(&mut self, proto: &Proto) {
        self.string(Some(&proto.source).filter(|source| !source.is_empty()));
        self.size(proto.line_info.len());
        self.out
            .extend(proto.line_info.iter().map(|line| *line as u8));
        self.size(proto.absolute_lines.len());

        if !proto.absolute_lines.is_empty() {
            self.align();
        }

        for (pc, line) in &proto.absolute_lines {
            self.out.extend_from_slice(&(*pc as u32).to_le_bytes());
            self.out.extend_from_slice(&line.to_le_bytes());
        }

        self.size(proto.locals.len());

        for local in &proto.locals {
            self.string(Some(&local.name));
            self.size(local.start);
            self.size(local.end);
        }

        self.size(proto.upvalues.len());

        for upvalue in &proto.upvalues {
            self.string(upvalue.name.as_ref());
        }
    }
}

/// Writes a function as bytecode that `load` reads back. `strip` leaves out names and lines.
pub fn dump(proto: &Proto, strip: bool) -> Vec<u8> {
    let mut writer = Writer {
        out: Vec::new(),
        seen: HashMap::new(),
        strip,
    };
    writer.out.extend_from_slice(HEADER);
    writer.out.push(proto.format);
    writer.out.extend_from_slice(LUAC_DATA);
    writer.out.extend_from_slice(NUMBER_CHECKS);
    writer.out.push(proto.upvalues.len() as u8);
    writer.function(proto);
    writer.out
}
