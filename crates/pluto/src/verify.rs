use crate::opcodes::{
    OFFSET_SJ, OP_ADDI, OP_CALL, OP_CLOSURE, OP_DEFER, OP_EQ, OP_EQK, OP_EXTRAARG, OP_FORLOOP,
    OP_FORPREP, OP_GETTABUP, OP_GETUPVAL, OP_ISRECORD, OP_JMP, OP_LFALSESKIP, OP_LOADK, OP_LOADKX,
    OP_MMBIN, OP_MMBINK, OP_NEWTABLE, OP_RETURN, OP_RETURN0, OP_RETURN1, OP_SETLIST, OP_SETTABUP,
    OP_SETUPVAL, OP_TAILCALL, OP_TESTSET, OP_TFORCALL, OP_TFORLOOP, OP_TFORPREP, OP_TRYCALL,
    OP_TRYTEST, POS_A, POS_B, POS_BX, POS_C, POS_K, SIZE_OP,
};

const NUM_OPCODES: u32 = 90;
const MAX_DEPTH: usize = 200;
const LUA_VNIL: u8 = 0;
const LUA_VFALSE: u8 = 1;
const LUA_VTRUE: u8 = 17;
const LUA_VNUMINT: u8 = 3;
const LUA_VNUMFLT: u8 = 19;
const LUA_VSHRSTR: u8 = 4;
const LUA_VLNGSTR: u8 = 20;
const OP_GETFIELD: u32 = 14;
const OP_SETFIELD: u32 = 18;
const OP_SELF: u32 = 20;
const OP_ADDK: u32 = 22;
const OP_BXORK: u32 = 31;
const OP_SETTABLE: u32 = 16;
const OP_SETI: u32 = 17;
const OP_ERRNNIL: u32 = 82;
const TRIED_RESULTS: u32 = 2;
const HEADER: &[u8] = b"\x1bLua\x55";
const LUAC_DATA: &[u8] = b"\x19\x93\r\n\x1a\n";

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Other,
    Str,
    Number,
}

struct Function {
    maxstack: u32,
    upvalues: Vec<(bool, u32)>,
    constants: Vec<Kind>,
    children: usize,
    code: Vec<u32>,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    strings: usize,
}

fn fail<T>(message: impl Into<String>) -> Result<T, String> {
    Err(message.into())
}

