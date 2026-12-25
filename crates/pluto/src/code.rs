use crate::Result;
use crate::expdesc::{ExpDesc, ExpKind};
use crate::func::{FuncState, KKey};
use crate::number::{ArithOp, Number, float_to_exact_int, raw_arith, valid_op};
use crate::opcodes::*;
use crate::parser::Parser;
use crate::proto::{Constant, PF_VAHID, PF_VATAB, put};
use crate::strings::StrId;
use crate::types::ValType;

const LIMLINEDIFF: i32 = 0x80;
const MAXIWTHABS: u8 = 128;
const ABSLINEINFO: i8 = -0x80;
const MANTISSA_DIGITS: i32 = 53;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum BinOpr {
    Add,
    Sub,
    Mul,
    Mod,
    Pow,
    Div,
    IDiv,
    BAnd,
    BOr,
    BXor,
    Shl,
    Shr,
    Concat,
    Eq,
    Lt,
    Le,
    Ne,
    Gt,
    Ge,
    Spaceship,
    InstanceOf,
    And,
    Or,
    Coal,
    IPow,
    None,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnOpr {
    Minus,
    BNot,
    Not,
    Len,
    None,
}

const BINOPR_ORDER: [BinOpr; 12] = [
    BinOpr::Add,
    BinOpr::Sub,
    BinOpr::Mul,
    BinOpr::Mod,
    BinOpr::Pow,
    BinOpr::Div,
    BinOpr::IDiv,
    BinOpr::BAnd,
    BinOpr::BOr,
    BinOpr::BXor,
    BinOpr::Shl,
    BinOpr::Shr,
];

fn arith_index(opr: BinOpr) -> u32 {
    BINOPR_ORDER
        .iter()
        .position(|candidate| *candidate == opr)
        .unwrap_or(0) as u32
}

fn arith_op(opr: BinOpr) -> ArithOp {
    match opr {
        BinOpr::Add => ArithOp::Add,
        BinOpr::Sub => ArithOp::Sub,
        BinOpr::Mul => ArithOp::Mul,
        BinOpr::Mod => ArithOp::Mod,
        BinOpr::Pow => ArithOp::Pow,
        BinOpr::Div => ArithOp::Div,
        BinOpr::IDiv => ArithOp::IntDiv,
        BinOpr::BAnd => ArithOp::BitAnd,
        BinOpr::BOr => ArithOp::BitOr,
        BinOpr::BXor => ArithOp::BitXor,
        BinOpr::Shl => ArithOp::ShiftLeft,
        _ => ArithOp::ShiftRight,
    }
}

fn tm_event(opr: BinOpr) -> i32 {
    TM_ADD + arith_index(opr) as i32
}

const TM_ADD: i32 = 8;
const TM_SUB: i32 = 9;
const TM_SHL: i32 = 18;
const TM_SHR: i32 = 19;

fn to_numeral(e: &ExpDesc) -> Option<Number> {
    if e.has_jumps() {
        return None;
    }

    match e.k {
        ExpKind::KInt => Some(Number::Int(e.ival())),
        ExpKind::KFlt => Some(Number::Float(e.nval())),
        _ => None,
    }
}

fn is_kint(e: &ExpDesc) -> bool {
    e.k == ExpKind::KInt && !e.has_jumps()
}

fn is_cint(e: &ExpDesc) -> bool {
    is_kint(e) && (e.ival() as u64) <= MAXARG_C as u64
}

fn is_scint(e: &ExpDesc) -> bool {
    is_kint(e) && fits_c(e.ival())
}

fn is_scnumber(e: &ExpDesc, isfloat: &mut bool) -> Option<i32> {
    let value = match e.k {
        ExpKind::KInt => e.ival(),
        ExpKind::KFlt => {
            let value = float_to_exact_int(e.nval())?;
            *isfloat = true;
            value
        }
        _ => return None,
    };

    if !e.has_jumps() && fits_c(value) {
        Some(int_to_sc(value as i32))
    } else {
        None
    }
}

fn ceil_log2(mut x: u32) -> i32 {
    let mut l = 0;
    x -= 1;

    while x >= 256 {
        l += 8;
        x >>= 8;
    }

    l + i32::from(LOG2_TABLE[x as usize])
}

const LOG2_TABLE: [u8; 256] = {
    let mut table = [0u8; 256];
    let mut i = 1;

    while i < 256 {
        let mut bits = 0;
        let mut value = i;

        while value > 0 {
            bits += 1;
            value >>= 1;
        }

        table[i] = bits;
        i += 1;
    }

    table
};

impl Parser<'_> {
    pub fn fs(&mut self) -> &mut FuncState {
        self.fs.last_mut().expect("an open function")
    }

    pub fn fs_ref(&self) -> &FuncState {
        self.fs.last().expect("an open function")
    }

    pub fn exp2const(&self, e: &ExpDesc) -> Option<Constant> {
        if e.has_jumps() {
            return None;
        }

        match e.k {
            ExpKind::False => Some(Constant::False),
            ExpKind::True => Some(Constant::True),
            ExpKind::Nil => Some(Constant::Nil),
            ExpKind::KStr => Some(Constant::Str(e.strval())),
            ExpKind::Const => Some(self.actvar[e.info() as usize].k),
            _ => to_numeral(e).map(|number| match number {
                Number::Int(value) => Constant::Int(value),
                Number::Float(value) => Constant::Float(value),
            }),
        }
    }

    fn previous_instruction(&self) -> Option<usize> {
        let fs = self.fs_ref();
        (fs.pc > fs.lasttarget).then_some((fs.pc - 1) as usize)
    }

    fn previous_opcode(&self) -> u32 {
        match self.previous_instruction() {
            Some(index) => opcode(self.fs_ref().f.code[index]),
            None => opcode(!0u32),
        }
    }

    pub fn k_nil(&mut self, mut from: i32, n: i32) -> Result<()> {
        let mut last = from + n - 1;

        if self.previous_opcode() == OP_LOADNIL
            && let Some(index) = self.previous_instruction()
        {
            let previous = self.fs_ref().f.code[index];
            let pfrom = arg_a(previous);
            let plast = pfrom + arg_b(previous);

            if (pfrom <= from && from <= plast + 1) || (from <= pfrom && pfrom <= last + 1) {
                if pfrom < from {
                    from = pfrom;
                }

                if plast > last {
                    last = plast;
                }

                let instruction = &mut self.fs().f.code[index];
                set_a(instruction, from);
                set_b(instruction, last - from);
                return Ok(());
            }
        }

        self.code_abc_k(OP_LOADNIL, from, n - 1, 0, 0)?;
        Ok(())
    }

    pub fn get_jump(&self, pc: i32) -> i32 {
        let offset = arg_sj(self.fs_ref().f.code[pc as usize]);

        if offset == NO_JUMP {
            NO_JUMP
        } else {
            pc + 1 + offset
        }
    }

    pub fn fix_jump(&mut self, pc: i32, dest: i32) -> Result<()> {
        let offset = dest - (pc + 1);

        if !(-OFFSET_SJ..=MAXARG_SJ - OFFSET_SJ).contains(&offset) {
            return Err(self.syntax_error("control structure too long"));
        }

        set_sj(&mut self.fs().f.code[pc as usize], offset);
        Ok(())
    }

    pub fn concat_jumps(&mut self, l1: &mut i32, l2: i32) -> Result<()> {
        if l2 == NO_JUMP {
            return Ok(());
        }

        if *l1 == NO_JUMP {
            *l1 = l2;
            return Ok(());
        }

        let mut list = *l1;

        loop {
            let next = self.get_jump(list);

            if next == NO_JUMP {
                break;
            }

            list = next;
        }

        self.fix_jump(list, l2)
    }

    pub fn jump(&mut self) -> Result<i32> {
        self.codesj(OP_JMP, NO_JUMP, 0)
    }

    pub fn ret(&mut self, first: i32, nret: i32) -> Result<()> {
        let op = match nret {
            0 => OP_RETURN0,
            1 => OP_RETURN1,
            _ => OP_RETURN,
        };

        self.check_limit(nret + 1, MAXARG_B, "returns")?;
        self.code_abc_k(op, first, nret + 1, 0, 0)?;
        Ok(())
    }

    fn condjump(&mut self, op: u32, a: i32, b: i32, c: i32, k: i32) -> Result<i32> {
        self.code_abc_k(op, a, b, c, k)?;
        self.jump()
    }

    pub fn get_label(&mut self) -> i32 {
        let fs = self.fs();
        fs.lasttarget = fs.pc;
        fs.pc
    }

    fn jump_control(&self, pc: i32) -> usize {
        let code = &self.fs_ref().f.code;

        if pc >= 1 && is_test_mode(opcode(code[(pc - 1) as usize])) {
            (pc - 1) as usize
        } else {
            pc as usize
        }
    }

    fn patch_test_reg(&mut self, node: i32, reg: i32) -> bool {
        let index = self.jump_control(node);
        let instruction = &mut self.fs().f.code[index];

        if opcode(*instruction) != OP_TESTSET {
            return false;
        }

        if reg != NO_REG && reg != arg_b(*instruction) {
            set_a(instruction, reg);
        } else {
            *instruction = create_abc_k(OP_TEST, arg_b(*instruction), 0, 0, arg_k(*instruction));
        }

        true
    }

    fn remove_values(&mut self, mut list: i32) {
        while list != NO_JUMP {
            self.patch_test_reg(list, NO_REG);
            list = self.get_jump(list);
        }
    }

    fn patch_list_aux(
        &mut self,
        mut list: i32,
        vtarget: i32,
        reg: i32,
        dtarget: i32,
    ) -> Result<()> {
        while list != NO_JUMP {
            let next = self.get_jump(list);

            if self.patch_test_reg(list, reg) {
                self.fix_jump(list, vtarget)?;
            } else {
                self.fix_jump(list, dtarget)?;
            }

            list = next;
        }

        Ok(())
    }

    pub fn patch_list(&mut self, list: i32, target: i32) -> Result<()> {
        self.patch_list_aux(list, target, NO_REG, target)
    }

    pub fn patch_to_here(&mut self, list: i32) -> Result<()> {
        let here = self.get_label();
        self.patch_list(list, here)
    }

    pub fn jump_to(&mut self, target: i32) -> Result<()> {
        let jump = self.jump()?;
        self.patch_list(jump, target)
    }

    fn save_line_info(&mut self, line: i32) {
        let fs = self.fs();
        let mut linedif = line - fs.previousline;
        let pc = (fs.pc - 1) as usize;
        let absolute = linedif.abs() >= LIMLINEDIFF || {
            let old = fs.iwthabs;
            fs.iwthabs = fs.iwthabs.wrapping_add(1);
            old >= MAXIWTHABS
        };

        if absolute {
            let index = fs.nabslineinfo as usize;
            put(&mut fs.f.abslineinfo, index, (pc as i32, line));
            fs.nabslineinfo += 1;
            linedif = i32::from(ABSLINEINFO);
            fs.iwthabs = 1;
        }

        put(&mut fs.f.lineinfo, pc, linedif as i8);
        fs.previousline = line;
    }

    fn remove_last_line_info(&mut self) {
        let fs = self.fs();
        let pc = (fs.pc - 1) as usize;
        let info = fs.f.lineinfo[pc];

        if info != ABSLINEINFO {
            fs.previousline -= i32::from(info);
            fs.iwthabs = fs.iwthabs.wrapping_sub(1);
        } else {
            fs.nabslineinfo -= 1;
            fs.iwthabs = MAXIWTHABS + 1;
        }
    }

    pub fn remove_last_instruction(&mut self) {
        self.remove_last_line_info();
        self.fs().pc -= 1;
    }

    pub fn code(&mut self, instruction: u32) -> Result<i32> {
        let line = self.lastline;
        let fs = self.fs();
        let pc = fs.pc as usize;
        put(&mut fs.f.code, pc, instruction);
        fs.pc += 1;
        self.save_line_info(line);
        Ok(self.fs_ref().pc - 1)
    }

    pub fn code_abc_k(&mut self, op: u32, a: i32, b: i32, c: i32, k: i32) -> Result<i32> {
        self.code(create_abc_k(op, a, b, c, k))
    }

    pub fn code_vabc_k(&mut self, op: u32, a: i32, b: i32, c: i32, k: i32) -> Result<i32> {
        self.code(create_vabc_k(op, a, b, c, k))
    }

    pub fn code_abx(&mut self, op: u32, a: i32, bx: i32) -> Result<i32> {
        self.code(create_abx(op, a, bx))
    }

    fn code_asbx(&mut self, op: u32, a: i32, sbx: i32) -> Result<i32> {
        self.code(create_abx(op, a, sbx + OFFSET_SBX))
    }

    fn codesj(&mut self, op: u32, sj: i32, k: i32) -> Result<i32> {
        self.code(create_sj(op, sj + OFFSET_SJ, k))
    }

    fn code_extra_arg(&mut self, a: i32) -> Result<i32> {
        self.code(create_ax(OP_EXTRAARG, a))
    }

    fn code_k(&mut self, reg: i32, k: i32) -> Result<i32> {
        if k <= MAXARG_BX {
            self.code_abx(OP_LOADK, reg, k)
        } else {
            let pc = self.code_abx(OP_LOADKX, reg, 0)?;
            self.code_extra_arg(k)?;
            Ok(pc)
        }
    }

    pub fn check_stack(&mut self, n: i32) -> Result<()> {
        let fs = self.fs();
        let newstack = i32::from(fs.freereg) + n;

        if newstack > i32::from(fs.f.maxstacksize) {
            self.check_limit(newstack, MAX_FSTACK, "registers")?;
            self.fs().f.maxstacksize = newstack as u8;
        }

        Ok(())
    }

    /// Calls that Pluto adds itself, as for exports and pipes, may hold arguments no one reserved.
    fn fit_call_arguments(&mut self, pc: usize) -> Result<()> {
        let instruction = self.fs().f.code[pc];

        if !matches!(opcode(instruction), OP_CALL | OP_TAILCALL | OP_TRYCALL) {
            return Ok(());
        }

        let used = arg_a(instruction) + arg_b(instruction);

        if used > i32::from(self.fs().f.maxstacksize) {
            self.check_limit(used, MAX_FSTACK, "registers")?;
            self.fs().f.maxstacksize = used as u8;
        }

        Ok(())
    }

    pub fn reserve_regs(&mut self, n: i32) -> Result<()> {
        self.check_stack(n)?;
        let fs = self.fs();
        fs.freereg = (i32::from(fs.freereg) + n) as u8;
        Ok(())
    }

    fn free_reg(&mut self, reg: i32) {
        let nvarstack = self.nvarstack();
        let fs = self.fs();

        if reg != i32::from(fs.pinnedreg) && reg >= nvarstack {
            fs.freereg = fs.freereg.wrapping_sub(1);
        }
    }

    fn free_regs(&mut self, r1: i32, r2: i32) {
        if r1 > r2 {
            self.free_reg(r1);
            self.free_reg(r2);
        } else {
            self.free_reg(r2);
            self.free_reg(r1);
        }
    }

    pub fn free_exp(&mut self, e: &ExpDesc) {
        if e.k == ExpKind::NonReloc || e.k.is_skippable_call() {
            self.free_reg(e.reg());
        }
    }

    fn free_exps(&mut self, e1: &ExpDesc, e2: &ExpDesc) {
        let register = |e: &ExpDesc| {
            if e.k == ExpKind::NonReloc || e.k.is_skippable_call() {
                e.reg()
            } else {
                -1
            }
        };

        self.free_regs(register(e1), register(e2));
    }

    fn add_k(&mut self, value: Constant) -> i32 {
        let fs = self.fs();
        let k = fs.nk;
        put(&mut fs.f.k, k as usize, value);
        fs.nk += 1;
        k
    }

    fn k2proto(&mut self, key: KKey, value: Constant) -> i32 {
        if let Some(k) = self.fs_ref().kcache.get(&key) {
            return *k;
        }

        let k = self.add_k(value);
        self.fs().kcache.insert(key, k);
        k
    }

    pub fn string_k(&mut self, s: StrId) -> i32 {
        self.k2proto(KKey::Str(s), Constant::Str(s))
    }

    pub fn int_k(&mut self, n: i64) -> i32 {
        self.k2proto(KKey::Int(n), Constant::Int(n))
    }

    fn number_k(&mut self, r: f64) -> i32 {
        if r == 0.0 {
            return self.k2proto(KKey::FloatZero, Constant::Float(r));
        }

        let q = (2.0f64).powi(-MANTISSA_DIGITS + 1);
        let k = r * (1.0 + q);

        if float_to_exact_int(k).is_none() {
            let n = self.k2proto(KKey::Float(k.to_bits()), Constant::Float(r));
            let stored = self
                .fs_ref()
                .f
                .k
                .get(n as usize)
                .copied()
                .unwrap_or(Constant::Nil);

            if stored.raw_equal(Constant::Float(r)) {
                return n;
            }
        }

        self.add_k(Constant::Float(r))
    }

    fn bool_f(&mut self) -> i32 {
        self.k2proto(KKey::False, Constant::False)
    }

    fn bool_t(&mut self) -> i32 {
        self.k2proto(KKey::True, Constant::True)
    }

    fn nil_k(&mut self) -> i32 {
        self.k2proto(KKey::Nil, Constant::Nil)
    }

    pub fn k_int(&mut self, reg: i32, value: i64) -> Result<()> {
        if fits_bx(value) {
            self.code_asbx(OP_LOADI, reg, value as i32)?;
        } else {
            let k = self.int_k(value);
            self.code_k(reg, k)?;
        }

        Ok(())
    }

    fn k_float(&mut self, reg: i32, value: f64) -> Result<()> {
        match float_to_exact_int(value) {
            Some(integer) if fits_bx(integer) => {
                self.code_asbx(OP_LOADF, reg, integer as i32)?;
            }
            _ => {
                let k = self.number_k(value);
                self.code_k(reg, k)?;
            }
        }

        Ok(())
    }

    pub fn const2exp(value: Constant, e: &mut ExpDesc) {
        match value {
            Constant::Int(i) => {
                e.k = ExpKind::KInt;
                e.set_ival(i);
            }
            Constant::Float(n) => {
                e.k = ExpKind::KFlt;
                e.set_nval(n);
            }
            Constant::False => e.k = ExpKind::False,
            Constant::True => e.k = ExpKind::True,
            Constant::Nil => e.k = ExpKind::Nil,
            Constant::Str(s) => {
                e.k = ExpKind::KStr;
                e.set_strval(s);
            }
        }
    }

    pub fn set_returns(&mut self, e: &mut ExpDesc, nresults: i32) -> Result<()> {
        self.check_limit(nresults + 1, MAXARG_C, "multiple results")?;
        let pc = e.pc() as usize;

        match e.k {
            ExpKind::Call => set_c(&mut self.fs().f.code[pc], nresults + 1),
            ExpKind::SafeCall | ExpKind::ChainCall => {
                let fs_pc = self.fs_ref().pc;
                let code = &mut self.fs().f.code;
                set_c(&mut code[pc], nresults + 1);

                if nresults != LUA_MULTRET {
                    set_b(&mut code[pc + 2], nresults - 1);

                    if (pc as i32) + 4 < fs_pc
                        && opcode(code[pc + 3]) == OP_JMP
                        && opcode(code[pc + 4]) == OP_LOADNIL
                    {
                        set_b(&mut code[pc + 4], nresults - 1);
                    }
                } else if e.k == ExpKind::ChainCall {
                    set_k(&mut code[pc + 2], 1);
                }
            }
            _ => {
                let freereg = i32::from(self.fs_ref().freereg);
                let code = &mut self.fs().f.code;
                set_c(&mut code[pc], nresults + 1);
                set_a(&mut code[pc], freereg);
                self.reserve_regs(1)?;
            }
        }

        Ok(())
    }

    pub fn set_multret(&mut self, e: &mut ExpDesc) -> Result<()> {
        self.set_returns(e, LUA_MULTRET)
    }

    fn str2k(&mut self, e: &mut ExpDesc) -> i32 {
        let k = self.string_k(e.strval());
        e.set_info(k);
        e.k = ExpKind::K;
        k
    }

    pub fn set_one_ret(&mut self, e: &mut ExpDesc) {
        match e.k {
            ExpKind::Call | ExpKind::SafeCall | ExpKind::ChainCall => {
                let instruction = self.fs_ref().f.code[e.pc() as usize];
                e.k = ExpKind::NonReloc;
                e.set_reg(arg_a(instruction));
            }
            ExpKind::Vararg => {
                set_c(&mut self.fs().f.code[e.pc() as usize], 2);
                e.k = ExpKind::Reloc;
            }
            _ => {}
        }
    }

    pub fn vapar2local(&mut self, var: &mut ExpDesc) {
        self.fs().f.need_vatab();
        var.k = ExpKind::Local;
    }

    pub fn discharge_vars(&mut self, e: &mut ExpDesc) -> Result<()> {
        match e.k {
            ExpKind::Const => {
                let value = self.actvar[e.info() as usize].k;
                Self::const2exp(value, e);
                e.code_primitive = ValType::Any;
            }
            ExpKind::VargVar | ExpKind::Local => {
                if e.k == ExpKind::VargVar {
                    self.vapar2local(e);
                }

                let prop = self.local_vardesc(e.var_vidx()).prop;
                e.code_primitive = self.types.get(prop).to_primitive();
                let ridx = e.var_ridx();
                e.set_reg(ridx);
                e.k = ExpKind::NonReloc;
            }
            ExpKind::Upval => {
                let pc = self.code_abc_k(OP_GETUPVAL, 0, e.info(), 0, 0)?;
                e.set_pc(pc);
                e.k = ExpKind::Reloc;
                e.code_primitive = ValType::Any;
            }
            ExpKind::IndexUp => {
                let pc = self.code_abc_k(OP_GETTABUP, 0, e.ind_t(), e.ind_idx(), 0)?;
                e.set_pc(pc);
                e.k = ExpKind::Reloc;
                e.code_primitive = ValType::Any;
            }
            ExpKind::IndexI => {
                self.free_reg(e.ind_t());
                let pc = self.code_abc_k(OP_GETI, 0, e.ind_t(), e.ind_idx(), 0)?;
                e.set_pc(pc);
                e.k = ExpKind::Reloc;
                e.code_primitive = ValType::Any;
            }
            ExpKind::IndexStr => {
                self.free_reg(e.ind_t());
                let pc = self.code_abc_k(OP_GETFIELD, 0, e.ind_t(), e.ind_idx(), 0)?;
                e.set_pc(pc);
                e.k = ExpKind::Reloc;
                e.code_primitive = ValType::Any;
            }
            ExpKind::Indexed => {
                self.free_regs(e.ind_t(), e.ind_idx());
                let pc = self.code_abc_k(OP_GETTABLE, 0, e.ind_t(), e.ind_idx(), 0)?;
                e.set_pc(pc);
                e.k = ExpKind::Reloc;
                e.code_primitive = ValType::Any;
            }
            ExpKind::VargInd => {
                self.free_regs(e.ind_t(), e.ind_idx());
                let pc = self.code_abc_k(OP_GETVARG, 0, e.ind_t(), e.ind_idx(), 0)?;
                e.set_pc(pc);
                e.k = ExpKind::Reloc;
                e.code_primitive = ValType::Any;
            }
            ExpKind::Vararg | ExpKind::Call | ExpKind::SafeCall | ExpKind::ChainCall => {
                self.set_one_ret(e);
                e.code_primitive = ValType::Any;
            }
            _ => {}
        }

        Ok(())
    }

    fn discharge2reg(&mut self, e: &mut ExpDesc, reg: i32) -> Result<()> {
        self.discharge_vars(e)?;

        match e.k {
            ExpKind::Nil => self.k_nil(reg, 1)?,
            ExpKind::False => {
                self.code_abc_k(OP_LOADFALSE, reg, 0, 0, 0)?;
            }
            ExpKind::True => {
                self.code_abc_k(OP_LOADTRUE, reg, 0, 0, 0)?;
            }
            ExpKind::KStr | ExpKind::K => {
                if e.k == ExpKind::KStr {
                    self.str2k(e);
                }

                self.code_k(reg, e.info())?;
            }
            ExpKind::KFlt => self.k_float(reg, e.nval())?,
            ExpKind::KInt => self.k_int(reg, e.ival())?,
            ExpKind::Reloc => {
                let pc = e.pc() as usize;
                set_a(&mut self.fs().f.code[pc], reg);
            }
            ExpKind::NonReloc | ExpKind::SafeCall | ExpKind::ChainCall => {
                if reg != e.reg() {
                    self.code_abc_k(OP_MOVE, reg, e.reg(), 0, 0)?;
                }
            }
            _ => return Ok(()),
        }

        e.set_reg(reg);
        e.k = ExpKind::NonReloc;
        Ok(())
    }

    fn discharge2anyreg(&mut self, e: &mut ExpDesc) -> Result<()> {
        if e.k != ExpKind::NonReloc && !e.k.is_skippable_call() {
            self.reserve_regs(1)?;
            let reg = i32::from(self.fs_ref().freereg) - 1;
            self.discharge2reg(e, reg)?;
        }

        Ok(())
    }

    fn code_loadbool(&mut self, a: i32, op: u32) -> Result<i32> {
        self.get_label();
        self.code_abc_k(op, a, 0, 0, 0)
    }

    fn need_value(&self, mut list: i32) -> bool {
        while list != NO_JUMP {
            let instruction = self.fs_ref().f.code[self.jump_control(list)];

            if opcode(instruction) != OP_TESTSET {
                return true;
            }

            list = self.get_jump(list);
        }

        false
    }

    fn exp2reg_inner(&mut self, e: &mut ExpDesc, reg: i32) -> Result<()> {
        self.discharge2reg(e, reg)?;

        if e.k == ExpKind::Jmp {
            let mut t = e.t;
            self.concat_jumps(&mut t, e.pc())?;
            e.t = t;
        }

        if e.has_jumps() {
            let mut p_f = NO_JUMP;
            let mut p_t = NO_JUMP;

            if self.need_value(e.t) || self.need_value(e.f) {
                let fj = if e.k == ExpKind::Jmp {
                    NO_JUMP
                } else {
                    self.jump()?
                };

                p_f = self.code_loadbool(reg, OP_LFALSESKIP)?;
                p_t = self.code_loadbool(reg, OP_LOADTRUE)?;
                self.patch_to_here(fj)?;
            }

            let final_label = self.get_label();
            self.patch_list_aux(e.f, final_label, reg, p_f)?;
            self.patch_list_aux(e.t, final_label, reg, p_t)?;
        }

        e.f = NO_JUMP;
        e.t = NO_JUMP;
        e.set_reg(reg);
        e.k = ExpKind::NonReloc;
        Ok(())
    }

    pub fn exp2nextreg(&mut self, e: &mut ExpDesc) -> Result<()> {
        self.discharge_vars(e)?;
        self.free_exp(e);
        self.reserve_regs(1)?;
        let reg = i32::from(self.fs_ref().freereg) - 1;
        self.exp2reg_inner(e, reg)
    }

    pub fn exp2anyreg(&mut self, e: &mut ExpDesc) -> Result<i32> {
        self.discharge_vars(e)?;

        if e.k == ExpKind::NonReloc || e.k.is_skippable_call() {
            if !e.has_jumps() {
                return Ok(e.reg());
            }

            if e.reg() >= self.nvarstack() {
                let reg = e.reg();
                self.exp2reg_inner(e, reg)?;
                return Ok(e.reg());
            }
        }

        self.exp2nextreg(e)?;
        Ok(e.reg())
    }

    pub fn exp2anyregup(&mut self, e: &mut ExpDesc) -> Result<()> {
        if (e.k != ExpKind::Upval && e.k != ExpKind::VargVar) || e.has_jumps() {
            self.exp2anyreg(e)?;
        }

        Ok(())
    }

    pub fn exp2val(&mut self, e: &mut ExpDesc) -> Result<()> {
        if e.k == ExpKind::Jmp || e.has_jumps() {
            self.exp2anyreg(e)?;
        } else {
            self.discharge_vars(e)?;
        }

        Ok(())
    }

    fn exp2k(&mut self, e: &mut ExpDesc) -> bool {
        if e.has_jumps() {
            return false;
        }

        let info = match e.k {
            ExpKind::True => self.bool_t(),
            ExpKind::False => self.bool_f(),
            ExpKind::Nil => self.nil_k(),
            ExpKind::KInt => self.int_k(e.ival()),
            ExpKind::KFlt => self.number_k(e.nval()),
            ExpKind::KStr => self.string_k(e.strval()),
            ExpKind::K => e.info(),
            _ => return false,
        };

        if info <= MAXINDEXRK {
            e.k = ExpKind::K;
            e.set_info(info);
            return true;
        }

        false
    }

    pub fn exp2rk(&mut self, e: &mut ExpDesc) -> Result<bool> {
        if self.exp2k(e) {
            return Ok(true);
        }

        self.exp2anyreg(e)?;
        Ok(false)
    }

    fn code_abrk(&mut self, op: u32, a: i32, b: i32, ec: &mut ExpDesc) -> Result<()> {
        let k = self.exp2rk(ec)?;
        self.code_abc_k(op, a, b, ec.info(), i32::from(k))?;
        Ok(())
    }

    pub fn store_var(&mut self, var: &ExpDesc, ex: &mut ExpDesc) -> Result<()> {
        self.forget_narrowed(var);

        match var.k {
            ExpKind::Local => {
                self.free_exp(ex);
                return self.exp2reg_inner(ex, var.var_ridx());
            }
            ExpKind::Upval => {
                let e = self.exp2anyreg(ex)?;
                self.code_abc_k(OP_SETUPVAL, e, var.info(), 0, 0)?;
            }
            ExpKind::IndexUp => self.code_abrk(OP_SETTABUP, var.ind_t(), var.ind_idx(), ex)?,
            ExpKind::IndexI => self.code_abrk(OP_SETI, var.ind_t(), var.ind_idx(), ex)?,
            ExpKind::IndexStr => self.code_abrk(OP_SETFIELD, var.ind_t(), var.ind_idx(), ex)?,
            ExpKind::VargInd | ExpKind::Indexed => {
                if var.k == ExpKind::VargInd {
                    self.fs().f.need_vatab();
                }

                self.code_abrk(OP_SETTABLE, var.ind_t(), var.ind_idx(), ex)?;
            }
            _ => {}
        }

        self.free_exp(ex);
        Ok(())
    }

    pub fn prep_call_first_arg(&mut self, e: &mut ExpDesc, func: &mut ExpDesc) -> Result<()> {
        self.discharge_vars(e)?;
        self.discharge_vars(func)?;
        self.free_exps(e, func);
        let basereg = i32::from(self.fs_ref().freereg);
        self.reserve_regs(2)?;

        let mut freg = if func.k == ExpKind::NonReloc {
            func.reg()
        } else {
            -1
        };

        let mut ereg = if e.k == ExpKind::NonReloc {
            e.reg()
        } else {
            -1
        };

        let mut fcanreloc = true;

        if ereg == basereg {
            if freg == basereg + 1 {
                self.check_stack(1)?;
                let tmpreg = basereg + 2;
                self.code_abc_k(OP_MOVE, tmpreg, freg, 0, 0)?;
                freg = tmpreg;
            }

            self.code_abc_k(OP_MOVE, basereg + 1, ereg, 0, 0)?;
            ereg = basereg + 1;
            fcanreloc = false;
        }

        if freg == basereg + 1 {
            self.code_abc_k(OP_MOVE, basereg, freg, 0, 0)?;
            freg = basereg;
        }

        if freg == -1 {
            if !fcanreloc {
                self.check_stack(1)?;
                self.exp2reg_inner(func, basereg + 2)?;
                freg = basereg;
                self.code_abc_k(OP_MOVE, freg, basereg + 2, 0, 0)?;
            } else {
                freg = basereg;
                self.exp2reg_inner(func, freg)?;
            }
        }

        if ereg == -1 {
            ereg = basereg + 1;
            self.exp2reg_inner(e, ereg)?;
        }

        if basereg != freg {
            self.code_abc_k(OP_MOVE, basereg, freg, 0, 0)?;
        }

        if basereg + 1 != ereg {
            self.code_abc_k(OP_MOVE, basereg + 1, ereg, 0, 0)?;
        }

        self.fs().freereg = (basereg + 2) as u8;
        e.set_reg(basereg);
        e.k = ExpKind::NonReloc;
        Ok(())
    }

    fn negate_condition(&mut self, pc: i32) {
        let index = self.jump_control(pc);
        let instruction = &mut self.fs().f.code[index];
        let k = arg_k(*instruction);
        set_k(instruction, k ^ 1);
    }

    pub fn invert_cond(&mut self, list: i32) {
        self.negate_condition(list);
    }

    fn jump_on_cond(&mut self, e: &mut ExpDesc, cond: i32) -> Result<i32> {
        if e.k == ExpKind::Reloc {
            let instruction = self.fs_ref().f.code[e.pc() as usize];

            if opcode(instruction) == OP_NOT {
                self.remove_last_instruction();
                return self.condjump(OP_TEST, arg_b(instruction), 0, 0, i32::from(cond == 0));
            }
        }

        self.discharge2anyreg(e)?;
        self.free_exp(e);
        self.condjump(OP_TESTSET, NO_REG, e.reg(), 0, cond)
    }

    fn const_value(&self, e: &ExpDesc) -> Constant {
        self.actvar[e.info() as usize].k
    }

    pub fn is_always_nil(&self, e: &ExpDesc, jumps_are_ok: bool) -> bool {
        if e.has_jumps() && !jumps_are_ok {
            return false;
        }

        if e.k == ExpKind::Const {
            return self.const_value(e) == Constant::Nil;
        }

        e.k == ExpKind::Nil
    }

    pub fn is_always_true(&self, e: &ExpDesc, jumps_are_ok: bool) -> bool {
        if e.has_jumps() && !jumps_are_ok {
            return false;
        }

        if e.k == ExpKind::Const {
            return matches!(
                self.const_value(e),
                Constant::Int(_) | Constant::Float(_) | Constant::Str(_) | Constant::True
            );
        }

        matches!(
            e.k,
            ExpKind::K | ExpKind::KFlt | ExpKind::KInt | ExpKind::KStr | ExpKind::True
        )
    }

    pub fn is_always_false(&self, e: &ExpDesc, jumps_are_ok: bool) -> bool {
        if e.has_jumps() && !jumps_are_ok {
            return false;
        }

        if e.k == ExpKind::Const {
            return matches!(self.const_value(e), Constant::Nil | Constant::False);
        }

        e.k == ExpKind::Nil || e.k == ExpKind::False
    }

    pub fn go_if_true(&mut self, e: &mut ExpDesc) -> Result<()> {
        self.discharge_vars(e)?;

        let pc = if self.is_always_true(e, true) {
            NO_JUMP
        } else if e.k == ExpKind::Jmp {
            self.negate_condition(e.pc());
            e.pc()
        } else {
            self.jump_on_cond(e, 0)?
        };

        let mut f = e.f;
        self.concat_jumps(&mut f, pc)?;
        e.f = f;
        self.patch_to_here(e.t)?;
        e.t = NO_JUMP;
        Ok(())
    }

    pub fn go_if_false(&mut self, e: &mut ExpDesc) -> Result<()> {
        self.discharge_vars(e)?;

        let pc = if self.is_always_false(e, true) {
            NO_JUMP
        } else if e.k == ExpKind::Jmp {
            e.pc()
        } else {
            self.jump_on_cond(e, 1)?
        };

        let mut t = e.t;
        self.concat_jumps(&mut t, pc)?;
        e.t = t;
        self.patch_to_here(e.f)?;
        e.f = NO_JUMP;
        Ok(())
    }

    fn code_not(&mut self, e: &mut ExpDesc) -> Result<()> {
        match e.k {
            ExpKind::Nil | ExpKind::False => e.k = ExpKind::True,
            ExpKind::K | ExpKind::KFlt | ExpKind::KInt | ExpKind::KStr | ExpKind::True => {
                e.k = ExpKind::False;
            }
            ExpKind::Jmp => self.negate_condition(e.pc()),
            ExpKind::Reloc | ExpKind::NonReloc => {
                self.discharge2anyreg(e)?;
                self.free_exp(e);
                let pc = self.code_abc_k(OP_NOT, 0, e.reg(), 0, 0)?;
                e.set_pc(pc);
                e.k = ExpKind::Reloc;
            }
            _ => {}
        }

        std::mem::swap(&mut e.f, &mut e.t);
        self.remove_values(e.f);
        self.remove_values(e.t);
        Ok(())
    }

    fn is_kstr(&self, e: &ExpDesc) -> bool {
        e.k == ExpKind::K
            && !e.has_jumps()
            && e.info() <= MAXINDEXRK
            && matches!(
                self.fs_ref().f.k.get(e.info() as usize),
                Some(Constant::Str(s)) if self.strings.is_short(*s)
            )
    }

    pub fn k_self(&mut self, e: &mut ExpDesc, key: &mut ExpDesc) -> Result<()> {
        self.exp2anyreg(e)?;
        let ereg = e.info();
        self.free_exp(e);
        let base = i32::from(self.fs_ref().freereg);
        e.set_info(base);
        e.k = ExpKind::NonReloc;
        self.reserve_regs(2)?;

        if self.strings.is_short(key.strval()) && self.exp2k(key) {
            self.code_abc_k(OP_SELF, base, ereg, key.info(), 1)?;
        } else {
            self.exp2anyreg(key)?;
            self.code_abc_k(OP_MOVE, base + 1, ereg, 0, 0)?;
            self.code_abc_k(OP_GETTABLE, base, ereg, key.info(), 1)?;
        }

        self.free_exp(key);
        Ok(())
    }

    pub fn indexed(&mut self, t: &mut ExpDesc, k: &mut ExpDesc) -> Result<()> {
        let mut keystr = -1;

        if k.k == ExpKind::KStr {
            keystr = self.str2k(k);
        }

        if t.k == ExpKind::Upval && !self.is_kstr(k) {
            self.exp2anyreg(t)?;
        }

        if t.k == ExpKind::Upval {
            let upvalue = t.info();
            t.set_ind_t(upvalue);
            t.set_ind_idx(k.info());
            t.k = ExpKind::IndexUp;
        } else if t.k == ExpKind::VargVar {
            let kreg = self.exp2anyreg(k)?;
            let vreg = t.var_ridx();
            t.set_ind_t(vreg);
            t.set_ind_idx(kreg);
            t.k = ExpKind::VargInd;
        } else {
            let table = if t.k == ExpKind::Local {
                t.var_ridx()
            } else {
                t.info()
            };

            t.set_ind_t(table);

            if self.is_kstr(k) {
                t.set_ind_idx(k.info());
                t.k = ExpKind::IndexStr;
            } else if is_cint(k) {
                t.set_ind_idx(k.ival() as i32);
                t.k = ExpKind::IndexI;
            } else {
                let reg = self.exp2anyreg(k)?;
                t.set_ind_idx(reg);
                t.k = ExpKind::Indexed;
            }
        }

        t.set_ind_keystr(keystr);
        t.set_ind_ro(false);
        Ok(())
    }

    fn const_folding(op: ArithOp, e1: &mut ExpDesc, e2: &ExpDesc) -> bool {
        let (Some(v1), Some(v2)) = (to_numeral(e1), to_numeral(e2)) else {
            return false;
        };

        if !valid_op(op, v1, v2) {
            return false;
        }

        match raw_arith(op, v1, v2) {
            Number::Int(value) => {
                e1.k = ExpKind::KInt;
                e1.set_ival(value);
            }
            Number::Float(value) => {
                if value.is_nan() || value == 0.0 {
                    return false;
                }

                e1.k = ExpKind::KFlt;
                e1.set_nval(value);
            }
        }

        true
    }

    fn code_unexpval(&mut self, op: u32, e: &mut ExpDesc, line: i32) -> Result<()> {
        let r = self.exp2anyreg(e)?;
        self.free_exp(e);
        let pc = self.code_abc_k(op, 0, r, 0, 0)?;
        e.set_pc(pc);
        e.k = ExpKind::Reloc;
        self.fix_line(line);
        Ok(())
    }

    fn finish_binexpval(
        &mut self,
        e1: &mut ExpDesc,
        e2: &ExpDesc,
        op: u32,
        v2: i32,
        flip: i32,
        line: i32,
        mmop: u32,
        event: i32,
    ) -> Result<()> {
        let v1 = self.exp2anyreg(e1)?;
        let pc = self.code_abc_k(op, 0, v1, v2, 0)?;
        self.free_exps(e1, e2);
        e1.set_pc(pc);
        e1.k = ExpKind::Reloc;
        self.fix_line(line);
        self.code_abc_k(mmop, v1, v2, event, flip)?;
        self.fix_line(line);
        Ok(())
    }

    fn code_binexpval(
        &mut self,
        opr: BinOpr,
        e1: &mut ExpDesc,
        e2: &mut ExpDesc,
        line: i32,
    ) -> Result<()> {
        let op = OP_ADD + arith_index(opr);
        let v2 = self.exp2anyreg(e2)?;
        self.finish_binexpval(e1, e2, op, v2, 0, line, OP_MMBIN, tm_event(opr))
    }

    fn code_bini(
        &mut self,
        op: u32,
        e1: &mut ExpDesc,
        e2: &ExpDesc,
        flip: i32,
        line: i32,
        event: i32,
    ) -> Result<()> {
        let v2 = int_to_sc(e2.ival() as i32);
        self.finish_binexpval(e1, e2, op, v2, flip, line, OP_MMBINI, event)
    }

    fn code_bink(
        &mut self,
        opr: BinOpr,
        e1: &mut ExpDesc,
        e2: &ExpDesc,
        flip: i32,
        line: i32,
    ) -> Result<()> {
        let event = tm_event(opr);
        let v2 = e2.info();
        let op = OP_ADDK + arith_index(opr);
        self.finish_binexpval(e1, e2, op, v2, flip, line, OP_MMBINK, event)
    }

    fn finish_binexpneg(
        &mut self,
        e1: &mut ExpDesc,
        e2: &ExpDesc,
        op: u32,
        line: i32,
        event: i32,
    ) -> Result<bool> {
        if !is_kint(e2) {
            return Ok(false);
        }

        let i2 = e2.ival();

        if !(fits_c(i2) && fits_c(i2.wrapping_neg())) {
            return Ok(false);
        }

        let v2 = i2 as i32;
        self.finish_binexpval(e1, e2, op, int_to_sc(-v2), 0, line, OP_MMBINI, event)?;
        let pc = (self.fs_ref().pc - 1) as usize;
        set_b(&mut self.fs().f.code[pc], int_to_sc(v2));
        Ok(true)
    }

    fn code_bin_nok(
        &mut self,
        opr: BinOpr,
        e1: &mut ExpDesc,
        e2: &mut ExpDesc,
        flip: bool,
        line: i32,
    ) -> Result<()> {
        if flip {
            std::mem::swap(e1, e2);
        }

        self.code_binexpval(opr, e1, e2, line)
    }

    fn code_arith(
        &mut self,
        opr: BinOpr,
        e1: &mut ExpDesc,
        e2: &mut ExpDesc,
        flip: bool,
        line: i32,
    ) -> Result<()> {
        if to_numeral(e2).is_some() && self.exp2k(e2) {
            self.code_bink(opr, e1, e2, i32::from(flip), line)
        } else {
            self.code_bin_nok(opr, e1, e2, flip, line)
        }
    }

    fn code_commutative(
        &mut self,
        op: BinOpr,
        e1: &mut ExpDesc,
        e2: &mut ExpDesc,
        line: i32,
    ) -> Result<()> {
        let mut flip = false;

        if to_numeral(e1).is_some() {
            std::mem::swap(e1, e2);
            flip = true;
        }

        if op == BinOpr::Add && is_scint(e2) {
            self.code_bini(OP_ADDI, e1, e2, i32::from(flip), line, TM_ADD)
        } else {
            self.code_arith(op, e1, e2, flip, line)
        }
    }

    fn code_bitwise(
        &mut self,
        opr: BinOpr,
        e1: &mut ExpDesc,
        e2: &mut ExpDesc,
        line: i32,
    ) -> Result<()> {
        let mut flip = false;

        if e1.k == ExpKind::KInt {
            std::mem::swap(e1, e2);
            flip = true;
        }

        if e2.k == ExpKind::KInt && self.exp2k(e2) {
            self.code_bink(opr, e1, e2, i32::from(flip), line)
        } else {
            self.code_bin_nok(opr, e1, e2, flip, line)
        }
    }

    fn code_order(&mut self, opr: BinOpr, e1: &mut ExpDesc, e2: &mut ExpDesc) -> Result<i32> {
        let order = if opr == BinOpr::Lt { 0 } else { 1 };
        let (r1, r2, op);
        let mut isfloat = false;

        if let Some(im) = is_scnumber(e2, &mut isfloat) {
            r1 = self.exp2anyreg(e1)?;
            r2 = im;
            op = OP_LTI + order;
        } else if let Some(im) = is_scnumber(e1, &mut isfloat) {
            r1 = self.exp2anyreg(e2)?;
            r2 = im;
            op = OP_GTI + order;
        } else {
            r1 = self.exp2anyreg(e1)?;
            r2 = self.exp2anyreg(e2)?;
            op = OP_LT + order;
        }

        self.free_exps(e1, e2);
        self.condjump(op, r1, r2, i32::from(isfloat), 1)
    }

    fn code_eq(&mut self, opr: BinOpr, e1: &mut ExpDesc, e2: &mut ExpDesc) -> Result<()> {
        if e1.k != ExpKind::NonReloc && !e1.k.is_skippable_call() {
            std::mem::swap(e1, e2);
        }

        if e1.k.is_const()
            && e2.k.is_const()
            && !e1.has_jumps()
            && !e2.has_jumps()
            && (e1.k != ExpKind::KInt || e2.k != ExpKind::KFlt)
            && (e1.k != ExpKind::KFlt || e2.k != ExpKind::KInt)
        {
            let mut eq = false;

            if e1.k == e2.k {
                eq = match e1.k {
                    ExpKind::KFlt => e1.nval() == e2.nval(),
                    ExpKind::KInt => e1.ival() == e2.ival(),
                    ExpKind::KStr => e1.strval() == e2.strval(),
                    ExpKind::Const => e1.info() == e2.info(),
                    _ => true,
                };
            }

            e1.k = if eq ^ (opr != BinOpr::Eq) {
                ExpKind::True
            } else {
                ExpKind::False
            };

            return Ok(());
        }

        let r1 = self.exp2anyreg(e1)?;
        let (op, r2);
        let mut isfloat = false;

        if let Some(im) = is_scnumber(e2, &mut isfloat) {
            op = OP_EQI;
            r2 = im;
        } else if self.exp2rk(e2)? {
            op = OP_EQK;
            r2 = e2.info();
        } else {
            op = OP_EQ;
            r2 = self.exp2anyreg(e2)?;
        }

        self.free_exps(e1, e2);
        let pc = self.condjump(op, r1, r2, i32::from(isfloat), i32::from(opr == BinOpr::Eq))?;
        e1.set_pc(pc);
        e1.k = ExpKind::Jmp;
        Ok(())
    }

    pub fn prefix(&mut self, opr: UnOpr, e: &mut ExpDesc, line: i32) -> Result<()> {
        let mut ef = ExpDesc {
            k: ExpKind::KInt,
            code_primitive: ValType::Any,
            ..ExpDesc::default()
        };

        ef.set_ival(0);
        self.discharge_vars(e)?;

        match opr {
            UnOpr::Minus | UnOpr::BNot => {
                let op = if opr == UnOpr::Minus {
                    ArithOp::Negate
                } else {
                    ArithOp::BitNot
                };

                if Self::const_folding(op, e, &ef) {
                    return Ok(());
                }

                let code = if opr == UnOpr::Minus { OP_UNM } else { OP_BNOT };
                self.code_unexpval(code, e, line)
            }
            UnOpr::Len => self.code_unexpval(OP_LEN, e, line),
            UnOpr::Not => self.code_not(e),
            UnOpr::None => Ok(()),
        }
    }

    fn loaded_string(&self, e: &ExpDesc) -> Option<StrId> {
        let fs = self.fs_ref();

        if self.optimizer.is_none()
            || e.k != ExpKind::NonReloc
            || e.info() != i32::from(fs.freereg) - 1
            || fs.lasttarget >= fs.pc - 1
        {
            return None;
        }

        let instruction = fs.f.code[(fs.pc - 1) as usize];

        if opcode(instruction) != OP_LOADK || arg_a(instruction) != e.info() {
            return None;
        }

        match fs.f.k.get((instruction >> POS_BX) as usize) {
            Some(Constant::Str(id)) => Some(*id),
            _ => None,
        }
    }

    pub fn infix(&mut self, op: BinOpr, v: &mut ExpDesc) -> Result<()> {
        self.discharge_vars(v)?;

        match op {
            BinOpr::And => self.go_if_true(v)?,
            BinOpr::Or => self.go_if_false(v)?,
            BinOpr::Coal => {
                if self.is_always_nil(v, true) {
                    self.reserve_regs(1)?;
                    let reg = i32::from(self.fs_ref().freereg) - 1;
                    v.set_reg(reg);
                    v.set_pc(NO_JUMP);
                } else {
                    self.exp2nextreg(v)?;
                    self.infix(BinOpr::Ne, v)?;

                    let mut nil = ExpDesc {
                        k: ExpKind::Nil,
                        ..ExpDesc::default()
                    };

                    let line = self.line_number();
                    self.posfix(BinOpr::Ne, v, &mut nil, line)?;
                    let fs = self.fs();
                    fs.freereg = fs.freereg.wrapping_add(1);
                }
            }
            BinOpr::Concat => self.exp2nextreg(v)?,
            BinOpr::Add
            | BinOpr::Sub
            | BinOpr::Mul
            | BinOpr::Div
            | BinOpr::IDiv
            | BinOpr::Mod
            | BinOpr::Pow
            | BinOpr::BAnd
            | BinOpr::BOr
            | BinOpr::BXor
            | BinOpr::Shl
            | BinOpr::Shr => {
                if to_numeral(v).is_none() {
                    self.exp2anyreg(v)?;
                }
            }
            BinOpr::Eq | BinOpr::Ne => {
                if !v.k.is_const() || v.has_jumps() {
                    self.exp2rk(v)?;
                }
            }
            BinOpr::Lt | BinOpr::Le | BinOpr::Gt | BinOpr::Ge
                if is_scnumber(v, &mut false).is_none() =>
            {
                self.exp2anyreg(v)?;
            }
            _ => {}
        }

        Ok(())
    }

    fn code_concat(&mut self, e1: &ExpDesc, e2: &ExpDesc, line: i32) -> Result<()> {
        if self.previous_opcode() == OP_CONCAT
            && let Some(index) = self.previous_instruction()
        {
            let n = arg_b(self.fs_ref().f.code[index]);
            self.free_exp(e2);
            let instruction = &mut self.fs().f.code[index];
            set_a(instruction, e1.reg());
            set_b(instruction, n + 1);
        } else {
            self.code_abc_k(OP_CONCAT, e1.reg(), 2, 0, 0)?;
            self.free_exp(e2);
            self.fix_line(line);
        }

        Ok(())
    }

    pub fn posfix(
        &mut self,
        mut opr: BinOpr,
        e1: &mut ExpDesc,
        e2: &mut ExpDesc,
        line: i32,
    ) -> Result<()> {
        self.discharge_vars(e2)?;

        if opr <= BinOpr::Shr && Self::const_folding(arith_op(opr), e1, e2) {
            return Ok(());
        }

        if e1.k == ExpKind::NonReloc && e1.code_primitive == ValType::Int {
            let pow2 = |value: i64| value & value.wrapping_sub(1) == 0;

            match opr {
                BinOpr::Mod if e2.k == ExpKind::KInt && pow2(e2.ival()) => {
                    opr = BinOpr::BAnd;
                    e2.set_ival(e2.ival().wrapping_sub(1));
                }
                BinOpr::IDiv if e2.k == ExpKind::KInt && pow2(e2.ival()) => {
                    opr = BinOpr::Shr;
                    e2.set_ival((e2.ival() as f64).log2() as i64);
                }
                BinOpr::Shl if e2.k == ExpKind::KInt && e2.ival() == 1 => {
                    opr = BinOpr::Add;
                    *e2 = *e1;
                }
                BinOpr::Pow if e2.k == ExpKind::KInt && e2.ival() == 2 => {
                    opr = BinOpr::Mul;
                    *e2 = *e1;
                }
                _ => {}
            }
        }

        match opr {
            BinOpr::And => {
                let mut f = e2.f;
                self.concat_jumps(&mut f, e1.f)?;
                e2.f = f;
                *e1 = *e2;
            }
            BinOpr::Or => {
                let mut t = e2.t;
                self.concat_jumps(&mut t, e1.t)?;
                e2.t = t;
                *e1 = *e2;
            }
            BinOpr::Coal => {
                self.exp2reg(e2, e1.reg())?;
                self.patch_to_here(e1.pc())?;
                e1.k = ExpKind::NonReloc;
            }
            BinOpr::Concat
                if e2.k == ExpKind::KStr
                    && let Some(left) = self.loaded_string(e1) =>
            {
                let mut joined = self.str_bytes(left).to_vec();
                joined.extend_from_slice(self.str_bytes(e2.strval()));
                self.remove_last_instruction();
                self.fs().freereg -= 1;
                *e1 = ExpDesc::string(self.intern(&joined));
            }
            BinOpr::Concat => {
                self.exp2nextreg(e2)?;
                self.code_concat(e1, e2, line)?;
            }
            BinOpr::Add | BinOpr::Mul => self.code_commutative(opr, e1, e2, line)?,
            BinOpr::Sub => {
                if !self.finish_binexpneg(e1, e2, OP_ADDI, line, TM_SUB)? {
                    self.code_arith(opr, e1, e2, false, line)?;
                }
            }
            BinOpr::Div | BinOpr::IDiv | BinOpr::Mod | BinOpr::Pow => {
                self.code_arith(opr, e1, e2, false, line)?;
            }
            BinOpr::BAnd | BinOpr::BOr | BinOpr::BXor => self.code_bitwise(opr, e1, e2, line)?,
            BinOpr::Shl => {
                if is_scint(e1) {
                    std::mem::swap(e1, e2);
                    self.code_bini(OP_SHLI, e1, e2, 1, line, TM_SHL)?;
                } else if !self.finish_binexpneg(e1, e2, OP_SHRI, line, TM_SHL)? {
                    self.code_binexpval(opr, e1, e2, line)?;
                }
            }
            BinOpr::Shr => {
                if is_scint(e2) {
                    self.code_bini(OP_SHRI, e1, e2, 0, line, TM_SHR)?;
                } else {
                    self.code_binexpval(opr, e1, e2, line)?;
                }
            }
            BinOpr::Eq | BinOpr::Ne => self.code_eq(opr, e1, e2)?,
            BinOpr::Gt | BinOpr::Ge => {
                let order = if opr == BinOpr::Gt {
                    BinOpr::Lt
                } else {
                    BinOpr::Le
                };

                let mut left = *e2;
                let mut right = *e1;
                let pc = self.code_order(order, &mut left, &mut right)?;
                *e2 = left;
                *e1 = right;
                e1.set_pc(pc);
                e1.k = ExpKind::Jmp;
            }
            BinOpr::Lt | BinOpr::Le => {
                let mut left = *e1;
                let pc = self.code_order(opr, &mut left, e2)?;
                *e1 = left;
                e1.set_pc(pc);
                e1.k = ExpKind::Jmp;
            }
            _ => {}
        }

        Ok(())
    }

    pub fn fix_line(&mut self, line: i32) {
        self.remove_last_line_info();
        self.save_line_info(line);
    }

    pub fn set_table_size(&mut self, pc: i32, ra: i32, asize: i32, hsize: i32) {
        let extra = asize / (MAXARG_VC + 1);
        let rc = asize % (MAXARG_VC + 1);
        let k = i32::from(extra > 0);

        let hsize = if hsize != 0 {
            ceil_log2(hsize as u32) + 1
        } else {
            0
        };

        let code = &mut self.fs().f.code;
        code[pc as usize] = create_vabc_k(OP_NEWTABLE, ra, hsize, rc, k);
        code[pc as usize + 1] = create_ax(OP_EXTRAARG, extra);
    }

    pub fn set_list(&mut self, base: i32, mut nelems: i32, mut tostore: i32) -> Result<()> {
        if tostore == LUA_MULTRET {
            tostore = 0;
        }

        if nelems <= MAXARG_VC {
            self.code_vabc_k(OP_SETLIST, base, tostore, nelems, 0)?;
        } else {
            let extra = nelems / (MAXARG_VC + 1);
            nelems %= MAXARG_VC + 1;
            self.code_vabc_k(OP_SETLIST, base, tostore, nelems, 1)?;
            self.code_extra_arg(extra)?;
        }

        self.fs().freereg = (base + 1) as u8;
        Ok(())
    }

    fn final_target(code: &[u32], mut i: usize) -> usize {
        for _ in 0..100 {
            let instruction = code[i];

            if opcode(instruction) != OP_JMP {
                break;
            }

            i = (i as i32 + arg_sj(instruction) + 1) as usize;
        }

        i
    }

    pub fn finish(&mut self) -> Result<()> {
        let fs = self.fs();

        if fs.f.flag & PF_VATAB != 0 {
            fs.f.flag &= !PF_VAHID;
        }

        let flag = fs.f.flag;
        let numparams = i32::from(fs.f.numparams);
        let needclose = fs.needclose;

        for i in 0..fs.pc as usize {
            self.fit_call_arguments(i)?;
            let code = &mut self.fs().f.code;
            let op = opcode(code[i]);

            match op {
                OP_RETURN0 | OP_RETURN1 | OP_RETURN | OP_TAILCALL => {
                    let short_return = op == OP_RETURN0 || op == OP_RETURN1;

                    if short_return && !(needclose || flag & PF_VAHID != 0) {
                        continue;
                    }

                    if short_return {
                        set_opcode(&mut code[i], OP_RETURN);
                    }

                    if needclose {
                        set_k(&mut code[i], 1);
                    }

                    if flag & PF_VAHID != 0 {
                        set_c(&mut code[i], numparams + 1);
                    }
                }
                OP_GETVARG if flag & PF_VATAB != 0 => set_opcode(&mut code[i], OP_GETTABLE),
                OP_VARARG if flag & PF_VATAB != 0 => set_k(&mut code[i], 1),
                OP_JMP => {
                    let target = Self::final_target(code, i);
                    self.fix_jump(i as i32, target as i32)?;
                }
                _ => {}
            }
        }

        Ok(())
    }

    pub fn exp2reg(&mut self, e: &mut ExpDesc, reg: i32) -> Result<()> {
        self.discharge_vars(e)?;
        self.free_exp(e);
        self.exp2reg_inner(e, reg)
    }
}
