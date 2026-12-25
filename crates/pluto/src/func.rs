use std::collections::HashMap;

use crate::proto::{Constant, Proto};
use crate::strings::StrId;
use crate::types::HintId;

pub const VDKREG: u8 = 0;
pub const RDKCONST: u8 = 1;
pub const RDKVAVAR: u8 = 3;
pub const RDKTOCLOSE: u8 = 4;
pub const RDKCTC: u8 = 5;
pub const RDKENUM: u8 = 6;
pub const GDKREG: u8 = 7;
pub const GDKCONST: u8 = 8;
pub const COLLECTIVE: StrId = StrId(u32::MAX);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum KKey {
    Nil,
    False,
    True,
    Int(i64),
    Float(u64),
    Str(StrId),
    FloatZero,
}

#[derive(Clone, Debug)]
pub struct Vardesc {
    pub kind: u8,
    pub hint: HintId,
    pub prop: HintId,
    pub ridx: u8,
    pub pidx: i16,
    pub name: StrId,
    pub line: i32,
    pub used: bool,
    pub k: Constant,
}

impl Vardesc {
    pub fn in_reg(&self) -> bool {
        self.kind <= RDKTOCLOSE
    }

    pub fn is_global(&self) -> bool {
        self.kind >= GDKREG
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelName {
    Name(StrId),
    Block(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct Labeldesc {
    pub name: LabelName,
    pub pc: i32,
    pub line: i32,
    pub nactvar: i16,
    pub close: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlockType {
    Default,
    Break,
    Continue,
    Match,
    Arm,
}

/// A local variable known to be a record from here to the end of a block.
#[derive(Clone, Copy, Debug)]
pub struct Narrowed {
    pub variable: i32,
    pub record: StrId,
}

#[derive(Clone, Debug)]
pub struct BlockCnt {
    pub id: u32,
    pub firstlabel: i32,
    pub firstgoto: i32,
    pub nactvar: i16,
    pub upval: bool,
    pub ty: BlockType,
    pub insidetbc: bool,
    pub var_override_th: Option<HintId>,
    pub var_override_vidx: u16,
    pub narrowed: Vec<Narrowed>,
    /// The line of the `if` or `elseif` whose block this is.
    pub branch_line: Option<i32>,
    pub export_symbols: Vec<StrId>,
    /// The exported names that are types, which another file gets the readers of.
    pub export_types: Vec<StrId>,
}

#[derive(Clone, Copy, Debug)]
pub struct Checkpoint {
    pub pc: i32,
    pub lasttarget: i32,
    pub previousline: i32,
    pub nabslineinfo: i32,
    pub nk: i32,
    pub np: i32,
    pub iwthabs: u8,
    pub freereg: u8,
}

#[derive(Default)]
pub struct FuncState {
    pub f: Proto,
    pub bl: Vec<BlockCnt>,
    pub kcache: HashMap<KKey, i32>,
    pub pc: i32,
    pub lasttarget: i32,
    pub previousline: i32,
    pub nk: i32,
    pub np: i32,
    pub nabslineinfo: i32,
    pub firstlocal: i32,
    pub firstlabel: i32,
    pub ndebugvars: i16,
    pub nactvar: i16,
    pub nups: u8,
    pub freereg: u8,
    pub iwthabs: u8,
    pub needclose: bool,
    pub in_defer: bool,
    pub in_header: bool,
    pub pinnedreg: i16,
}

impl FuncState {
    pub fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            pc: self.pc,
            lasttarget: self.lasttarget,
            previousline: self.previousline,
            nabslineinfo: self.nabslineinfo,
            nk: self.nk,
            np: self.np,
            iwthabs: self.iwthabs,
            freereg: self.freereg,
        }
    }

    pub fn restore(&mut self, snap: Checkpoint) {
        self.pc = snap.pc;
        self.lasttarget = snap.lasttarget;
        self.previousline = snap.previousline;
        self.nabslineinfo = snap.nabslineinfo;
        self.nk = snap.nk;
        self.np = snap.np;
        self.iwthabs = snap.iwthabs;
        self.freereg = snap.freereg;
    }

    pub fn block(&self) -> &BlockCnt {
        self.bl.last().expect("function has an open block")
    }

    pub fn block_mut(&mut self) -> &mut BlockCnt {
        self.bl.last_mut().expect("function has an open block")
    }
}