impl Reader<'_> {
    fn remaining(&self) -> usize {
        self.bytes.len() - self.at
    }

    fn take(&mut self, count: usize) -> Result<&[u8], String> {
        if count > self.remaining() {
            return fail("truncated chunk");
        }
        let slice = &self.bytes[self.at..self.at + count];
        self.at += count;
        Ok(slice)
    }

    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn varint(&mut self) -> Result<u64, String> {
        let mut value: u64 = 0;
        loop {
            let byte = self.byte()?;
            if value > (u64::MAX >> 7) {
                return fail("integer overflow");
            }
            value = (value << 7) | u64::from(byte & 0x7f);
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
    }

    fn int(&mut self) -> Result<u32, String> {
        u32::try_from(self.varint()?).map_err(|_| "integer overflow".to_string())
    }

    fn count(&mut self, item_bytes: usize) -> Result<usize, String> {
        let count = self.int()? as usize;
        if count.saturating_mul(item_bytes) > self.remaining() {
            return fail("truncated chunk");
        }
        Ok(count)
    }

    fn align(&mut self, align: usize) -> Result<(), String> {
        let padding = (align - self.at % align) % align;
        self.take(padding).map(|_| ())
    }

    fn u32_le(&mut self) -> Result<u32, String> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn string(&mut self) -> Result<(), String> {
        let size = self.varint()?;
        if size == 0 {
            let index = self.varint()?;
            if index as usize > self.strings {
                return fail("invalid string reference");
            }
            return Ok(());
        }
        let length = usize::try_from(size).map_err(|_| "string too long".to_string())?;
        let bytes = self.take(length)?;
        if bytes[length - 1] != 0 {
            return fail("unterminated string");
        }
        self.strings += 1;
        Ok(())
    }

    fn header(&mut self) -> Result<u8, String> {
        if self.take(HEADER.len())? != HEADER {
            return fail("not a Pluto 5.5 chunk");
        }
        let format = self.byte()?;
        if format != 0 && format & 0xf0 != b'P' & 0xf0 {
            return fail("format mismatch");
        }
        if self.take(LUAC_DATA.len())? != LUAC_DATA {
            return fail("corrupted chunk");
        }
        let expected: [(u8, &[u8]); 4] = [
            (4, &(-0x5678i32).to_le_bytes()),
            (4, &0x1234_5678u32.to_le_bytes()),
            (8, &(-0x5678i64).to_le_bytes()),
            (8, &(-370.5f64).to_le_bytes()),
        ];
        for (size, value) in expected {
            if self.byte()? != size || self.take(size as usize)? != value {
                return fail("incompatible number format");
            }
        }
        self.byte()
    }

    fn constants(&mut self) -> Result<Vec<Kind>, String> {
        let count = self.count(1)?;
        let mut kinds = Vec::with_capacity(count);
        for _ in 0..count {
            let kind = match self.byte()? {
                LUA_VNIL | LUA_VFALSE | LUA_VTRUE => Kind::Other,
                LUA_VNUMINT => {
                    self.varint()?;
                    Kind::Number
                }
                LUA_VNUMFLT => {
                    self.take(8)?;
                    Kind::Number
                }
                LUA_VSHRSTR | LUA_VLNGSTR => {
                    if self.varint_peek_zero_null()? {
                        return fail("null string constant");
                    }
                    self.string()?;
                    Kind::Str
                }
                tag => return fail(format!("invalid constant tag {tag}")),
            };
            kinds.push(kind);
        }
        Ok(kinds)
    }

    fn varint_peek_zero_null(&mut self) -> Result<bool, String> {
        let at = self.at;
        let null = self.varint()? == 0 && self.varint()? == 0;
        self.at = at;
        Ok(null)
    }

    fn function(&mut self, parent: Option<&Function>, depth: usize) -> Result<Function, String> {
        if depth > MAX_DEPTH {
            return fail("functions nested too deeply");
        }
        self.int()?;
        self.int()?;
        let numparams = self.byte()?;
        self.byte()?;
        let maxstack = u32::from(self.byte()?);
        if u32::from(numparams) > maxstack {
            return fail("more parameters than stack slots");
        }
        let code_length = self.count(4)?;
        self.align(4)?;
        let code = (0..code_length)
            .map(|_| self.u32_le())
            .collect::<Result<Vec<_>, _>>()?;
        let constants = self.constants()?;
        let upvalue_count = self.count(3)?;
        let mut upvalues = Vec::with_capacity(upvalue_count);
        for _ in 0..upvalue_count {
            let instack = self.byte()? != 0;
            let index = u32::from(self.byte()?);
            self.byte()?;
            check_upvalue(parent, instack, index)?;
            upvalues.push((instack, index));
        }
        let mut function = Function {
            maxstack,
            upvalues,
            constants,
            children: 0,
            code,
        };
        let children = self.count(1)?;
        for _ in 0..children {
            self.function(Some(&function), depth + 1)?;
        }
        function.children = children;
        self.string()?;
        self.debug(&function)?;
        check_code(&function)?;
        Ok(function)
    }

    fn debug(&mut self, function: &Function) -> Result<(), String> {
        let lines = self.count(1)?;
        if lines != 0 && lines != function.code.len() {
            return fail("line info does not match the code");
        }
        self.take(lines)?;
        let absolute = self.count(8)?;
        if absolute > 0 {
            self.align(4)?;
            for _ in 0..absolute {
                let pc = self.u32_le()?;
                self.u32_le()?;
                if pc as usize >= function.code.len() {
                    return fail("absolute line info past the code");
                }
            }
        }
        let locals = self.count(3)?;
        for _ in 0..locals {
            self.string()?;
            let start = self.int()?;
            let end = self.int()?;
            if start > end || end as usize > function.code.len() {
                return fail("local variable range past the code");
            }
        }
        let names = self.count(1)?;
        if names != 0 && names != function.upvalues.len() {
            return fail("upvalue names do not match the upvalues");
        }
        for _ in 0..names {
            self.string()?;
        }
        Ok(())
    }
}

fn check_upvalue(parent: Option<&Function>, instack: bool, index: u32) -> Result<(), String> {
    let Some(parent) = parent else {
        return Ok(());
    };
    let valid = if instack {
        index < parent.maxstack
    } else {
        (index as usize) < parent.upvalues.len()
    };
    if valid {
        Ok(())
    } else {
        fail("upvalue refers outside its enclosing function")
    }
}

fn field(instruction: u32, position: u32, size: u32) -> u32 {
    (instruction >> position) & ((1 << size) - 1)
}

fn opcode(instruction: u32) -> u32 {
    field(instruction, 0, SIZE_OP)
}

fn is_test(op: u32) -> bool {
    (OP_EQ..=OP_TESTSET).contains(&op)
}

fn skips_next(op: u32, k: bool) -> bool {
    is_test(op)
        || (OP_ADDI..OP_MMBIN).contains(&op)
        || matches!(op, OP_LFALSESKIP | OP_LOADKX | OP_NEWTABLE | OP_TRYTEST)
        || (op == OP_SETLIST && k)
}

fn is_return(op: u32) -> bool {
    matches!(op, OP_RETURN | OP_RETURN0 | OP_RETURN1 | OP_TAILCALL)
}

fn check_code(function: &Function) -> Result<(), String> {
    let code = &function.code;
    let Some(&last) = code.last() else {
        return fail("function has no code");
    };
    if !is_return(opcode(last)) {
        return fail("function does not end in a return");
    }
    for (pc, &instruction) in code.iter().enumerate() {
        check_instruction(function, pc, instruction)
            .map_err(|message| format!("{message} at instruction {}", pc + 1))?;
    }
    Ok(())
}

