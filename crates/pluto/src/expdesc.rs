use crate::opcodes::NO_JUMP;
use crate::strings::StrId;
use crate::types::{HintId, ValType};

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum ExpKind {
    Void,
    Nil,
    True,
    False,
    K,
    KFlt,
    KInt,
    KStr,
    NonReloc,
    Local,
    VargVar,
    Global,
    Upval,
    Const,
    Indexed,
    VargInd,
    IndexUp,
    IndexI,
    IndexStr,
    Jmp,
    Reloc,
    Call,
    Vararg,
    SafeCall,
    /// A call at the end of a chain that a missing value may skip.
    ChainCall,
    Enum,
}

impl ExpKind {
    pub fn is_const(self) -> bool {
        matches!(
            self,
            ExpKind::Nil
                | ExpKind::True
                | ExpKind::False
                | ExpKind::KFlt
                | ExpKind::KInt
                | ExpKind::KStr
                | ExpKind::Const
        )
    }

    pub fn is_var(self) -> bool {
        (ExpKind::Local..=ExpKind::IndexStr).contains(&self)
    }

    pub fn is_indexed(self) -> bool {
        (ExpKind::Indexed..=ExpKind::IndexStr).contains(&self)
    }

    pub fn has_multret(self) -> bool {
        matches!(
            self,
            ExpKind::Call | ExpKind::Vararg | ExpKind::ChainCall
        )
    }

    /// Whether nil may take the place of the call.
    pub fn is_skippable_call(self) -> bool {
        matches!(self, ExpKind::SafeCall | ExpKind::ChainCall)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ExpDesc {
    pub k: ExpKind,
    pub bytes: [u8; 8],
    pub t: i32,
    pub f: i32,
    pub code_primitive: ValType,
    /// The declared type of the record or record field this names.
    pub hint: Option<HintId>,
    /// What this expression tells about local variables, as an index into the parser's list.
    pub findings: Option<usize>,
}

impl Default for ExpDesc {
    fn default() -> Self {
        ExpDesc {
            k: ExpKind::Void,
            bytes: [0; 8],
            t: NO_JUMP,
            f: NO_JUMP,
            code_primitive: ValType::None,
            hint: None,
            findings: None,
        }
    }
}

impl ExpDesc {
    pub fn new(k: ExpKind, info: i32) -> Self {
        let mut e = ExpDesc {
            k,
            ..ExpDesc::default()
        };

        e.set_info(info);
        e.set_pc(info);
        e
    }

    pub fn string(value: StrId) -> Self {
        let mut e = ExpDesc {
            k: ExpKind::KStr,
            code_primitive: ValType::Str,
            ..ExpDesc::default()
        };

        e.set_strval(value);
        e
    }

    fn read_i32(&self, at: usize) -> i32 {
        i32::from_le_bytes(self.bytes[at..at + 4].try_into().unwrap_or([0; 4]))
    }

    fn write_i32(&mut self, at: usize, value: i32) {
        self.bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn read_i16(&self, at: usize) -> i16 {
        i16::from_le_bytes([self.bytes[at], self.bytes[at + 1]])
    }

    fn write_i16(&mut self, at: usize, value: i16) {
        self.bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }

    pub fn has_jumps(&self) -> bool {
        self.t != self.f
    }

    pub fn ival(&self) -> i64 {
        i64::from_le_bytes(self.bytes)
    }

    pub fn set_ival(&mut self, value: i64) {
        self.bytes = value.to_le_bytes();
    }

    pub fn nval(&self) -> f64 {
        f64::from_le_bytes(self.bytes)
    }

    pub fn set_nval(&mut self, value: f64) {
        self.bytes = value.to_le_bytes();
    }

    pub fn strval(&self) -> StrId {
        StrId(self.read_i32(0) as u32)
    }

    pub fn set_strval(&mut self, value: StrId) {
        self.write_i32(0, value.0 as i32);
        self.write_i32(4, 0);
    }

    pub fn info(&self) -> i32 {
        self.read_i32(0)
    }

    pub fn set_info(&mut self, value: i32) {
        self.write_i32(0, value);
    }

    pub fn reg(&self) -> i32 {
        self.read_i32(0)
    }

    pub fn set_reg(&mut self, value: i32) {
        self.write_i32(0, value);
    }

    pub fn pc(&self) -> i32 {
        self.read_i32(4)
    }

    pub fn set_pc(&mut self, value: i32) {
        self.write_i32(4, value);
    }

    pub fn ind_idx(&self) -> i32 {
        i32::from(self.read_i16(0))
    }

    pub fn set_ind_idx(&mut self, value: i32) {
        self.write_i16(0, value as u8 as i16);
    }

    pub fn ind_t(&self) -> i32 {
        i32::from(self.bytes[2])
    }

    pub fn set_ind_t(&mut self, value: i32) {
        self.bytes[2] = value as u8;
    }

    pub fn ind_ro(&self) -> bool {
        self.bytes[3] != 0
    }

    pub fn set_ind_ro(&mut self, value: bool) {
        self.bytes[3] = u8::from(value);
    }

    pub fn ind_keystr(&self) -> i32 {
        self.read_i32(4)
    }

    pub fn set_ind_keystr(&mut self, value: i32) {
        self.write_i32(4, value);
    }

    pub fn var_ridx(&self) -> i32 {
        i32::from(self.bytes[0])
    }

    pub fn set_var_ridx(&mut self, value: i32) {
        self.bytes[0] = value as u8;
    }

    pub fn var_vidx(&self) -> i32 {
        i32::from(self.read_i16(2))
    }

    pub fn set_var_vidx(&mut self, value: i32) {
        self.write_i16(2, value as i16);
    }

    pub fn normalize_false(&mut self) {
        if self.k == ExpKind::Nil {
            self.k = ExpKind::False;
        }
    }
}
