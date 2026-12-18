use crate::strings::StrId;

pub const PF_VAHID: u8 = 1;
pub const PF_VATAB: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Constant {
    Nil,
    False,
    True,
    Int(i64),
    Float(f64),
    Str(StrId),
}

impl Constant {
    pub fn raw_equal(self, other: Constant) -> bool {
        match (self, other) {
            (Constant::Float(a), Constant::Float(b)) => a == b,
            (Constant::Int(a), Constant::Int(b)) => a == b,
            (Constant::Int(a), Constant::Float(b)) | (Constant::Float(b), Constant::Int(a)) => {
                a as f64 == b && crate::number::float_to_exact_int(b) == Some(a)
            }
            (a, b) => a == b,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Upvaldesc {
    pub name: Option<StrId>,
    pub instack: bool,
    pub idx: u8,
    pub kind: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct LocVar {
    pub varname: Option<StrId>,
    pub startpc: i32,
    pub endpc: i32,
}

#[derive(Clone, Debug)]
pub struct Proto {
    pub code: Vec<u32>,
    pub lineinfo: Vec<i8>,
    pub abslineinfo: Vec<(i32, i32)>,
    pub k: Vec<Constant>,
    pub p: Vec<Proto>,
    pub upvalues: Vec<Upvaldesc>,
    pub locvars: Vec<LocVar>,
    pub source: Option<StrId>,
    pub linedefined: i32,
    pub lastlinedefined: i32,
    pub numparams: u8,
    pub flag: u8,
    pub maxstacksize: u8,
    pub lua_vm_compatible: bool,
    pub min_required_version: u8,
}

impl Default for Proto {
    fn default() -> Self {
        Proto {
            code: Vec::new(),
            lineinfo: Vec::new(),
            abslineinfo: Vec::new(),
            k: Vec::new(),
            p: Vec::new(),
            upvalues: Vec::new(),
            locvars: Vec::new(),
            source: None,
            linedefined: 0,
            lastlinedefined: 0,
            numparams: 0,
            flag: 0,
            maxstacksize: 0,
            lua_vm_compatible: true,
            min_required_version: 0,
        }
    }
}

impl Proto {
    pub fn on_pluto_op_used(&mut self, min_required_version: u8) {
        if self.lua_vm_compatible || min_required_version > self.min_required_version {
            self.lua_vm_compatible = false;
            self.min_required_version = min_required_version;
        }
    }

    pub fn is_vararg(&self) -> bool {
        self.flag & (PF_VAHID | PF_VATAB) != 0
    }

    pub fn need_vatab(&mut self) {
        self.flag |= PF_VATAB;
    }
}

pub fn put<T: Clone>(list: &mut Vec<T>, index: usize, value: T) {
    if index < list.len() {
        list[index] = value;
    } else {
        list.push(value);
    }
}
