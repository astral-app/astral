use std::fmt::Write;

use crate::opcodes::{
    OFFSET_SBX, OFFSET_SJ, POS_A, POS_B, POS_BX, POS_C, POS_K, POS_VB, POS_VC, SIZE_OP,
};
use crate::proto::{Constant, Proto};
use crate::strings::Strings;

const NAMES: [&str; 90] = [
    "MOVE",
    "LOADI",
    "LOADF",
    "LOADK",
    "LOADKX",
    "LOADFALSE",
    "LFALSESKIP",
    "LOADTRUE",
    "LOADNIL",
    "GETUPVAL",
    "SETUPVAL",
    "GETTABUP",
    "GETTABLE",
    "GETI",
    "GETFIELD",
    "SETTABUP",
    "SETTABLE",
    "SETI",
    "SETFIELD",
    "NEWTABLE",
    "SELF",
    "ADDI",
    "ADDK",
    "SUBK",
    "MULK",
    "MODK",
    "POWK",
    "DIVK",
    "IDIVK",
    "BANDK",
    "BORK",
    "BXORK",
    "SHLI",
    "SHRI",
    "ADD",
    "SUB",
    "MUL",
    "MOD",
    "POW",
    "DIV",
    "IDIV",
    "BAND",
    "BOR",
    "BXOR",
    "SHL",
    "SHR",
    "MMBIN",
    "MMBINI",
    "MMBINK",
    "UNM",
    "BNOT",
    "NOT",
    "LEN",
    "CONCAT",
    "CLOSE",
    "TBC",
    "JMP",
    "EQ",
    "LT",
    "LE",
    "EQK",
    "EQI",
    "LTI",
    "LEI",
    "GTI",
    "GEI",
    "TEST",
    "TESTSET",
    "CALL",
    "TAILCALL",
    "RETURN",
    "RETURN0",
    "RETURN1",
    "FORLOOP",
    "FORPREP",
    "TFORPREP",
    "TFORCALL",
    "TFORLOOP",
    "SETLIST",
    "CLOSURE",
    "VARARG",
    "GETVARG",
    "ERRNNIL",
    "VARARGPREP",
    "EXTRAARG",
    "IN",
    "DEFER",
    "TRYCALL",
    "TRYTEST",
    "ISRECORD",
];

enum Mode {
    Abc,
    VAbc,
    ABx,
    AsBx,
    Ax,
    SJ,
}

fn mode(op: u32) -> Mode {
    match op {
        1 | 2 => Mode::AsBx,
        3 | 4 | 73..=75 | 77 | 79 | 82 | 89 => Mode::ABx,
        19 | 78 => Mode::VAbc,
        56 => Mode::SJ,
        84 => Mode::Ax,
        _ => Mode::Abc,
    }
}

fn field(instruction: u32, position: u32, size: u32) -> i64 {
    i64::from((instruction >> position) & ((1u32 << size) - 1))
}

fn operands(instruction: u32) -> String {
    let op = field(instruction, 0, SIZE_OP) as u32;
    let a = field(instruction, POS_A, 8);
    let k = field(instruction, POS_K, 1);
    match mode(op) {
        Mode::Abc => format!(
            "{a} {} {}{}",
            field(instruction, POS_B, 8),
            field(instruction, POS_C, 8),
            if k == 1 { "k" } else { "" }
        ),
        Mode::VAbc => format!(
            "{a} {} {}{}",
            field(instruction, POS_VB, 6),
            field(instruction, POS_VC, 10),
            if k == 1 { "k" } else { "" }
        ),
        Mode::ABx => format!("{a} {}", field(instruction, POS_BX, 17)),
        Mode::AsBx => format!(
            "{a} {}",
            field(instruction, POS_BX, 17) - i64::from(OFFSET_SBX)
        ),
        Mode::Ax => format!("{}", field(instruction, POS_A, 25)),
        Mode::SJ => format!("{}", field(instruction, POS_A, 25) - i64::from(OFFSET_SJ)),
    }
}

fn constant(strings: &Strings, value: Constant) -> String {
    match value {
        Constant::Nil => "nil".to_owned(),
        Constant::False => "false".to_owned(),
        Constant::True => "true".to_owned(),
        Constant::Int(number) => number.to_string(),
        Constant::Float(number) => format!("{number:?}"),
        Constant::Str(id) => format!("{:?}", String::from_utf8_lossy(strings.get(id))),
    }
}

fn function(out: &mut String, strings: &Strings, f: &Proto, path: &str) {
    let _ = writeln!(
        out,
        "function {path} (lines {}-{}, {} params, {} slots, {} upvalues{})",
        f.linedefined,
        f.lastlinedefined,
        f.numparams,
        f.maxstacksize,
        f.upvalues.len(),
        if f.is_vararg() { ", vararg" } else { "" }
    );
    for (pc, instruction) in f.code.iter().enumerate() {
        let op = (instruction & ((1 << SIZE_OP) - 1)) as usize;
        let name = NAMES.get(op).copied().unwrap_or("?");
        let _ = writeln!(out, "  {:>4} {name:<10} {}", pc + 1, operands(*instruction));
    }
    for (index, value) in f.k.iter().enumerate() {
        let _ = writeln!(out, "  k{index} = {}", constant(strings, *value));
    }
    for (index, upvalue) in f.upvalues.iter().enumerate() {
        let name = upvalue
            .name
            .map(|id| String::from_utf8_lossy(strings.get(id)).into_owned())
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "  u{index} = {name} ({} {} kind {})",
            if upvalue.instack { "stack" } else { "upvalue" },
            upvalue.idx,
            upvalue.kind
        );
    }
    for (index, child) in f.p.iter().enumerate() {
        function(out, strings, child, &format!("{path}.{index}"));
    }
}

pub fn listing(strings: &Strings, main: &Proto) -> String {
    let mut out = String::new();
    function(&mut out, strings, main, "main");
    out
}