fn jump_target(code: &[u32], from: usize, offset: i64) -> Result<usize, String> {
    let target = from as i64 + 1 + offset;
    if target < 0 || target as usize >= code.len() {
        return fail("jump out of bounds");
    }
    Ok(target as usize)
}

fn constant(function: &Function, index: u32, kind: Option<Kind>) -> Result<(), String> {
    match function.constants.get(index as usize) {
        None => fail("constant index out of bounds"),
        Some(found) if kind.is_some_and(|kind| kind != *found) => {
            fail("constant of the wrong type")
        }
        Some(_) => Ok(()),
    }
}

fn upvalue(function: &Function, index: u32) -> Result<(), String> {
    if (index as usize) < function.upvalues.len() {
        Ok(())
    } else {
        fail("upvalue index out of bounds")
    }
}

fn register(function: &Function, index: u32) -> Result<(), String> {
    if index < function.maxstack {
        Ok(())
    } else {
        fail("register out of bounds")
    }
}

fn check_instruction(function: &Function, pc: usize, instruction: u32) -> Result<(), String> {
    let code = &function.code;
    let op = opcode(instruction);
    let a = field(instruction, POS_A, 8);
    let b = field(instruction, POS_B, 8);
    let c = field(instruction, POS_C, 8);
    let k = field(instruction, POS_K, 1) != 0;
    let bx = field(instruction, POS_BX, 17);
    let next = code.get(pc + 1).copied().map(opcode);
    if op >= NUM_OPCODES {
        return fail(format!("invalid opcode {op}"));
    }
    if is_test(op) && next != Some(OP_JMP) {
        return fail("test is not followed by a jump");
    }
    if skips_next(op, k) && pc + 2 >= code.len() {
        return fail("instruction skips past the end of the code");
    }
    match op {
        OP_LOADK => constant(function, bx, None)?,
        OP_LOADKX => {
            let extra = code.get(pc + 1).copied().ok_or("missing extra argument")?;
            if opcode(extra) != OP_EXTRAARG {
                return fail("missing extra argument");
            }
            constant(function, extra >> POS_A, None)?;
        }
        OP_GETUPVAL | OP_SETUPVAL => upvalue(function, b)?,
        OP_GETTABUP => {
            upvalue(function, b)?;
            constant(function, c, Some(Kind::Str))?;
        }
        OP_GETFIELD | OP_SELF => constant(function, c, Some(Kind::Str))?,
        OP_SETTABUP => {
            upvalue(function, a)?;
            constant(function, b, Some(Kind::Str))?;
        }
        OP_SETFIELD => constant(function, b, Some(Kind::Str))?,
        OP_ADDK..=OP_BXORK => constant(function, c, Some(Kind::Number))?,
        OP_EQK | OP_MMBINK => constant(function, b, None)?,
        OP_ERRNNIL if bx > 0 => constant(function, bx - 1, None)?,
        OP_CLOSURE => {
            if bx as usize >= function.children {
                return fail("closure index out of bounds");
            }
        }
        OP_JMP => {
            jump_target(
                code,
                pc,
                i64::from(field(instruction, POS_A, 25)) - i64::from(OFFSET_SJ),
            )?;
        }
        OP_FORPREP => {
            jump_target(code, pc, i64::from(bx) + 1)?;
        }
        OP_FORLOOP | OP_TFORLOOP => {
            jump_target(code, pc, -i64::from(bx))?;
        }
        OP_TFORPREP => {
            let target = jump_target(code, pc, i64::from(bx))?;
            if opcode(code[target]) != OP_TFORCALL {
                return fail("generic for does not reach its call");
            }
        }
        OP_TFORCALL => {
            if next != Some(OP_TFORLOOP) {
                return fail("generic for call is not followed by its loop");
            }
        }
        OP_CALL if b > 0 => register(function, a + b - 1)?,
        OP_DEFER => register(function, a)?,
        OP_ISRECORD => {
            register(function, a)?;
            constant(function, bx, Some(Kind::Str))?;
        }
        OP_TRYCALL => {
            if c != TRIED_RESULTS + 1 {
                return fail("tried call keeps the wrong number of results");
            }
            register(function, a + b.max(TRIED_RESULTS) - 1)?;
        }
        OP_TRYTEST => {
            if next != Some(OP_RETURN) {
                return fail("tried call is not followed by its return");
            }
            register(function, a + 1)?;
        }
        _ => {}
    }
    if matches!(op, OP_SETTABUP | OP_SETTABLE | OP_SETI | OP_SETFIELD) && k {
        constant(function, c, None)?;
    }
    if (OP_LOADK..=OP_LOADKX).contains(&op) || op == OP_GETTABUP {
        register(function, a)?;
    }
    Ok(())
}

pub fn verify(bytecode: &[u8]) -> Result<(), String> {
    let mut reader = Reader {
        bytes: bytecode,
        at: 0,
        strings: 0,
    };
    let upvalues = reader.header()?;
    let main = reader.function(None, 0)?;
    if main.upvalues.len() != usize::from(upvalues) {
        return fail("main function upvalue count mismatch");
    }
    if reader.remaining() != 0 {
        return fail("trailing bytes after the chunk");
    }
    Ok(())
}
