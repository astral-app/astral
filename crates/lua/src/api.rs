use core::ffi::c_int;

pub use astral_pluto_vm::{FrameInfo, HookEvent, HookMask};

use crate::handle::Lua;
pub use crate::state::State;

pub type Integer = i64;
pub type Number = f64;

pub type Outcome = Result<c_int, String>;
pub type HostFunction = fn(&mut Lua) -> Outcome;

pub const NOREF: c_int = -2;
pub const REFNIL: c_int = -1;
pub const ALL_RESULTS: c_int = -1;
pub const GLOBALS: Integer = 2;
pub const REGISTRYINDEX: c_int = -(c_int::MAX / 2 + 1000);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Type {
    None,
    Nil,
    Boolean,
    LightUserdata,
    Number,
    String,
    Table,
    Function,
    Userdata,
    Thread,
}

impl Type {
    pub fn name(self) -> &'static str {
        match self {
            Type::None => "no value",
            Type::Nil => "nil",
            Type::Boolean => "boolean",
            Type::Number => "number",
            Type::String => "string",
            Type::Table => "table",
            Type::Function => "function",
            Type::LightUserdata | Type::Userdata => "userdata",
            Type::Thread => "thread",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Text,
    Bytecode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Continue,
    Preempt,
}

pub fn upvalue_index(index: c_int) -> c_int {
    REGISTRYINDEX - index
}
