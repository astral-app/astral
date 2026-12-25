use crate::code::{BinOpr, UnOpr};
use crate::described::kind_named;
use crate::expdesc::{ExpDesc, ExpKind};
use crate::func::{BlockType, LabelName, RDKVAVAR, Vardesc};
use crate::lexer::*;
use crate::opcodes::*;
use crate::parser::{N_OVERRIDABLE, N_RESERVED, N_RESERVED_NON_VALUE, Parser};
use crate::proto::{Constant, Proto};
use crate::report::Place;
use crate::strings::StrId;
use crate::types::{HintId, MAX_TYPED_RETURNS, TDN_LIMIT, TDN_NOINFO, TypeDesc, TypeHint, ValType};
use crate::{Error, Result};

pub const METHOD_CALL_IN_TERNARY: &str =
    "a method call before the ':' of a ternary expression needs brackets around it";

pub const E_NO_METHOD_CALL: i32 = 1 << 0;
pub const E_NO_CALL: i32 = 1 << 1;
pub const E_NO_BOR: i32 = 1 << 2;
pub const E_PIPERHS: i32 = 1 << 3;
pub const E_WALRUS: i32 = 1 << 4;
pub const E_OR_KILLED_WALRUS: i32 = 1 << 5;
pub const E_NO_CONSUME_COLON: i32 = 1 << 6;
pub const E_NESTED: i32 = 1 << 7;
pub const E_TARGET: i32 = 1 << 8;

/// How far the instruction that gives nil is behind a call that a chain may skip.
const SAFE_CALL_NIL: i32 = 2;

const UNARY_PRIORITY: i32 = 12;

/// A parameter in braces, and the names its table is unpacked into.
pub struct UnpackedParameter {
    pub parameter: StrId,
    pub pairs: Vec<(StrId, ExpDesc)>,
}

#[derive(Clone, Debug)]
pub struct Prop {
    pub n: i8,
    pub h: [TypeHint; MAX_TYPED_RETURNS],
}

const WALRUS_AFTER_OR: &str = "due to the 'or', it is no longer guaranteed that the local will be initialized by the time it's in scope.";

fn value_type_name(ty: ValType) -> &'static str {
    match ty {
        ValType::None => "none",
        ValType::Any => "any",
        ValType::Null => "void",
        ValType::Nil => "nil",
        ValType::Number => "number",
        ValType::Int => "int",
        ValType::Flt => "float",
        ValType::Bool => "boolean",
        ValType::Str => "string",
        ValType::Table => "table",
        ValType::Func => "function",
        ValType::Userdata => "userdata",
    }
}

impl Default for Prop {
    fn default() -> Self {
        Prop {
            n: TDN_NOINFO,
            h: Default::default(),
        }
    }
}

pub struct ConsControl {
    pub v: ExpDesc,
    pub t: ExpDesc,
    td: Option<TypeDesc>,
    fields: std::collections::HashSet<StrId>,
    pub nh: i32,
    pub na: i32,
    pub tostore: i32,
    pub maxtostore: i32,
}

fn priority(op: BinOpr) -> (i32, i32) {
    match op {
        BinOpr::Add | BinOpr::Sub => (10, 10),
        BinOpr::Mul | BinOpr::Mod => (11, 11),
        BinOpr::Pow => (14, 13),
        BinOpr::Div | BinOpr::IDiv => (11, 11),
        BinOpr::BAnd => (6, 6),
        BinOpr::BOr => (4, 4),
        BinOpr::BXor => (5, 5),
        BinOpr::Shl | BinOpr::Shr => (7, 7),
        BinOpr::Concat => (9, 8),
        BinOpr::Eq
        | BinOpr::Lt
        | BinOpr::Le
        | BinOpr::Ne
        | BinOpr::Gt
        | BinOpr::Ge
        | BinOpr::Spaceship
        | BinOpr::InstanceOf => (3, 3),
        BinOpr::And => (2, 2),
        BinOpr::Or | BinOpr::Coal => (1, 1),
        BinOpr::IPow => (14, 13),
        BinOpr::None => (0, 0),
    }
}

fn unopr(token: i32) -> UnOpr {
    match token {
        TK_NOT => UnOpr::Not,
        t if t == b'-' as i32 => UnOpr::Minus,
        t if t == b'~' as i32 => UnOpr::BNot,
        t if t == b'#' as i32 => UnOpr::Len,
        _ => UnOpr::None,
    }
}

pub fn binopr(token: i32) -> BinOpr {
    match token {
        t if t == b'+' as i32 => BinOpr::Add,
        t if t == b'-' as i32 => BinOpr::Sub,
        t if t == b'*' as i32 => BinOpr::Mul,
        t if t == b'%' as i32 => BinOpr::Mod,
        t if t == b'^' as i32 => BinOpr::Pow,
        t if t == b'/' as i32 => BinOpr::Div,
        TK_IDIV => BinOpr::IDiv,
        t if t == b'&' as i32 => BinOpr::BAnd,
        t if t == b'|' as i32 => BinOpr::BOr,
        t if t == b'~' as i32 => BinOpr::BXor,
        TK_SHL => BinOpr::Shl,
        TK_SHR => BinOpr::Shr,
        TK_CONCAT => BinOpr::Concat,
        TK_NE | TK_NE2 => BinOpr::Ne,
        TK_EQ => BinOpr::Eq,
        t if t == b'<' as i32 => BinOpr::Lt,
        TK_LE => BinOpr::Le,
        t if t == b'>' as i32 => BinOpr::Gt,
        TK_GE => BinOpr::Ge,
        TK_SPACESHIP => BinOpr::Spaceship,
        TK_INSTANCEOF => BinOpr::InstanceOf,
        TK_AND => BinOpr::And,
        TK_OR => BinOpr::Or,
        TK_COAL => BinOpr::Coal,
        TK_IPOW => BinOpr::IPow,
        _ => BinOpr::None,
    }
}

fn can_chain(op: BinOpr) -> bool {
    matches!(op, BinOpr::Lt | BinOpr::Le | BinOpr::Gt | BinOpr::Ge)
}

pub fn ch(c: u8) -> i32 {
    i32::from(c)
}

fn max_to_store(freereg: u8) -> i32 {
    let free = MAX_FSTACK - i32::from(freereg);

    if free >= 160 {
        free / 5
    } else if free >= 80 {
        10
    } else {
        1
    }
}

impl Parser<'_> {
    pub fn check_type_hint(&mut self, th: &mut TypeHint) -> Result<()> {
        self.nested(|parser| parser.type_hint(th))
    }

    fn type_hint(&mut self, th: &mut TypeHint) -> Result<()> {
        if self.testnext(ch(b'?')) {
            self.types.emplace_type(th, ValType::Null);
        }

        let mut is_known = true;

        loop {
            let one = self.one_type()?;
            let one = self.lists_of(one)?;
            is_known &= !one.empty();
            self.types.declare_named(th, &one);

            if self.t.token == ch(b'|')
                && self.lookahead() != ch(b':')
                && self.lookahead() != TK_ARROW
            {
                self.next();
                continue;
            }

            break;
        }

        if !is_known {
            th.clear();
        }

        if !th.contains_type(ValType::Null) && self.testnext(ch(b'?')) {
            self.types.emplace_type(th, ValType::Null);
        }

        Ok(())
    }

    /// One of the types between `|`; an unknown name gives no type.
    fn one_type(&mut self) -> Result<TypeHint> {
        let mut hint = TypeHint::default();
        let line = self.line_number();

        if self.testnext(ch(b'(')) {
            self.check_type_hint(&mut hint)?;
            self.check_match(ch(b')'), ch(b'('), line)?;
            return Ok(hint);
        }

        if let Some(choice) = self.choice() {
            self.types.declare(&mut hint, choice);
            return Ok(hint);
        }

        if self.t.token == ch(b'{') {
            let table = self.table_type()?;
            self.types.declare(&mut hint, table);
            return Ok(hint);
        }

        let name = self.str_checkname(N_RESERVED)?;

        match kind_named(self.str_bytes(name)) {
            Some(ValType::Func) => {
                let mut td = TypeDesc::new(ValType::Func);
                self.check_func_spec(&mut td)?;
                self.types.declare(&mut hint, td);
            }
            Some(kind) => self.types.emplace_type(&mut hint, kind),
            None => {
                if let Some(named) = self.named_types.get(&name) {
                    hint = self.types.get(*named).clone();
                } else if self.t.token == ch(b'.') {
                    self.type_elsewhere(name)?;
                }
            }
        }

        Ok(hint)
    }

    fn table_type(&mut self) -> Result<TypeDesc> {
        self.next();
        let mut td = TypeDesc::new(ValType::Table);
        td.set_nfields(0);

        while self.t.token != ch(b'}') {
            let name = self.str_checkname(N_RESERVED)?;
            self.checknext(ch(b':'))?;
            let mut field = TypeHint::default();
            self.check_type_hint(&mut field)?;

            if td.nfields() != TDN_LIMIT {
                let id = self.types.alloc(field);
                td.names.push(name);
                td.hints.push(id);
                td.set_nfields(td.nfields() + 1);
            }

            if !self.testnext(ch(b',')) {
                self.testnext(ch(b';'));
            }
        }

        self.checknext(ch(b'}'))?;

        Ok(td)
    }

    pub fn get_type_hint(&mut self) -> Result<TypeHint> {
        let mut th = TypeHint::default();

        if self.testnext(ch(b':')) {
            self.check_type_hint(&mut th)?;
        }

        Ok(th)
    }

    pub fn get_func_ret_hint(&mut self, hints: &mut [TypeHint; MAX_TYPED_RETURNS]) -> Result<i8> {
        if !self.testnext(ch(b':')) {
            return Ok(TDN_NOINFO);
        }

        let line = self.line_number();

        if self.testnext(ch(b'(')) {
            let mut i = 0usize;

            loop {
                if i < MAX_TYPED_RETURNS {
                    let mut hint = TypeHint::default();
                    self.check_type_hint(&mut hint)?;
                    hints[i] = hint;
                    i += 1;
                } else {
                    let mut scratch = TypeHint::default();
                    self.check_type_hint(&mut scratch)?;
                }

                if !self.testnext(ch(b',')) {
                    break;
                }
            }

            self.check_match(ch(b')'), ch(b'('), line)?;
            return Ok(i as i8);
        }

        if self.t.token != ch(b'?') {
            let name = self.str_checkname(N_RESERVED)?;

            if self.str_bytes(name) == b"void" {
                return Ok(0);
            }

            self.prev();
        }

        let mut hint = TypeHint::default();
        self.check_type_hint(&mut hint)?;
        hints[0] = hint;
        Ok(1)
    }

    fn check_func_spec(&mut self, td: &mut TypeDesc) -> Result<()> {
        if self.testnext(ch(b'(')) {
            td.nparam = 0;
            td.params.clear();

            if self.t.token != ch(b')') {
                loop {
                    if self.testnext(TK_DOTS) {
                        td.vararg = true;
                        break;
                    }

                    let mut pname = None;

                    if self.t.token != TK_EOS && self.lookahead() == ch(b':') {
                        pname = Some(self.str_checkname(0)?);
                        self.checknext(ch(b':'))?;
                    }

                    let mut hint = TypeHint::default();
                    self.check_type_hint(&mut hint)?;

                    if td.nparam != TDN_LIMIT {
                        let id = self.types.alloc(hint);
                        td.params.push(id);
                        td.pnames.push(pname);
                        td.nparam += 1;
                    }

                    if !self.testnext(ch(b',')) {
                        break;
                    }

                    if self.t.token == ch(b')') {
                        break;
                    }
                }
            }

            self.checknext(ch(b')'))?;
        }

        if self.t.token == ch(b':') {
            let mut hints: [TypeHint; MAX_TYPED_RETURNS] = Default::default();
            td.nret = self.get_func_ret_hint(&mut hints)?;

            for (i, hint) in hints.into_iter().enumerate().take(td.nret.max(0) as usize) {
                td.returns[i] = Some(self.types.alloc(hint));
            }
        }

        Ok(())
    }

    pub fn fieldsel(&mut self, v: &mut ExpDesc, prop: Option<&mut TypeHint>) -> Result<()> {
        let mut th = TypeHint::default();
        let wants = prop.is_some();

        if wants {
            self.exp_propagate(v, &mut th);
        }

        let record = self.declared_record(v);
        self.exp2anyregup(v)?;
        self.next();
        let mut key = self.codename(N_RESERVED)?;
        let mut declared = None;

        if let Some(record) = record.filter(|_| key.k == ExpKind::KStr) {
            declared = Some(self.record_field(record, key.strval())?);
        }

        if let Some(prop) = prop {
            prop.clear();

            if let Some(declared) = declared {
                *prop = self.types.get(declared).clone();
            }

            if let Some(desc) = th.descs.first()
                && desc.ty == ValType::Table
                && desc.nfields() != TDN_NOINFO
                && key.k == ExpKind::KStr
            {
                for i in 0..desc.nfields() as usize {
                    if key.strval() == desc.names[i] {
                        *prop = self.types.get(desc.hints[i]).clone();
                    }
                }
            }
        }

        self.indexed(v, &mut key)?;
        v.hint = declared;
        Ok(())
    }

    fn yindex(&mut self) -> Result<ExpDesc> {
        self.next();
        let mut v = ExpDesc::default();
        self.enclosed(|parser| parser.expr(&mut v, None, 0))?;
        self.exp2val(&mut v)?;
        self.checknext(ch(b']'))?;
        Ok(v)
    }

    fn recfield(&mut self, cc: &mut ConsControl, for_class: bool) -> Result<()> {
        let reg = self.fs_ref().freereg;
        let written = self.getpos();
        let mut name = None;

        let mut key = if self.t.token == TK_NAME {
            let mut id = self.str_checkname(N_RESERVED)?;

            if for_class {
                match self.str_bytes(id) {
                    b"public" => id = self.str_checkname(0)?,
                    b"protected" | b"private" => {
                        let private = self.str_bytes(id) == b"private";
                        let field = self.str_checkname(0)?;
                        let bytes = self.str_bytes(field).to_vec();
                        id = self.restricted_name(&bytes, private);
                    }
                    _ => {}
                }
            }

            name = Some(id);
            ExpDesc::string(id)
        } else {
            self.yindex()?
        };

        if for_class {
            self.get_type_hint()?;
        }

        cc.nh += 1;
        let mut tab = cc.t;

        if key.k == ExpKind::KStr && !cc.fields.insert(key.strval()) {
            self.warn_repeated_field(key.strval());
        }

        self.indexed(&mut tab, &mut key)?;
        let mut val = ExpDesc::default();

        if for_class {
            if self.testnext(ch(b'=')) {
                self.expr(&mut val, None, 0)?;
            } else {
                val = ExpDesc::new(ExpKind::Nil, 0);
            }
        } else {
            self.checknext(ch(b'='))?;
            let after = self.getpos();
            let is_short = name.is_some() && self.ends_field();

            if is_short {
                self.setpos(written);
            }

            match (name, cc.td.as_mut()) {
                (Some(name), Some(td)) if td.nfields() != TDN_LIMIT => {
                    let mut th = TypeHint::default();
                    self.expr_propagate(&mut val, &mut th)?;
                    let id = self.types.alloc(th);
                    let td = cc.td.as_mut().expect("table descriptor");
                    td.names.push(name);
                    td.hints.push(id);
                    td.set_nfields(td.nfields() + 1);
                }
                _ => self.expr(&mut val, None, 0)?,
            }

            if is_short {
                self.setpos(after);
            }
        }

        self.store_var(&tab, &mut val)?;
        self.fs().freereg = reg;
        Ok(())
    }

    /// Whether a field stops after its `=`, so that it takes the variable of the same name.
    fn ends_field(&self) -> bool {
        [ch(b','), ch(b';'), ch(b'}')].contains(&self.t.token)
    }

    fn prenamedfield(&mut self, cc: &mut ConsControl, name: &str) -> Result<()> {
        let reg = self.fs_ref().freereg;
        let id = self.intern(name.as_bytes());
        let mut key = ExpDesc::string(id);
        cc.nh += 1;
        self.next();
        self.checknext(ch(b'='))?;
        let mut tab = cc.t;

        if key.k == ExpKind::KStr && !cc.fields.insert(key.strval()) {
            self.warn_repeated_field(key.strval());
        }

        self.indexed(&mut tab, &mut key)?;
        let mut val = ExpDesc::default();
        self.expr(&mut val, None, 0)?;
        self.store_var(&tab, &mut val)?;
        self.fs().freereg = reg;
        Ok(())
    }

    pub fn close_list_field(&mut self, cc: &mut ConsControl) -> Result<()> {
        self.exp2nextreg(&mut cc.v)?;
        cc.v.k = ExpKind::Void;

        if cc.tostore >= cc.maxtostore {
            self.set_list(cc.t.reg(), cc.na, cc.tostore)?;
            cc.na += cc.tostore;
            cc.tostore = 0;
        }

        Ok(())
    }

    pub fn last_list_field(&mut self, cc: &mut ConsControl) -> Result<()> {
        if cc.tostore == 0 {
            return Ok(());
        }

        if cc.v.k.has_multret() {
            self.set_multret(&mut cc.v)?;
            self.set_list(cc.t.reg(), cc.na, LUA_MULTRET)?;
            cc.na -= 1;
        } else {
            if cc.v.k != ExpKind::Void {
                self.exp2nextreg(&mut cc.v)?;
            }

            self.set_list(cc.t.reg(), cc.na, cc.tostore)?;
        }

        cc.na += cc.tostore;
        Ok(())
    }

    fn listfield(&mut self, cc: &mut ConsControl) -> Result<()> {
        self.expr(&mut cc.v, None, 0)?;
        cc.tostore += 1;
        Ok(())
    }

    fn funcfield(&mut self, cc: &mut ConsControl, ismethod: i32) -> Result<()> {
        self.restricted_funcfield(cc, ismethod, None)
    }

    fn restricted_funcfield(
        &mut self,
        cc: &mut ConsControl,
        ismethod: i32,
        private: Option<bool>,
    ) -> Result<()> {
        let reg = self.fs_ref().freereg;
        cc.nh += 1;
        self.next();
        let mut key = self.codename(N_RESERVED_NON_VALUE | N_OVERRIDABLE)?;

        if let Some(private) = private {
            let bytes = self.str_bytes(key.strval()).to_vec();
            let id = self.restricted_name(&bytes, private);
            key = ExpDesc::string(id);
        }

        let mut ismethod = ismethod;

        if ismethod != 0 && self.str_bytes(key.strval()) == b"__construct" {
            ismethod += 1;
        }

        let mut tab = cc.t;
        self.indexed(&mut tab, &mut key)?;
        let mut val = ExpDesc::default();
        let line = self.line_number();
        self.body(&mut val, ismethod, line, None)?;
        self.store_var(&tab, &mut val)?;
        self.fs().freereg = reg;
        Ok(())
    }

    pub fn field(&mut self, cc: &mut ConsControl, for_class: bool) -> Result<()> {
        if self.t.is_reserved() && self.lookahead() == ch(b'=') {
            let name = reserved_name(self.t.token);
            return self.prenamedfield(cc, name);
        }

        match self.t.token {
            TK_NAME => {
                if self.lookahead() == TK_FUNCTION {
                    let word = self
                        .t
                        .str()
                        .map(|id| self.str_bytes(id).to_vec())
                        .unwrap_or_default();

                    if word == b"static" {
                        self.next();
                        return self.funcfield(cc, 0);
                    }

                    if for_class {
                        let access = match word.as_slice() {
                            b"public" => Some(None),
                            b"protected" => Some(Some(false)),
                            b"private" => Some(Some(true)),
                            _ => None,
                        };

                        if let Some(private) = access {
                            self.next();
                            return self.restricted_funcfield(cc, 1, private);
                        }
                    }
                }

                if !for_class && self.lookahead() != ch(b'=') {
                    self.listfield(cc)
                } else {
                    self.recfield(cc, for_class)
                }
            }
            t if t == ch(b'[') && self.lookahead() != TK_FOR => self.recfield(cc, for_class),
            TK_FUNCTION => {
                if self.lookahead() == ch(b'(') {
                    self.listfield(cc)
                } else {
                    self.funcfield(cc, 1)
                }
            }
            _ => {
                if for_class {
                    return Err(self.unexpected_symbol("expected a class member"));
                }

                self.listfield(cc)
            }
        }
    }

    pub fn constructor(&mut self, t: &mut ExpDesc, td: Option<&mut TypeDesc>) -> Result<()> {
        let line = self.line_number();
        let pc = self.code_vabc_k(OP_NEWTABLE, 0, 0, 0, 0)?;
        self.code(0)?;
        let freereg = i32::from(self.fs_ref().freereg);
        *t = ExpDesc::new(ExpKind::NonReloc, freereg);
        self.reserve_regs(1)?;

        let mut cc = ConsControl {
            v: ExpDesc::new(ExpKind::Void, 0),
            t: *t,
            td: td.as_ref().map(|_| {
                let mut desc = TypeDesc::new(ValType::Table);
                desc.set_nfields(0);
                desc
            }),
            fields: std::collections::HashSet::new(),
            nh: 0,
            na: 0,
            tostore: 0,
            maxtostore: 0,
        };

        self.checknext(ch(b'{'))?;
        let in_header = std::mem::take(&mut self.fs().in_header);
        cc.maxtostore = max_to_store(self.fs_ref().freereg);

        loop {
            if self.t.token == ch(b'}') {
                break;
            }

            if cc.v.k != ExpKind::Void {
                self.close_list_field(&mut cc)?;
            }

            self.field(&mut cc, false)?;

            if !(self.testnext(ch(b',')) || self.testnext(ch(b';'))) {
                break;
            }
        }

        self.check_match(ch(b'}'), ch(b'{'), line)?;
        self.fs().in_header = in_header;
        self.last_list_field(&mut cc)?;
        self.set_table_size(pc, t.reg(), cc.na, cc.nh);

        if let (Some(target), Some(built)) = (td, cc.td) {
            target.set_nfields(built.nfields());
            target.names = built.names;
            target.hints = built.hints;
        }

        Ok(())
    }

    fn setvararg(&mut self) -> Result<()> {
        self.fs().f.flag |= crate::proto::PF_VAHID;
        self.code_abc_k(OP_VARARGPREP, 0, 0, 0, 0)?;
        Ok(())
    }

    fn skip_over_simpleexp(&mut self, lambda: bool) {
        let mut parens = 0;
        let mut curlys = 0;

        while self.t.token != TK_EOS {
            self.skip_list();
            let token = self.t.token;

            if token == ch(b'(') {
                parens += 1;
            } else if token == ch(b')') {
                if !lambda && parens == 0 && curlys == 0 {
                    break;
                }

                parens -= 1;
            } else if token == ch(b'{') {
                curlys += 1;
            } else if token == ch(b'}') {
                curlys -= 1;
            } else if (token == ch(b',') || (lambda && token == ch(b'|')))
                && parens == 0
                && curlys == 0
            {
                break;
            }

            self.next();
        }
    }

    fn parlist(
        &mut self,
        mut promotions: Option<&mut Vec<(StrId, StrId)>>,
        fallbacks: &mut Vec<usize>,
        lambda: bool,
    ) -> Result<Vec<UnpackedParameter>> {
        let mut nparams = 0;
        let mut varargk = false;
        let mut unpacked = Vec::new();

        if self.t.token != ch(b')') && self.t.token != ch(b'|') {
            loop {
                let is_name = self.is_name_token(N_OVERRIDABLE)
                    || (self.t.is_non_compatible()
                        && self.try_disable_keyword()
                        && self.is_name_token(N_OVERRIDABLE));

                let is_unpacked = self.t.token == ch(b'{') || self.t.token == ch(b'[');

                if is_name || is_unpacked {
                    let mut parname = if is_unpacked {
                        let pairs = self.unpacked_names()?;
                        let parameter =
                            self.intern(format!("(parameter {})", nparams + 1).as_bytes());
                        unpacked.push(UnpackedParameter { parameter, pairs });
                        parameter
                    } else {
                        self.str_checkname(N_OVERRIDABLE)?
                    };

                    if let Some(promotions) = promotions.as_deref_mut() {
                        match self.str_bytes(parname) {
                            b"public" => {
                                parname = self.str_checkname(N_OVERRIDABLE)?;
                                promotions.push((parname, parname));
                            }
                            b"protected" | b"private" => {
                                let private = self.str_bytes(parname) == b"private";
                                parname = self.str_checkname(N_OVERRIDABLE)?;
                                let bytes = self.str_bytes(parname).to_vec();
                                let field = self.restricted_name(&bytes, private);
                                promotions.push((parname, field));
                            }
                            _ => {}
                        }
                    }

                    let parhint = self.get_type_hint()?;
                    let vidx = self.new_localvar(parname, Some(parhint.clone()));
                    let prop = self.local_vardesc(vidx).prop;
                    self.types.set(prop, parhint);

                    if self.testnext(ch(b'=')) {
                        if self.t.token == TK_NIL {
                            self.next();
                        } else {
                            fallbacks.push(self.getpos());
                            self.skip_over_simpleexp(lambda);
                        }

                        self.types.hints[prop].erase(ValType::Null);
                        self.types.hints[prop].erase(ValType::Nil);
                    } else {
                        fallbacks.push(0);
                    }

                    nparams += 1;
                } else if self.t.token == TK_DOTS {
                    varargk = true;
                    self.next();

                    if self.t.token == TK_NAME {
                        let name = self.str_checkname(0)?;
                        self.new_varkind(name, RDKVAVAR, None, false);
                    } else {
                        self.new_localvar_literal(b"(vararg table)");
                    }
                } else {
                    return Err(self.syntax_error("<name> or '...' expected"));
                }

                if varargk || !self.testnext(ch(b',')) {
                    break;
                }

                if self.t.token == ch(b')') {
                    break;
                }
            }
        }

        self.adjust_local_vars(nparams);
        let nactvar = self.fs_ref().nactvar;
        self.fs().f.numparams = nactvar as u8;

        if varargk {
            self.setvararg()?;
            self.adjust_local_vars(1);
        }

        let nactvar = i32::from(self.fs_ref().nactvar);
        self.reserve_regs(nactvar)?;
        Ok(unpacked)
    }

    fn default_arguments(&mut self, ismethod: i32, fallbacks: &[usize], flags: i32) -> Result<()> {
        let saved = self.getpos();
        let first = if ismethod != 0 { 1 } else { 0 };

        for (fallback_idx, &tidx) in (first..).zip(fallbacks) {
            if tidx != 0 {
                let name = self.local_vardesc(fallback_idx).name;
                let mut nilable = ExpDesc::default();
                self.singlevaraux_current(name, &mut nilable)?;
                self.setpos(tidx);
                self.infix(BinOpr::Ne, &mut nilable)?;
                let mut nilexp = ExpDesc::new(ExpKind::Nil, 0);
                let line = self.line_number();
                self.posfix(BinOpr::Ne, &mut nilable, &mut nilexp, line)?;
                let pc = nilable.pc();
                let mut fallback = ExpDesc::default();
                self.expr(&mut fallback, None, flags)?;
                self.set_one_ret(&mut fallback);
                self.singlevaraux_current(name, &mut nilable)?;
                self.store_var(&nilable, &mut fallback)?;
                self.patch_to_here(pc)?;
            }
        }

        self.setpos(saved);
        Ok(())
    }

    fn get_function_attribute(&mut self) -> Result<bool> {
        if self.testnext(ch(b'<')) {
            let name = self.str_checkname(0)?;
            self.checknext(ch(b'>'))?;

            if self.str_bytes(name) == b"nodiscard" {
                return Ok(true);
            }

            let text = self.text(name);
            return Err(self.name_error(name, &format!("unknown attribute '{text}'")));
        }

        Ok(false)
    }

    fn prop_func_desc(
        &mut self,
        nret: i8,
        retprop: &[TypeHint; MAX_TYPED_RETURNS],
        funcdesc: &mut TypeDesc,
    ) {
        funcdesc.ty = ValType::Func;
        let numparams = self.fs_ref().f.numparams;
        funcdesc.nparam = numparams as i8;
        funcdesc.nret = nret;
        funcdesc.vararg = self.fs_ref().f.is_vararg();

        for (i, hint) in retprop.iter().enumerate().take(nret.max(0) as usize) {
            funcdesc.returns[i] = Some(self.types.alloc(hint.clone()));
        }

        if funcdesc.nparam > 0 {
            let first = self.fs_ref().firstlocal as usize;
            funcdesc.params = (0..funcdesc.nparam as usize)
                .map(|i| self.actvar[first + i].hint)
                .collect();
            funcdesc.pnames = (0..funcdesc.nparam as usize)
                .map(|i| Some(self.actvar[first + i].name))
                .collect();
        }
    }

    pub fn open_child(&mut self, line: i32) -> usize {
        let index = self.add_prototype();

        let f = Proto {
            linedefined: line,
            ..Proto::default()
        };

        self.open_func(f);
        index
    }

    pub fn close_child(&mut self, index: usize, e: &mut ExpDesc) -> Result<()> {
        self.code_closure(e)?;
        let proto = self.close_func()?;
        self.fs().f.p[index] = proto;
        Ok(())
    }

    pub fn body(
        &mut self,
        e: &mut ExpDesc,
        ismethod: i32,
        line: i32,
        funcdesc: Option<&mut TypeDesc>,
    ) -> Result<()> {
        let index = self.open_child(line);
        self.checknext(ch(b'('))?;

        if ismethod != 0 {
            self.new_localvar_literal(b"self");
            self.adjust_local_vars(1);
        }

        let mut fallbacks = Vec::new();
        let mut promotions = Vec::new();
        let promoting = (ismethod == 2).then_some(&mut promotions);
        let unpacked = self.parlist(promoting, &mut fallbacks, false)?;

        if self.t.token != ch(b')') && ismethod != 2 && self.lookbehind_is_access_word() {
            return Err(self.error_here(
                "attempt to use constructor promotion outside of '__construct'",
                "this is invalid syntax.",
            ));
        }

        self.checknext(ch(b')'))?;
        self.default_arguments(ismethod, &fallbacks, 0)?;
        self.unpack_parameters(unpacked)?;

        for (parameter, field) in promotions {
            let mut tab = ExpDesc::default();
            let self_name = self.intern(b"self");
            self.singlevaraux_current(self_name, &mut tab)?;
            let mut key = ExpDesc::string(field);
            self.indexed(&mut tab, &mut key)?;
            let mut value = ExpDesc::default();
            self.singlevaraux_current(parameter, &mut value)?;
            self.store_var(&tab, &mut value)?;
        }

        let mut rethint: [TypeHint; MAX_TYPED_RETURNS] = Default::default();
        let hinted = self.get_func_ret_hint(&mut rethint)?;
        let nodiscard = self.get_function_attribute()?;

        let mut retprop = Prop {
            n: 0,
            ..Prop::default()
        };

        self.statlist(Some(&mut retprop))?;
        self.warn_return(hinted, &rethint, retprop.n, &retprop.h, line);

        if let Some(funcdesc) = funcdesc {
            self.prop_func_desc(retprop.n, &retprop.h, funcdesc);
            funcdesc.nodiscard = nodiscard;
        }

        let last = self.line_number();
        self.fs().f.lastlinedefined = last;
        self.check_match(TK_END, TK_FUNCTION, line)?;
        self.close_child(index, e)
    }

    fn lambdabody(
        &mut self,
        e: &mut ExpDesc,
        line: i32,
        funcdesc: Option<&mut TypeDesc>,
    ) -> Result<()> {
        let index = self.open_child(line);
        let mut fallbacks = Vec::new();
        let unpacked = self.parlist(None, &mut fallbacks, true)?;
        self.checknext(ch(b'|'))?;
        let mut rethint: [TypeHint; MAX_TYPED_RETURNS] = Default::default();
        let hinted = self.get_func_ret_hint(&mut rethint)?;
        let nodiscard = self.get_function_attribute()?;
        self.checknext(TK_ARROW)?;
        self.default_arguments(0, &fallbacks, E_NO_BOR)?;
        self.unpack_parameters(unpacked)?;

        let mut retprop = Prop {
            n: 0,
            ..Prop::default()
        };

        if self.testnext(TK_DO) {
            self.statlist(Some(&mut retprop))?;
            self.check_match(TK_END, TK_ARROW, line)?;
        } else {
            self.expr(e, Some(&mut retprop), 0)?;
            let reg = self.exp2anyreg(e)?;
            self.ret(reg, 1)?;
        }

        self.warn_return(hinted, &rethint, retprop.n, &retprop.h, line);

        if let Some(funcdesc) = funcdesc {
            self.prop_func_desc(retprop.n, &retprop.h, funcdesc);
            funcdesc.nodiscard = nodiscard;
        }

        let last = self.line_number();
        self.fs().f.lastlinedefined = last;
        self.close_child(index, e)
    }

    pub fn expr_propagate(&mut self, v: &mut ExpDesc, t: &mut TypeHint) -> Result<()> {
        let mut tmp = Prop::default();
        self.expr(v, Some(&mut tmp), 0)?;
        *t = tmp.h[0].clone();
        self.exp_propagate(v, t);
        Ok(())
    }

    pub fn explist(&mut self, v: &mut ExpDesc, prop: Option<&mut Prop>) -> Result<i32> {
        let mut n = 1;

        match prop {
            Some(prop) => {
                let saved_n = prop.n;
                self.expr(v, Some(prop), 0)?;
                prop.n = saved_n;
                let mut first = prop.h[0].clone();
                self.exp_propagate(v, &mut first);
                prop.h[0] = first;
                let mut tmp = Prop::default();

                while self.testnext(ch(b',')) {
                    self.exp2nextreg(v)?;
                    self.expr(v, Some(&mut tmp), 0)?;

                    if (n as usize) < MAX_TYPED_RETURNS {
                        let mut hint = tmp.h[0].clone();
                        self.exp_propagate(v, &mut hint);
                        prop.h[n as usize] = hint;
                        tmp.h[0].clear();
                    }

                    n += 1;
                }
            }
            None => {
                self.expr(v, None, 0)?;
                let mut tmp = Prop::default();

                while self.testnext(ch(b',')) {
                    self.exp2nextreg(v)?;
                    self.expr(v, Some(&mut tmp), 0)?;
                    n += 1;
                }
            }
        }

        Ok(n)
    }

    fn is_named_arg(&self) -> bool {
        self.t.token != TK_EOS && self.lookahead() == ch(b'=')
    }

    pub fn funcargs(&mut self, f: &mut ExpDesc) -> Result<()> {
        self.funcargs_with(f, None)
    }

    fn skip_over_simpleexp_within_parenlist(&mut self) {
        let mut parens = 0;
        let mut curlys = 0;

        while self.t.token != TK_EOS {
            self.skip_list();
            let token = self.t.token;

            if token == ch(b'(') {
                parens += 1;
            } else if token == ch(b')') {
                if parens == 0 && curlys == 0 {
                    break;
                }

                parens -= 1;
            } else if token == ch(b'{') {
                curlys += 1;
            } else if token == ch(b'}') {
                curlys -= 1;
            } else if token == ch(b',') && parens == 0 && curlys == 0 {
                break;
            }

            self.next();
        }
    }

    fn named_arguments(
        &mut self,
        args: &mut ExpDesc,
        funcdesc: Option<&TypeDesc>,
        positional: usize,
        arguments: &mut Vec<TypeHint>,
    ) -> Result<()> {
        let Some(funcdesc) = funcdesc else {
            return Err(self.syntax_error(
                "can't use named arguments here because the function was not found at parse-time",
            ));
        };

        let slots = (funcdesc.nparam.max(0) as usize).saturating_sub(positional);
        let mut positions = vec![None; slots];

        loop {
            let name = self.str_checkname(0)?;

            let Some(index) = funcdesc
                .pnames
                .iter()
                .take(funcdesc.nparam.max(0) as usize)
                .position(|pname| *pname == Some(name))
            else {
                let message = format!(
                    "function does not have a '{}' parameter",
                    String::from_utf8_lossy(self.str_bytes(name))
                );
                return Err(self.error_on_line(&message, "unknown parameter", self.line_number()));
            };

            if positional > index {
                let message = format!(
                    "'{}' parameter was already assigned to positionally",
                    String::from_utf8_lossy(self.str_bytes(name))
                );
                return Err(self.error_on_line(
                    &message,
                    "double-assignment of parameter",
                    self.line_number(),
                ));
            }

            self.checknext(ch(b'='))?;
            positions[index - positional] = Some(self.getpos());
            self.skip_over_simpleexp_within_parenlist();

            if !self.testnext(ch(b',')) || self.t.token == ch(b')') {
                break;
            }
        }

        let resume = self.getpos();

        for (index, position) in positions.into_iter().enumerate() {
            if index != 0 {
                self.exp2nextreg(args)?;
            }

            match position {
                Some(position) => {
                    self.setpos(position);
                    let mut th = TypeHint::default();
                    self.expr_propagate(args, &mut th)?;
                    arguments.push(th);
                }
                None => {
                    let mut missing = TypeHint::default();
                    self.types.emplace_type(&mut missing, ValType::Null);
                    arguments.push(missing);
                    *args = ExpDesc::new(ExpKind::Nil, 0);
                }
            }
        }

        self.setpos(resume);
        Ok(())
    }

    fn funcargs_with(&mut self, f: &mut ExpDesc, funcdesc: Option<TypeDesc>) -> Result<()> {
        let mut args = ExpDesc::default();
        let line = self.line_number();
        let mut arguments = Vec::new();

        match self.t.token {
            t if t == ch(b'(') => {
                let in_header = std::mem::take(&mut self.fs().in_header);
                self.next();

                if self.t.token == ch(b')') {
                    args.k = ExpKind::Void;
                } else {
                    let mut positional = 0;

                    if !self.is_named_arg() {
                        positional += 1;
                        let mut th = TypeHint::default();
                        self.expr_propagate(&mut args, &mut th)?;
                        arguments.push(th);

                        while self.testnext(ch(b',')) {
                            if self.t.token == ch(b')') {
                                break;
                            }

                            self.exp2nextreg(&mut args)?;

                            if self.is_named_arg() {
                                break;
                            }

                            let mut th = TypeHint::default();
                            self.expr_propagate(&mut args, &mut th)?;
                            arguments.push(th);
                            positional += 1;
                        }
                    }

                    if self.t.token != ch(b')') {
                        if !self.is_named_arg() {
                            self.check_match(ch(b')'), ch(b'('), line)?;
                        }

                        self.named_arguments(
                            &mut args,
                            funcdesc.as_ref(),
                            positional,
                            &mut arguments,
                        )?;
                    }
                }

                self.check_match(ch(b')'), ch(b'('), line)?;
                self.fs().in_header = in_header;

                if self.is_trailing_block() {
                    self.trailing_block(&mut args)?;
                    let mut hint = TypeHint::default();
                    self.types.emplace_type(&mut hint, ValType::Func);
                    arguments.push(hint);
                } else if args.k.has_multret() {
                    self.set_multret(&mut args)?;
                }
            }
            t if t == ch(b'{') => {
                let mut td = TypeDesc::new(ValType::Table);
                self.constructor(&mut args, Some(&mut td))?;
                let mut hint = TypeHint::default();
                self.types.emplace(&mut hint, td);
                arguments.push(hint);
            }
            TK_STRING => {
                let id = self.t.str().unwrap_or(StrId(0));
                args = ExpDesc::string(id);
                let mut hint = TypeHint::default();
                self.types.emplace_type(&mut hint, ValType::Str);
                hint.literal = Some(id);
                arguments.push(hint);
                self.next();
            }
            _ => return Err(self.syntax_error("function arguments expected")),
        }

        self.nodiscard = funcdesc.as_ref().is_some_and(|desc| desc.nodiscard);

        if let Some(funcdesc) = &funcdesc {
            self.warn_arguments(funcdesc, &arguments, line);
        }

        let base = f.reg();

        let nparams = if args.k.has_multret() {
            LUA_MULTRET
        } else {
            if args.k != ExpKind::Void {
                self.exp2nextreg(&mut args)?;
            }

            i32::from(self.fs_ref().freereg) - (base + 1)
        };

        let pc = self.code_abc_k(OP_CALL, base, nparams + 1, 2, 0)?;
        *f = ExpDesc::new(ExpKind::Call, pc);
        self.fix_line(line);
        self.fs().freereg = (base + 1) as u8;
        Ok(())
    }

    pub fn method_call_funcargs(&mut self, v: &mut ExpDesc) -> Result<()> {
        if !self.testnext(ch(b'?')) {
            return self.funcargs(v);
        }

        let jf = self.jump_if_missing(v)?;
        self.funcargs(v)?;
        self.finish_safe_call(v, jf)
    }

    /// Jumps past the rest of a chain when the value in the register of `v` is nil or false.
    fn jump_if_missing(&mut self, v: &ExpDesc) -> Result<i32> {
        self.code_abc_k(OP_TEST, v.reg(), NO_REG, 0, 0)?;
        self.jump()
    }

    /// Lets the jumps in `missing` give nil in place of each result of the call `v`.
    fn finish_safe_call(&mut self, v: &mut ExpDesc, missing: i32) -> Result<()> {
        let pc = v.pc();
        self.exp2nextreg(v)?;
        v.k = ExpKind::SafeCall;
        v.set_pc(pc);
        let jt = self.jump()?;
        self.patch_to_here(missing)?;
        self.k_nil(v.reg() + 1, 1)?;
        self.patch_to_here(jt)
    }

    /// Reads the arguments of a method, and returns the jumps for when the rest of the chain has to
    /// be skipped because there is no such method.
    fn chained_method_call(&mut self, v: &mut ExpDesc, flags: i32) -> Result<i32> {
        if self.t.token != ch(b'?') {
            self.funcargs(v)?;
            return Ok(NO_JUMP);
        }

        self.next();
        let jf = self.jump_if_missing(v)?;
        self.funcargs(v)?;

        if self.continues_chain(flags) {
            return Ok(jf);
        }

        self.finish_safe_call(v, jf)?;
        Ok(NO_JUMP)
    }

    /// Whether what follows still belongs to a chain, so that a missing value skips it too. Another
    /// `?.` checks the value again and needs no skipping.
    fn continues_chain(&self, flags: i32) -> bool {
        match self.t.token {
            TK_NE => flags & E_TARGET != 0,
            TK_STRING => flags & E_NO_CALL == 0,
            token => match u8::try_from(token) {
                Ok(b'.' | b'[') => true,
                Ok(b'=') => flags & E_TARGET != 0,
                Ok(b':') => flags & (E_NO_METHOD_CALL | E_NO_CONSUME_COLON) == 0,
                Ok(b'{') => flags & E_NO_CALL == 0,
                Ok(b'(') => flags & (E_NO_CALL | E_PIPERHS) == 0,
                _ => false,
            },
        }
    }

    /// Ends a chain in which `missing` jumps over everything after a missing value.
    fn finish_chain(&mut self, v: &mut ExpDesc, missing: i32, flags: i32) -> Result<()> {
        if missing == NO_JUMP {
            return Ok(());
        }

        if (v.k.is_indexed() || self.appended.is_some())
            && self.is_assignment()
            && flags & E_TARGET != 0
        {
            self.skipped_assignment = missing;
            return Ok(());
        }

        match v.k {
            ExpKind::Call => {
                self.finish_safe_call(v, missing)?;
                v.k = ExpKind::ChainCall;
                Ok(())
            }
            ExpKind::SafeCall => self.patch_list(missing, v.pc() + SAFE_CALL_NIL),
            _ => {
                self.exp2nextreg(v)?;
                self.patch_to_here(missing)
            }
        }
    }

    fn is_assignment(&self) -> bool {
        self.t.token == ch(b'=') || self.t.token == TK_NE
    }

    /// Reads one step such as `?.name`, and returns the jumps for when the rest of the chain has to
    /// be skipped because the value before it is missing.
    fn safe_navigation(&mut self, v: &mut ExpDesc, flags: i32) -> Result<i32> {
        self.exp2nextreg(v)?;
        let is_method_call = self.t.token == ch(b':');
        let old_free = self.fs_ref().freereg;
        let vreg = v.reg();
        let mut jf = self.jump_if_missing(v)?;

        match self.t.token {
            t if t == ch(b'[') => {
                self.next();
                let mut key = ExpDesc::default();
                self.enclosed(|parser| parser.expr(&mut key, None, 0))?;
                self.checknext(ch(b']'))?;
                self.indexed(v, &mut key)?;
            }
            t if t == ch(b'.') => {
                self.next();
                let mut key = self.codename(0)?;
                self.indexed(v, &mut key)?;
            }
            t if t == ch(b':') => {
                self.next();
                let mut key = self.codename(N_RESERVED)?;
                self.k_self(v, &mut key)?;
                let missing = self.chained_method_call(v, flags)?;
                self.concat_jumps(&mut jf, missing)?;
            }
            _ => return Err(self.syntax_error("unexpected symbol")),
        }

        if self.continues_chain(flags) {
            return Ok(jf);
        }

        self.exp2nextreg(v)?;
        self.fs().freereg = old_free;

        if v.reg() != vreg {
            self.code_abc_k(OP_MOVE, vreg, v.reg(), 0, 0)?;
            v.set_reg(vreg);
        }

        let mut jt = NO_JUMP;

        if is_method_call {
            jt = self.jump()?;
        }

        self.patch_to_here(jf)?;

        if is_method_call {
            v.k = ExpKind::SafeCall;
            self.k_nil(v.reg() + 1, 1)?;
            self.patch_to_here(jt)?;
        }

        Ok(NO_JUMP)
    }

    fn is_walrus_assign(&mut self) -> bool {
        if self.t.token == TK_WALRUS {
            return true;
        }

        if self.t.token == ch(b',') {
            let tidx = self.getpos();

            while self.t.token == ch(b',') {
                self.next();

                if !self.is_name_token(N_OVERRIDABLE) {
                    break;
                }

                self.next();

                if self.t.token == TK_WALRUS {
                    self.setpos(tidx);
                    return true;
                }
            }

            self.setpos(tidx);
        }

        false
    }

    pub fn primaryexp(&mut self, v: &mut ExpDesc, flags: i32) -> Result<()> {
        if self.is_name_token(N_OVERRIDABLE) {
            let is_overridable = self.t.is_overridable();
            let varname = self.str_checkname(N_OVERRIDABLE)?;

            if self.is_walrus_assign() {
                if flags & E_OR_KILLED_WALRUS != 0 {
                    return Err(self.error_on_line(
                        "':=' is not allowed in this context",
                        WALRUS_AFTER_OR,
                        self.line_number(),
                    ));
                }

                if flags & E_WALRUS == 0 || i32::from(self.fs_ref().freereg) != self.nvarstack() {
                    return Err(self.error_here(
                        "':=' is only allowed in 'if' and 'while' statements",
                        "unexpected ':='",
                    ));
                }

                self.new_localvar(varname, None);
                let mut nvars = 1;

                while self.t.token == ch(b',') {
                    self.next();
                    let name = self.str_checkname(N_OVERRIDABLE)?;
                    self.new_localvar(name, None);
                    nvars += 1;
                }

                self.next();
                self.expr(v, None, 0)?;
                self.adjust_assign(nvars, 1, v)?;
                self.adjust_local_vars(nvars);

                if v.k == ExpKind::Call || v.k.is_skippable_call() {
                    v.k = ExpKind::NonReloc;
                    let instruction = self.fs_ref().f.code[v.pc() as usize];
                    v.set_reg(arg_a(instruction));
                }

                self.used_walrus = true;
            } else if self.reads_type(varname)? {
                return self.type_reader(v, varname);
            } else if self.names_record(varname)? {
                return self.record_constructor(v, varname);
            } else {
                self.build_var(varname, v, is_overridable)?;
            }

            if !self.classes.is_empty() && self.str_bytes(varname) == b"self" {
                return self.selfexp(v);
            }

            if v.k == ExpKind::Enum {
                self.enumexp(v, varname)?;
            }

            if is_overridable && v.k == ExpKind::Global {
                self.prev();
            } else {
                return Ok(());
            }
        }

        match self.t.token {
            t if t == ch(b'(') => {
                let opening = self.t;
                self.next();
                self.enclosed(|parser| {
                    parser.expr(v, None, flags & (E_WALRUS | E_OR_KILLED_WALRUS))
                })?;
                self.close_bracket(opening)?;
                v.hint = None;
                self.discharge_vars(v)
            }
            t if t == ch(b'$') => {
                self.next();
                self.const_expr(v)
            }
            TK_PARENT | TK_PPARENT => {
                self.next();
                self.parentexp(v)
            }
            TK_TOTEXT => {
                self.next();
                let tostring = self.intern(b"tostring");
                self.build_global(tostring, v)
            }
            TK_STRING => {
                let id = self.t.str().unwrap_or(StrId(0));
                *v = ExpDesc::string(id);
                self.next();
                let line = self.line_number();
                self.expsuffix(v, line, flags, None)
            }
            t if t == ch(b'{') => Err(self.error_on_line(
                "unexpected symbol near '{'",
                "if you meant to begin this statement with a table, wrap it in parentheses.",
                self.line_number(),
            )),
            _ => Err(self.unexpected_symbol("unexpected symbol.")),
        }
    }

    pub fn prefix_plusplus_aux(&mut self, v: &mut ExpDesc) -> Result<()> {
        let line = self.line_number();
        let mut e = *v;
        let mut one = ExpDesc::new(ExpKind::KInt, 0);
        one.set_ival(1);

        if v.k != ExpKind::Local {
            let regs = i32::from(self.fs_ref().freereg) - self.nvarstack();
            self.discharge_vars(&mut e)?;
            self.reserve_regs(regs)?;
            self.infix(BinOpr::Add, &mut e)?;
            self.posfix(BinOpr::Add, &mut e, &mut one, line)?;
            self.exp2nextreg(&mut e)?;
        } else {
            self.infix(BinOpr::Add, &mut e)?;
            self.posfix(BinOpr::Add, &mut e, &mut one, line)?;
        }

        self.set_one_ret(&mut e);
        self.store_var(v, &mut e)
    }

    fn prefix_plusplus(&mut self, v: &mut ExpDesc, flags: i32) -> Result<()> {
        let tidx = self.tidx;
        self.primaryexp(v, flags)?;
        let line = self.line_number();
        let index = self.open_child(line);
        self.prev();
        self.primaryexp(v, flags)?;

        while self.t.token == ch(b'.') {
            self.fieldsel(v, None)?;
        }

        self.prefix_plusplus_aux(v)?;
        self.setpos(tidx);
        self.primaryexp(v, flags)?;

        while self.t.token == ch(b'.') {
            self.fieldsel(v, None)?;
        }

        let reg = self.exp2anyreg(v)?;
        self.ret(reg, 1)?;
        let last = self.line_number();
        self.fs().f.lastlinedefined = last;
        self.close_child(index, v)?;
        let base = v.reg();
        let pc = self.code_abc_k(OP_CALL, base, 1, 2, 0)?;
        *v = ExpDesc::new(ExpKind::Call, pc);
        self.fs().freereg = (base + 1) as u8;
        Ok(())
    }

    fn is_postfix_plusplus(&mut self) -> bool {
        let tidx = self.getpos();
        let mut result = false;

        if self.is_name_token(N_OVERRIDABLE) {
            self.next();

            while self.t.token == ch(b'.') {
                self.next();

                if !self.is_name_token(N_OVERRIDABLE) {
                    break;
                }

                self.next();
            }

            result = self.t.token == TK_PLUSPLUS;
        }

        self.setpos(tidx);
        result
    }

    fn postfix_plusplus(&mut self, v: &mut ExpDesc, line: i32, flags: i32) -> Result<()> {
        let index = self.open_child(line);
        let name = self.intern(b"(postfix ++ return)");
        let vidx = self.new_localvar(name, None);
        self.primaryexp(v, flags)?;

        while self.t.token == ch(b'.') {
            self.fieldsel(v, None)?;
        }

        self.check(TK_PLUSPLUS)?;
        self.next();
        let mut copy = *v;
        self.exp2nextreg(v)?;
        self.adjust_local_vars(1);
        self.prefix_plusplus_aux(&mut copy)?;
        let mut ret = ExpDesc::default();
        let fsi = self.fs.len() - 1;
        self.init_var(fsi, &mut ret, vidx);
        let reg = self.exp2anyreg(&mut ret)?;
        self.ret(reg, 1)?;
        let last = self.line_number();
        self.fs().f.lastlinedefined = last;
        self.close_child(index, v)?;
        let base = v.reg();
        let pc = self.code_abc_k(OP_CALL, base, 1, 2, 0)?;
        *v = ExpDesc::new(ExpKind::Call, pc);
        self.fs().freereg = (base + 1) as u8;
        Ok(())
    }

    pub fn suffixedexp(
        &mut self,
        v: &mut ExpDesc,
        flags: i32,
        mut prop: Option<&mut Prop>,
    ) -> Result<()> {
        let line = self.line_number();

        if self.is_postfix_plusplus() {
            return self.postfix_plusplus(v, line, flags);
        }

        self.primaryexp(v, flags)?;

        if let Some(prop) = prop.as_deref_mut()
            && v.k == ExpKind::IndexUp
            && let Some(Constant::Str(key)) = self.fs_ref().f.k.get(v.ind_idx() as usize).copied()
        {
            let global = self.global_prop(key);
            let global = self.types.get(global).clone();
            self.types.merge(&mut prop.h[0], &global);
        }

        if let Some(prop) = prop.as_deref_mut()
            && let Some(hint) = v.hint
        {
            prop.h[0] = self.types.get(hint).clone();
        }

        self.expsuffix(v, line, flags, prop)
    }

    /// The variable outside this function that its upvalue `index` captures.
    pub fn captured_variable(&self, index: usize) -> Option<&Vardesc> {
        let mut fsi = self.fs.len() - 1;
        let mut uv = self.fs[fsi].f.upvalues[index];

        while fsi > 0 {
            let idx = i32::from(uv.idx);
            fsi -= 1;

            if uv.instack {
                return (0..i32::from(self.fs[fsi].nactvar))
                    .map(|index| self.local_vardesc_in(fsi, index))
                    .find(|variable| variable.in_reg() && i32::from(variable.ridx) == idx);
            }

            uv = self.fs[fsi].f.upvalues[idx as usize];
        }

        None
    }

    fn funcdesc_for(&self, v: &ExpDesc) -> Option<TypeDesc> {
        let from_hint = |hint: &TypeHint| match hint.descs.as_slice() {
            [only] if only.ty == ValType::Func => Some(only.clone()),
            _ => None,
        };

        match v.k {
            ExpKind::Local => from_hint(self.types.get(self.local_vardesc(v.var_vidx()).prop)),
            ExpKind::Upval => from_hint(
                self.types
                    .get(self.captured_variable(v.info() as usize)?.prop),
            ),
            ExpKind::IndexUp => {
                let Some(Constant::Str(key)) = self.fs_ref().f.k.get(v.ind_idx() as usize).copied()
                else {
                    return None;
                };

                let id = self.global_props.get(&key)?;
                from_hint(self.types.get(*id))
            }
            _ => None,
        }
    }

    /// Notes the type of what a call such as `Reply(answer)` gives.
    fn give_type(&self, v: &mut ExpDesc, read: Option<HintId>, prop: Option<&mut Prop>) {
        let Some(read) = read else {
            return;
        };

        v.hint = Some(read);

        if let Some(prop) = prop {
            prop.n = TDN_NOINFO;
            prop.h[0] = self.types.get(read).clone();
        }
    }

    fn forget_type(v: &mut ExpDesc, prop: Option<&mut Prop>) {
        v.hint = None;

        if let Some(prop) = prop {
            prop.h[0].clear();
        }
    }

    pub fn expsuffix(
        &mut self,
        v: &mut ExpDesc,
        line: i32,
        flags: i32,
        prop: Option<&mut Prop>,
    ) -> Result<()> {
        let missing = self.suffixes(v, line, flags, prop)?;
        self.finish_chain(v, missing, flags)
    }

    /// Reads what follows a value, and returns the jumps of the missing values in the chain that it
    /// ends with.
    fn suffixes(
        &mut self,
        v: &mut ExpDesc,
        line: i32,
        flags: i32,
        mut prop: Option<&mut Prop>,
    ) -> Result<i32> {
        let mut missing = NO_JUMP;

        loop {
            match self.t.token {
                t if t == ch(b'?') => {
                    let next = self.lookahead();

                    if next != ch(b'[') && next != ch(b'.') && next != ch(b':') {
                        return Ok(missing);
                    }

                    self.next();

                    if missing != NO_JUMP {
                        self.exp2nextreg(v)?;
                        self.patch_to_here(missing)?;
                    }

                    missing = self.safe_navigation(v, flags)?;
                    Self::forget_type(v, prop.as_deref_mut());
                }
                t if t == ch(b'.') => {
                    let hint = prop.as_deref_mut().map(|prop| &mut prop.h[0]);
                    self.fieldsel(v, hint)?;
                }
                t if t == ch(b'[') && flags & E_TARGET != 0 && self.lookahead() == ch(b']') => {
                    self.next();
                    self.next();
                    self.appended = Some(self.exp2anyreg(v)?);
                    return Ok(missing);
                }
                t if t == ch(b'[') => {
                    let item = self.item_hint(v);
                    self.exp2anyregup(v)?;
                    let mut key = self.yindex()?;
                    let item = item.filter(|_| key.k != ExpKind::KStr);
                    self.indexed(v, &mut key)?;
                    Self::forget_type(v, prop.as_deref_mut());
                    v.hint = item;
                }
                t if t == ch(b':') => {
                    if flags & (E_NO_METHOD_CALL | E_NO_CONSUME_COLON) != 0 {
                        return Ok(missing);
                    }

                    self.next();
                    let mut key = self.codename(N_RESERVED)?;
                    self.k_self(v, &mut key)?;
                    let absent = self.chained_method_call(v, flags)?;
                    self.concat_jumps(&mut missing, absent)?;
                    Self::forget_type(v, prop.as_deref_mut());
                }
                t if t == ch(b'(') || t == TK_STRING || t == ch(b'{') => {
                    if flags & E_NO_CALL != 0 {
                        return Ok(missing);
                    }

                    if flags & E_PIPERHS != 0 && t == ch(b'(') {
                        return Ok(missing);
                    }

                    let funcdesc = self.funcdesc_for(v);
                    let read = self.read_type.take();
                    Self::forget_type(v, prop.as_deref_mut());

                    if let Some(funcdesc) = &funcdesc
                        && let Some(prop) = prop.as_deref_mut()
                        && funcdesc.nret != TDN_NOINFO
                    {
                        prop.n = funcdesc.nret;

                        for i in 0..funcdesc.nret.max(0) as usize {
                            if let Some(id) = funcdesc.returns[i] {
                                prop.h[i] = self.types.get(id).clone();
                            }
                        }
                    }

                    self.exp2nextreg(v)?;
                    self.funcargs_with(v, funcdesc)?;
                    self.give_type(v, read, prop.as_deref_mut());
                }
                TK_PIPE => {
                    if flags & (E_NO_CALL | E_PIPERHS) != 0 {
                        return Ok(missing);
                    }

                    self.finish_chain(v, missing, flags)?;
                    missing = NO_JUMP;
                    self.next();
                    let mut nparams = 1;

                    if flags & (E_NO_METHOD_CALL | E_NO_CONSUME_COLON) == 0
                        && self.t.token != TK_EOS
                        && self.lookahead() == ch(b':')
                    {
                        let mut arg1 = *v;
                        let held = arg1.has_jumps() || !Self::needs_no_register(&arg1);

                        if held {
                            self.exp2nextreg(&mut arg1)?;
                        }

                        self.primaryexp(v, 0)?;
                        self.checknext(ch(b':'))?;
                        let mut key = self.codename(0)?;
                        self.k_self(v, &mut key)?;
                        self.reserve_regs(1)?;

                        if held {
                            let base = arg1.reg();
                            self.move_behind_method(base)?;
                            v.set_info(base);
                        } else {
                            self.exp2reg(&mut arg1, v.reg() + 2)?;
                        }

                        nparams += 1;
                    } else {
                        self.exp2nextreg(v)?;
                        let mut func = ExpDesc::default();
                        self.simpleexp(&mut func, flags | E_PIPERHS, None)?;
                        self.prep_call_first_arg(v, &mut func)?;
                    }

                    let base = v.reg();

                    if self.testnext(ch(b'|')) {
                        loop {
                            let mut arg = ExpDesc::default();
                            self.expr(&mut arg, None, E_NO_BOR)?;
                            self.exp2nextreg(&mut arg)?;
                            nparams += 1;

                            if !self.testnext(ch(b',')) {
                                break;
                            }
                        }

                        self.checknext(ch(b'|'))?;
                    }

                    let pc = self.code_abc_k(OP_CALL, base, nparams + 1, 2, 0)?;
                    *v = ExpDesc::new(ExpKind::Call, pc);
                    self.fix_line(line);
                    self.fs().freereg = (base + 1) as u8;

                    if self.t.token == ch(b'(')
                        || self.t.token == TK_STRING
                        || self.t.token == ch(b'{')
                    {
                        return Ok(missing);
                    }
                }
                _ => return Ok(missing),
            }
        }
    }

    fn needs_no_register(value: &ExpDesc) -> bool {
        value.k.is_const()
            || matches!(
                value.k,
                ExpKind::K | ExpKind::KStr | ExpKind::Local | ExpKind::Upval | ExpKind::Const
            )
    }

    /// Turns `value, method, object` at `base` into `method, object, value`.
    fn move_behind_method(&mut self, base: i32) -> Result<()> {
        for (to, from) in [(3, 0), (0, 1), (1, 2), (2, 3)] {
            self.code_abc_k(OP_MOVE, base + to, base + from, 0, 0)?;
        }

        self.fs().freereg = (base + 3) as u8;
        Ok(())
    }

    fn ifexpr(&mut self, v: &mut ExpDesc) -> Result<()> {
        let mut escape = NO_JUMP;
        self.next();
        let condition = self.cond(false)?;
        self.checknext(TK_THEN)?;
        self.expr(v, None, 0)?;
        let reg = self.exp2anyreg(v)?;
        let jump = self.jump()?;
        self.concat_jumps(&mut escape, jump)?;
        self.patch_to_here(condition)?;
        self.checknext(TK_ELSE)?;
        self.expr(v, None, 0)?;
        self.checknext(TK_END)?;
        self.exp2reg(v, reg)?;
        self.patch_to_here(escape)
    }

    fn casecond(&mut self, ctrl: &ExpDesc, tk: i32) -> Result<Vec<i32>> {
        let mut jumps = Vec::new();
        let case_line = self.line_number();

        let flags = if tk == ch(b':') {
            E_NO_CONSUME_COLON
        } else {
            0
        };

        loop {
            let mut e = *ctrl;
            self.infix(BinOpr::Eq, &mut e)?;
            let mut cmpval = ExpDesc::default();
            self.expr(&mut cmpval, None, flags)?;
            self.posfix(BinOpr::Eq, &mut e, &mut cmpval, case_line)?;
            jumps.push(e.pc());

            if !self.testnext(ch(b',')) {
                break;
            }
        }

        self.checknext(tk)?;
        Ok(jumps)
    }

    fn skip_until(&mut self, token: i32) {
        let mut parens = 0;
        let mut curlys = 0;

        while self.t.token != TK_EOS {
            let current = self.t.token;

            if current == ch(b'(') {
                parens += 1;
            } else if current == ch(b')') {
                parens -= 1;
            } else if current == ch(b'{') {
                curlys += 1;
            } else if current == ch(b'}') {
                curlys -= 1;
            } else if current == token && parens == 0 && curlys == 0 {
                break;
            }

            self.next();
        }
    }

    pub fn lbreak(&mut self, backwards: i64) -> Result<()> {
        match self.search_loop(BlockType::Break, backwards) {
            Some(id) => {
                self.new_goto_entry(LabelName::Block(id))?;
                Ok(())
            }
            None => Err(self.lost_jump(
                "break",
                BlockType::Break,
                "'break' can only be used inside a loop or a 'switch'.",
            )),
        }
    }

    fn switch_case_body(&mut self, tk: i32, target: Option<i32>) -> Result<()> {
        if tk == TK_ARROW {
            let reg = target.unwrap_or(0);
            let mut cv = ExpDesc::default();
            self.expr(&mut cv, None, 0)?;
            self.exp2reg(&mut cv, reg)?;
            return self.lbreak(1);
        }

        let token = self.t.token;

        if token == TK_CASE || token == TK_DEFAULT || token == TK_END {
            return Ok(());
        }

        if token == TK_FALLTHROUGH {
            self.next();
            return Ok(());
        }

        loop {
            self.statement(None)?;
            let token = self.t.token;

            if token == TK_CASE || token == TK_DEFAULT || token == TK_END || token == TK_FALLTHROUGH
            {
                break;
            }
        }

        let laststat = self.laststat;

        if !(self.t.token == TK_CASE
            && laststat != TK_BREAK
            && laststat != TK_RETURN
            && laststat != TK_GOTO)
        {
            self.testnext(TK_FALLTHROUGH);
        }

        Ok(())
    }

    pub fn switch_impl(&mut self, tk: i32, target: Option<i32>) -> Result<()> {
        let line = self.line_number();
        let switch_token = self.t.token;
        self.next();
        self.switch_depth += 1;
        let freereg = self.fs_ref().freereg;

        if tk == TK_ARROW {
            let level = self.nvarstack() as u8;
            self.fs().freereg = level;
        }

        self.enter_block(BlockType::Break);
        self.fs().freereg = freereg;
        let mut prevpinnedreg = -1;
        let mut ctrl = ExpDesc::default();
        self.header(|parser| parser.expr(&mut ctrl, None, 0))?;
        self.checknext(TK_DO)?;
        let has_register = matches!(ctrl.k, ExpKind::NonReloc | ExpKind::Local);

        if !has_register || ctrl.t != ctrl.f {
            self.exp2nextreg(&mut ctrl)?;

            if tk == TK_ARROW {
                prevpinnedreg = self.fs_ref().pinnedreg;
                self.fs().pinnedreg = ctrl.reg() as i16;
            } else {
                self.new_localvar_literal(b"(switch control value)");
                self.adjust_local_vars(1);
            }
        }

        let nactvar = self.fs_ref().nactvar;
        let mut first = Vec::new();
        let mut default_pc = -1;
        let mut first_pc = 0;
        let mut goto_begin_pc = NO_JUMP;

        if self.t.token == TK_CASE {
            self.next();
            first = self.casecond(&ctrl, tk)?;
            first_pc = self.get_label();
            self.switch_case_body(tk, target)?;
        } else {
            goto_begin_pc = self.jump()?;
        }

        let mut cases: Vec<(usize, i32)> = Vec::new();

        while self.t.token != TK_END {
            let case_line = self.line_number();

            if self.fs_ref().nactvar != nactvar {
                let local = i32::from(self.fs_ref().nactvar) - 1;
                let name = self.text(self.local_vardesc(local).name);
                return Err(self.error_on_line(
                    &format!("this case jumps into the scope of local '{name}'"),
                    "",
                    case_line,
                ));
            }

            if self.t.token == TK_DEFAULT {
                self.next();
                self.checknext(tk)?;

                if default_pc != -1 {
                    return Err(self.error_on_line(
                        "switch statement already has a default case",
                        "second default case",
                        case_line,
                    ));
                }

                default_pc = self.get_label();
            } else {
                self.checknext(TK_CASE)?;
                let pc = self.get_label();
                cases.push((self.getpos(), pc));
                self.skip_until(tk);
                self.checknext(tk)?;
            }

            self.laststat = TK_EOS;
            self.switch_case_body(tk, target)?;
        }

        if self.laststat != TK_BREAK && tk == ch(b':') {
            self.lbreak(1)?;
        }

        if tk == TK_ARROW && default_pc == -1 {
            default_pc = self.get_label();
            let reg = target.unwrap_or(0);
            let mut cv = ExpDesc::new(ExpKind::Nil, 0);
            self.exp2reg(&mut cv, reg)?;
            self.lbreak(1)?;
        }

        if let Some((&last, rest)) = first.split_last() {
            for &jump in rest {
                self.patch_list(jump, first_pc)?;
            }

            self.invert_cond(last);
            self.patch_to_here(last)?;
        } else {
            self.patch_to_here(goto_begin_pc)?;
        }

        if default_pc != -1 {
            cases.retain(|case| case.1 != default_pc);
        }

        let nactvarend = self.fs_ref().nactvar;
        self.fs().nactvar = nactvar;

        for &(tidx, pc) in &cases {
            let pos = self.getpos();
            self.setpos(tidx);

            for jump in self.casecond(&ctrl, tk)? {
                self.patch_list(jump, pc)?;
            }

            self.setpos(pos);
        }

        self.fs().nactvar = nactvarend;

        if default_pc != -1 {
            self.jump_to(default_pc)?;
        }

        if tk == TK_ARROW && self.fs_ref().pinnedreg != -1 {
            self.fs().pinnedreg = prevpinnedreg;
            self.free_exp(&ctrl);
        }

        self.check_match(TK_END, switch_token, line)?;
        self.leave_block()?;

        if tk == TK_ARROW {
            self.fs().freereg = freereg;
        }

        self.switch_depth -= 1;
        Ok(())
    }

    fn switch_expr(&mut self, v: &mut ExpDesc) -> Result<()> {
        let freereg = i32::from(self.fs_ref().freereg);
        *v = ExpDesc::new(ExpKind::NonReloc, freereg);
        self.reserve_regs(1)?;
        self.switch_impl(TK_ARROW, Some(v.reg()))
    }

    /// `try f(x)`: the first result, or a return of nil and the error from the enclosing function.
    pub fn tryexp(&mut self, v: &mut ExpDesc) -> Result<()> {
        if self.fs_ref().in_defer {
            return Err(self.error_here(
                "defer cannot return",
                "'try' would return from the 'defer' block.",
            ));
        }

        self.next();
        self.suffixedexp(v, 0, None)?;

        if v.k != ExpKind::Call {
            return Err(
                self.error_here("try needs a call", "'try' takes a call, as in 'try f(x)'.")
            );
        }

        let pc = v.pc() as usize;
        let code = &mut self.fs().f.code[pc];
        set_opcode(code, OP_TRYCALL);
        set_c(code, 3);
        let base = arg_a(*code);
        self.check_stack(1)?;
        self.code_abc_k(OP_TRYTEST, base, 0, 0, 0)?;
        self.ret(base, 2)?;
        self.get_label();
        *v = ExpDesc::new(ExpKind::NonReloc, base);
        Ok(())
    }

    pub fn simpleexp(
        &mut self,
        v: &mut ExpDesc,
        flags: i32,
        mut prop: Option<&mut Prop>,
    ) -> Result<()> {
        self.check_for_non_portable_code();

        if self.is_try() {
            return self.tryexp(v);
        }

        if self.is_match() {
            return self.match_expr(v);
        }

        let set_prop = |parser: &Parser, prop: &mut Option<&mut Prop>, ty: ValType| {
            if let Some(prop) = prop.as_deref_mut() {
                prop.n = 1;
                parser.types.emplace_type(&mut prop.h[0], ty);
            }
        };

        match self.t.token {
            TK_FLT => {
                set_prop(self, &mut prop, ValType::Flt);
                *v = ExpDesc::new(ExpKind::KFlt, 0);

                if let Sem::Float(value) = self.t.sem {
                    v.set_nval(value);
                }

                self.next();
                return Ok(());
            }
            TK_INT => {
                set_prop(self, &mut prop, ValType::Int);
                *v = ExpDesc::new(ExpKind::KInt, 0);
                v.set_ival(self.t.int());
                self.next();
                return Ok(());
            }
            TK_STRING => {
                set_prop(self, &mut prop, ValType::Str);
                let id = self.t.str().unwrap_or(StrId(0));
                *v = ExpDesc::string(id);
                self.next();
                let token = self.t.token;

                if !(token == ch(b'[')
                    || token == ch(b':')
                    || (token == TK_PIPE && flags & E_NESTED == 0))
                {
                    return Ok(());
                }
            }
            TK_NIL => {
                set_prop(self, &mut prop, ValType::Nil);
                *v = ExpDesc::new(ExpKind::Nil, 0);
                self.next();
                return Ok(());
            }
            TK_TRUE => {
                set_prop(self, &mut prop, ValType::Bool);
                *v = ExpDesc::new(ExpKind::True, 0);
                self.next();
                return Ok(());
            }
            TK_FALSE => {
                set_prop(self, &mut prop, ValType::Bool);
                *v = ExpDesc::new(ExpKind::False, 0);
                self.next();
                return Ok(());
            }
            TK_DOTS => {
                if !self.fs_ref().f.is_vararg() {
                    return Err(self.syntax_error("cannot use '...' outside a vararg function"));
                }

                let numparams = i32::from(self.fs_ref().f.numparams);
                let pc = self.code_abc_k(OP_VARARG, 0, numparams, 1, 0)?;
                *v = ExpDesc::new(ExpKind::Vararg, pc);
                self.next();
            }
            t if t == ch(b'[') && self.lookahead() == TK_FOR => {
                set_prop(self, &mut prop, ValType::Table);
                self.list_expression(v)?;
                let token = self.t.token;

                if !(token == ch(b':') || token == ch(b'.') || token == TK_PIPE) {
                    return Ok(());
                }
            }
            t if t == ch(b'{') => {
                if let Some(prop) = prop.as_deref_mut() {
                    let mut td = TypeDesc::new(ValType::Table);
                    self.constructor(v, Some(&mut td))?;
                    self.types.emplace(&mut prop.h[0], td);
                } else {
                    self.constructor(v, None)?;
                }

                let token = self.t.token;

                if !(token == ch(b'[')
                    || token == ch(b':')
                    || token == ch(b'.')
                    || token == TK_PIPE)
                {
                    return Ok(());
                }
            }
            TK_FUNCTION => {
                if flags & E_NO_CONSUME_COLON != 0 {
                    return Err(self.syntax_error("cannot instantiate a function in this context"));
                }

                self.next();
                let line = self.line_number();

                if let Some(prop) = prop.as_deref_mut() {
                    prop.n = 1;
                    let mut funcdesc = TypeDesc::default();
                    self.body(v, 0, line, Some(&mut funcdesc))?;
                    self.types.emplace(&mut prop.h[0], funcdesc);
                } else {
                    self.body(v, 0, line, None)?;
                }

                return Ok(());
            }
            t if t == ch(b'|') => {
                if flags & E_NO_CONSUME_COLON != 0 {
                    return Err(self.syntax_error("cannot instantiate a function in this context"));
                }

                self.next();
                let line = self.line_number();

                if let Some(prop) = prop.as_deref_mut() {
                    prop.n = 1;
                    let mut funcdesc = TypeDesc::default();
                    self.lambdabody(v, line, Some(&mut funcdesc))?;
                    self.types.emplace(&mut prop.h[0], funcdesc);
                } else {
                    self.lambdabody(v, line, None)?;
                }

                return Ok(());
            }
            TK_NEW | TK_PNEW => {
                if let Some(prop) = prop.as_deref_mut() {
                    prop.n = 1;
                    self.types.emplace_type(&mut prop.h[0], ValType::Table);
                }

                self.newexpr(v)?;
            }
            TK_CLASS | TK_PCLASS => {
                if let Some(prop) = prop.as_deref_mut() {
                    prop.n = 1;
                    self.types.emplace_type(&mut prop.h[0], ValType::Table);
                }

                return self.class_expression(v);
            }
            TK_SWITCH | TK_PSWITCH => return self.switch_expr(v),
            _ => return self.suffixedexp(v, flags, prop),
        }

        let line = self.line_number();
        self.expsuffix(v, line, flags, prop)
    }

    fn inexpr(&mut self, v: &mut ExpDesc, flags: i32) -> Result<()> {
        self.checknext(TK_IN)?;
        self.exp2nextreg(v)?;
        let mut v2 = ExpDesc::default();
        self.simpleexp(&mut v2, flags, None)?;
        self.exp2nextreg(&mut v2)?;
        self.code_abc_k(OP_IN, v.reg(), v2.reg(), 0, 0)?;
        self.fs().f.on_pluto_op_used(0);
        self.free_exp(&v2);
        Ok(())
    }

    pub fn subexpr(
        &mut self,
        v: &mut ExpDesc,
        limit: i32,
        prop: Option<&mut Prop>,
        flags: i32,
    ) -> Result<BinOpr> {
        self.nested(|parser| parser.operands(v, limit, prop, flags))
    }

    fn operands(
        &mut self,
        v: &mut ExpDesc,
        limit: i32,
        mut prop: Option<&mut Prop>,
        mut flags: i32,
    ) -> Result<BinOpr> {
        let uop = unopr(self.t.token);

        if uop != UnOpr::None {
            let line = self.line_number();
            self.next();
            self.subexpr(v, UNARY_PRIORITY, None, flags | E_NESTED)?;
            let findings = v.findings;
            self.prefix(uop, v, line)?;

            v.findings = match uop {
                UnOpr::Not => self.negated_findings(findings),
                _ => None,
            };
        } else if self.t.token == TK_IF {
            self.ifexpr(v)?;
        } else if self.t.token == ch(b'+') {
            let line = self.line_number();
            self.next();
            *v = ExpDesc::new(ExpKind::KInt, 0);
            v.set_ival(0);
            self.infix(BinOpr::Add, v)?;
            let mut v2 = ExpDesc::default();
            self.subexpr(&mut v2, priority(BinOpr::Add).1, None, flags | E_NESTED)?;
            self.posfix(BinOpr::Add, v, &mut v2, line)?;
        } else if self.t.token == TK_PLUSPLUS {
            self.next();
            self.prefix_plusplus(v, flags)?;
        } else {
            self.simpleexp(v, flags, prop.as_deref_mut())?;

            if self.t.token == TK_IN {
                self.inexpr(v, flags)?;

                if let Some(prop) = prop.as_deref_mut() {
                    self.types.emplace_type(&mut prop.h[0], ValType::Bool);
                }
            } else if self.is_type_test() {
                self.type_test(v)?;

                if let Some(prop) = prop.as_deref_mut() {
                    prop.h[0].clear();
                    self.types.emplace_type(&mut prop.h[0], ValType::Bool);
                }
            }
        }

        if self.t.token == ch(b'+') && self.lookahead() == ch(b'+') {
            return Ok(BinOpr::None);
        }

        let mut op = binopr(self.t.token);

        if flags & E_NO_BOR != 0 && op == BinOpr::BOr {
            op = BinOpr::None;
        }

        while op != BinOpr::None && priority(op).0 > limit {
            if op != BinOpr::Coal
                && let Some(prop) = prop.as_deref_mut()
            {
                prop.h[0].clear();
            }

            let line = self.line_number();
            self.next();

            let custom: Option<&'static [u8]> = match op {
                BinOpr::InstanceOf => Some(b"Pluto_operator_instanceof"),
                BinOpr::Spaceship => Some(b"Pluto_operator_spaceship"),
                BinOpr::IPow => Some(b"Pluto_operator_ipow"),
                _ => None,
            };

            if let Some(implementation) = custom {
                self.custom_binary_operator(v, flags, implementation)?;
                op = binopr(self.t.token);
                continue;
            }

            let mut sub_prop = false;

            if op == BinOpr::Concat {
                if let Some(prop) = prop.as_deref_mut() {
                    self.types.emplace_type(&mut prop.h[0], ValType::Str);
                }

                if v.t == NO_JUMP && v.f == NO_JUMP {
                    let lhs = match v.k {
                        ExpKind::KStr => Some(v.strval()),
                        ExpKind::Const => match self.actvar[v.info() as usize].k {
                            Constant::Str(s) => Some(s),
                            _ => None,
                        },
                        _ => None,
                    };

                    if let Some(lhs) = lhs
                        && self.t.token == TK_STRING
                        && self.lookahead() != ch(b':')
                        && self.lookahead() != ch(b'[')
                    {
                        let rhs = self.t.str().unwrap_or(StrId(0));
                        let mut joined = self.str_bytes(lhs).to_vec();
                        joined.extend_from_slice(self.str_bytes(rhs));
                        let id = self.intern(&joined);
                        v.k = ExpKind::KStr;
                        v.set_strval(id);
                        self.next();
                        op = binopr(self.t.token);
                        continue;
                    }
                }
            } else if op == BinOpr::Coal {
                if self.is_always_nil(v, false) {
                } else if self.is_always_true(v, false) || self.is_always_false(v, false) {
                    let cp = self.fs_ref().checkpoint();
                    let mut dummy = ExpDesc::default();
                    let nextop = self.subexpr(&mut dummy, priority(op).1, None, flags)?;
                    self.fs().restore(cp);
                    op = nextop;
                    continue;
                }

                if let Some(prop) = prop.as_deref_mut() {
                    prop.h[0].erase(ValType::Nil);
                    sub_prop = true;
                }
            }

            self.infix(op, v)?;

            if op == BinOpr::Or && flags & E_WALRUS != 0 {
                if self.used_walrus {
                    return Err(self.error_on_line(
                        "'or' invalidates previous usages of walrus operator",
                        WALRUS_AFTER_OR,
                        self.line_number(),
                    ));
                }

                flags &= !E_WALRUS;
                flags |= E_OR_KILLED_WALRUS;
            }

            let mut bpos = self.getpos();
            let mut v2 = ExpDesc::default();

            let mut nextop = {
                let sub = if sub_prop { prop.as_deref_mut() } else { None };
                self.subexpr(&mut v2, priority(op).1, sub, flags | E_NESTED)?
            };

            let findings = self.joined_findings(op, v, &v2);
            self.posfix(op, v, &mut v2, line)?;
            v.findings = findings;

            if can_chain(op) && can_chain(nextop) {
                loop {
                    op = nextop;
                    self.next();
                    let cpos = self.getpos();
                    self.infix(BinOpr::And, v)?;
                    let mut v3 = ExpDesc::default();
                    self.infix(op, &mut v2)?;
                    self.setpos(bpos);

                    {
                        let sub = if sub_prop { prop.as_deref_mut() } else { None };
                        self.subexpr(&mut v2, priority(op).1, sub, flags | E_NESTED)?;
                    }

                    self.setpos(cpos);

                    nextop = {
                        let sub = if sub_prop { prop.as_deref_mut() } else { None };
                        self.subexpr(&mut v3, priority(op).1, sub, flags | E_NESTED)?
                    };

                    self.posfix(op, &mut v2, &mut v3, line)?;
                    self.posfix(BinOpr::And, v, &mut v2, line)?;

                    if !can_chain(nextop) {
                        break;
                    }

                    v2 = v3;
                    bpos = cpos;
                }
            }

            op = nextop;
        }

        Ok(op)
    }

    pub fn expr(&mut self, v: &mut ExpDesc, mut prop: Option<&mut Prop>, flags: i32) -> Result<()> {
        self.subexpr(v, 0, prop.as_deref_mut(), flags)?;

        if !self.testnext(ch(b'?')) {
            return Ok(());
        }

        self.nested(|parser| parser.ternary(v, prop, flags))
    }

    fn ternary(&mut self, v: &mut ExpDesc, mut prop: Option<&mut Prop>, flags: i32) -> Result<()> {
        v.findings = None;

        if flags & E_NO_CONSUME_COLON != 0 {
            return Err(self.syntax_error("cannot use a ternary expression in this context"));
        }

        if let Some(prop) = prop.as_deref_mut() {
            prop.h[0].clear();
        }

        v.normalize_false();
        let first = self.tidx;

        if self.is_always_false(v, false) {
            let cp = self.fs_ref().checkpoint();
            let mut dummy = ExpDesc::default();
            self.expr(&mut dummy, None, E_NO_METHOD_CALL)?;
            self.fs().restore(cp);
            self.otherwise(first, v, prop, flags)?;
        } else if self.is_always_true(v, false) {
            self.expr(v, prop, E_NO_METHOD_CALL)?;
            let cp = self.fs_ref().checkpoint();
            let mut dummy = ExpDesc::default();
            self.otherwise(first, &mut dummy, None, flags)?;
            self.fs().restore(cp);
        } else {
            let mut escape = NO_JUMP;
            self.go_if_true(v)?;
            let condition = v.f;
            self.expr(v, prop.as_deref_mut(), E_NO_METHOD_CALL)?;
            self.exp2nextreg(v)?;
            let reg = v.reg();
            let jump = self.jump()?;
            self.concat_jumps(&mut escape, jump)?;
            self.patch_to_here(condition)?;
            self.otherwise(first, v, prop, flags)?;
            self.exp2reg(v, reg)?;
            self.patch_to_here(escape)?;
        }

        Ok(())
    }

    /// Reads `: value`, the last part of the ternary expression whose first value is at `first`.
    fn otherwise(
        &mut self,
        first: usize,
        v: &mut ExpDesc,
        prop: Option<&mut Prop>,
        flags: i32,
    ) -> Result<()> {
        let colon = self.tidx;
        self.checknext(ch(b':'))?;
        let flags = flags & E_NO_METHOD_CALL;
        let read = self.expr(v, prop, flags);

        if read.is_ok() && (flags != 0 || self.t.token != ch(b':')) {
            return Ok(());
        }

        match self.end_of_split_method_call(colon) {
            Some(last) => Err(self.in_brackets(METHOD_CALL_IN_TERNARY, first, last)),
            None => read,
        }
    }

    /// The last token of a method call whose `:` ended the first value of a ternary expression, as
    /// in `on ? name:upper() : name`, which leaves another `:` right before the mistake.
    fn end_of_split_method_call(&self, colon: usize) -> Option<usize> {
        let is_joined = self.tokens[colon - 1].end == self.tokens[colon].start
            && self.tokens[colon].end == self.tokens[colon + 1].start;
        let is_call = matches!(
            u8::try_from(self.tokens.get(colon + 2)?.token),
            Ok(b'(' | b'{')
        ) || self.tokens[colon + 2].token == TK_STRING;

        if !is_joined || !is_call {
            return None;
        }

        let mut depth = 0i32;

        for index in colon + 1..=self.tidx {
            match u8::try_from(self.tokens[index].token) {
                Ok(b'(' | b'[' | b'{') => depth += 1,
                Ok(b')' | b']' | b'}') => depth -= 1,
                Ok(b':') if depth == 0 && index + 2 >= self.tidx => return Some(index - 1),
                _ => {}
            }
        }

        None
    }

    fn in_brackets(&self, message: &str, first: usize, last: usize) -> Error {
        let value = Token {
            end: self.tokens[last].end,
            ..self.tokens[first]
        };

        self.reporter
            .error(message, "put this in brackets.", Place::Token(value))
    }

    pub fn builtin_operator(&mut self, name: &[u8], var: &mut ExpDesc) -> Result<()> {
        let name = self.intern(name);
        *var = ExpDesc::new(ExpKind::Global, -1);
        let fsi = self.fs.len() - 1;
        self.singlevaraux(fsi, name, var, true)
    }

    pub fn newexpr(&mut self, v: &mut ExpDesc) -> Result<()> {
        self.next();
        self.builtin_operator(b"Pluto_operator_new", v)?;
        self.exp2nextreg(v)?;
        let mut first_arg = ExpDesc::default();
        self.expr(&mut first_arg, None, E_NO_CALL)?;
        self.exp2nextreg(&mut first_arg)?;
        self.funcargs(v)
    }

    fn current_name(&self) -> Vec<u8> {
        self.t
            .str()
            .map(|id| self.str_bytes(id).to_vec())
            .unwrap_or_default()
    }

    pub fn const_expr(&mut self, v: &mut ExpDesc) -> Result<()> {
        if self.t.token != TK_NAME {
            return Err(self.unexpected_symbol("unexpected symbol."));
        }

        let name = self.current_name();

        self.nested(|parser| parser.constant_expression(v, &name))
    }

    fn constant_expression(&mut self, v: &mut ExpDesc, name: &[u8]) -> Result<()> {
        match name {
            b"object" => self.const_object(v),
            b"declare" => self.const_declare(),
            b"type" => {
                self.next();
                let name = self.str_checkname(0)?;
                self.checknext(ch(b'='))?;
                let id = self.named_type(name);
                let mut hint = TypeHint::default();
                self.check_type_hint(&mut hint)?;
                self.types.set(id, hint);
                Ok(())
            }
            b"getproptype" => {
                self.next();
                self.checknext(ch(b'('))?;
                let mut hint = TypeHint::default();
                self.expr_propagate(v, &mut hint)?;
                self.checknext(ch(b')'))?;
                let text = self.hint_to_string(&hint);
                let id = self.intern(text.as_bytes());
                *v = ExpDesc::string(id);
                Ok(())
            }
            b"haltcompiler" => {
                while self.t.token != TK_EOS {
                    self.next();
                }

                Ok(())
            }
            _ if crate::constexpr::is_base_function(name) => {
                self.next();
                self.constexpr_call(v, None, name)
            }
            _ => {
                let Some(functions) = crate::constexpr::library_functions(name) else {
                    let message = format!(
                        "{} is not available in constant expression",
                        String::from_utf8_lossy(name)
                    );
                    return Err(self.error_here(&message, "unrecognized name."));
                };

                self.next();
                self.checknext(ch(b'.'))?;
                self.check(TK_NAME)?;
                let function = self.current_name();

                if !functions
                    .iter()
                    .any(|known| known.as_bytes() == function.as_slice())
                {
                    let message = format!(
                        "{} is not a member of {}",
                        String::from_utf8_lossy(&function),
                        String::from_utf8_lossy(name)
                    );
                    return Err(self.error_here(&message, "unknown function."));
                }

                self.next();
                self.constexpr_call(v, Some(name), &function)
            }
        }
    }

    fn const_object(&mut self, v: &mut ExpDesc) -> Result<()> {
        self.next();
        self.checknext(ch(b'('))?;
        let (pc, mut cc) = self.new_table_cons(v)?;

        while self.t.token != ch(b')') {
            let reg = self.fs_ref().freereg;
            let mut key = self.codename(N_RESERVED)?;
            self.prev();
            let mut value = ExpDesc::default();
            self.singlevar(&mut value)?;
            self.testnext(ch(b','));
            self.exp2val(&mut key)?;
            cc.nh += 1;
            let mut tab = cc.t;
            self.indexed(&mut tab, &mut key)?;
            self.store_var(&tab, &mut value)?;
            self.fs().freereg = reg;
        }

        self.last_list_field(&mut cc)?;
        self.set_table_size(pc, v.reg(), cc.na, cc.nh);
        self.checknext(ch(b')'))
    }

    fn const_declare(&mut self) -> Result<()> {
        self.next();

        if self.testnext(TK_FUNCTION) {
            let name = self.str_checkname(0)?;
            let mut desc = TypeDesc::new(ValType::Func);
            self.check_func_spec(&mut desc)?;
            let id = self.global_prop(name);
            let mut hint = TypeHint::default();
            self.types.emplace(&mut hint, desc);
            self.types.set(id, hint);
            return Ok(());
        }

        let name = self.str_checkname(0)?;
        self.checknext(ch(b':'))?;
        let id = self.global_prop(name);
        let mut hint = TypeHint::default();
        self.check_type_hint(&mut hint)?;
        self.types.set(id, hint);
        Ok(())
    }

    fn constexpr_call(
        &mut self,
        v: &mut ExpDesc,
        library: Option<&[u8]>,
        name: &[u8],
    ) -> Result<()> {
        use crate::constexpr::Value;
        let line = self.line_number();
        self.checknext(ch(b'('))?;
        let mut args = Vec::new();

        if self.t.token != ch(b')') {
            loop {
                let mut arg = ExpDesc::default();
                self.simpleexp(&mut arg, E_NO_METHOD_CALL, None)?;

                let constant = match arg.k {
                    ExpKind::Const => Some(self.actvar[arg.info() as usize].k),
                    _ => self.exp2const(&arg),
                };

                let value = match constant {
                    Some(Constant::Nil) => Value::Nil,
                    Some(Constant::True) => Value::Bool(true),
                    Some(Constant::False) => Value::Bool(false),
                    Some(Constant::Int(number)) => Value::Int(number),
                    Some(Constant::Float(number)) => Value::Float(number),
                    Some(Constant::Str(id)) => Value::Str(self.str_bytes(id).to_vec()),
                    _ => {
                        return Err(self.error_on_line(
                            "unexpected argument type in constexpr_call",
                            "unexpected argument type",
                            self.line_number(),
                        ));
                    }
                };

                args.push(value);

                if !self.testnext(ch(b',')) {
                    break;
                }
            }
        }

        self.check_match(ch(b')'), ch(b'('), line)?;
        let result = crate::constexpr::call(library, name, &args)
            .map_err(|message| self.error_on_line(&message, "error in constexpr_call", line))?;

        *v = match result {
            Value::Nil => ExpDesc::new(ExpKind::Nil, 0),
            Value::Bool(true) => ExpDesc::new(ExpKind::True, 0),
            Value::Bool(false) => ExpDesc::new(ExpKind::False, 0),
            Value::Int(number) => {
                let mut e = ExpDesc::new(ExpKind::KInt, 0);
                e.set_ival(number);
                e
            }
            Value::Float(number) => {
                let mut e = ExpDesc::new(ExpKind::KFlt, 0);
                e.set_nval(number);
                e
            }
            Value::Str(bytes) => ExpDesc::string(self.intern(&bytes)),
        };

        Ok(())
    }

    pub fn hint_to_string(&self, hint: &TypeHint) -> String {
        if hint.empty() {
            return "never".into();
        }

        let mut text = String::new();

        if hint.is_nullable() {
            if hint.descs.len() == 1 {
                return value_type_name(ValType::Null).into();
            }

            text.push('?');
        }

        let parts: Vec<String> = hint
            .descs
            .iter()
            .filter(|desc| desc.ty != ValType::Null)
            .map(|desc| self.desc_to_string(desc))
            .collect();
        text.push_str(&parts.join("|"));
        text
    }

    fn desc_to_string(&self, desc: &TypeDesc) -> String {
        let hint_text = |id: HintId| self.hint_to_string(self.types.get(id));

        if let Some(record) = desc.record {
            return self.text(record);
        }

        if let Some(item) = desc.item {
            let item = hint_text(item);
            let is_joined = item.starts_with(['?', '"']) || item.contains(['|', '(', ':']);

            return if is_joined {
                format!("({item})[]")
            } else {
                format!("{item}[]")
            };
        }

        if !desc.choices.is_empty() {
            let texts: Vec<String> = desc
                .choices
                .iter()
                .map(|text| format!("\"{}\"", self.text(*text)))
                .collect();
            return texts.join("|");
        }

        if desc.ty == ValType::Table && desc.nfields() != TDN_NOINFO {
            let fields: Vec<String> = (0..desc.nfields() as usize)
                .map(|index| {
                    format!(
                        "{}: {}",
                        String::from_utf8_lossy(self.str_bytes(desc.names[index])),
                        hint_text(desc.hints[index])
                    )
                })
                .collect();
            return format!("{{{}}}", fields.join(", "));
        }

        let mut text = value_type_name(desc.ty).to_string();

        if desc.ty == ValType::Func {
            if desc.nparam != TDN_NOINFO {
                let params: Vec<String> = desc
                    .params
                    .iter()
                    .take(desc.nparam as usize)
                    .map(|id| hint_text(*id))
                    .collect();
                text.push_str(&format!("({})", params.join(", ")));
            }

            if desc.nret != TDN_NOINFO {
                text.push(':');

                if desc.nparam != TDN_NOINFO {
                    text.push(' ');
                }

                let returns: Vec<String> = desc
                    .returns
                    .iter()
                    .take(desc.nret as usize)
                    .map(|id| id.map_or_else(|| "never".to_string(), hint_text))
                    .collect();

                match returns.len() {
                    0 => text.push_str("void"),
                    1 => text.push_str(&returns[0]),
                    _ => text.push_str(&format!("({})", returns.join(", "))),
                }
            }
        }

        text
    }

    fn enumexp(&mut self, v: &mut ExpDesc, varname: StrId) -> Result<()> {
        let index = v.ival() as usize;

        if self.t.token == ch(b'.') {
            self.next();
            self.check(TK_NAME)?;
            let member = self.t.str();
            let found = self.enums[index]
                .iter()
                .find(|(name, _)| Some(*name) == member)
                .map(|(_, value)| *value);

            let Some(value) = found else {
                let message = format!(
                    "{} is not a member of {}",
                    String::from_utf8_lossy(member.map_or(&[][..], |id| self.str_bytes(id))),
                    String::from_utf8_lossy(self.str_bytes(varname))
                );
                return Err(self.error_here(&message, "unknown member."));
            };

            *v = ExpDesc::new(ExpKind::KInt, 0);
            v.set_ival(value);
            self.next();
            return Ok(());
        }

        if self.t.token != ch(b':') {
            return Err(self.unexpected_symbol("unexpected symbol."));
        }

        self.next();
        self.check(TK_NAME)?;
        let method = self
            .t
            .str()
            .map(|id| self.str_bytes(id).to_vec())
            .unwrap_or_default();
        let members = self.enums[index].clone();

        let number = |value: i64| {
            let mut e = ExpDesc::new(ExpKind::KInt, 0);
            e.set_ival(value);
            e
        };

        match method.as_slice() {
            b"values" | b"names" => {
                self.next();
                self.checknext(ch(b'('))?;
                self.checknext(ch(b')'))?;
                let items = members
                    .iter()
                    .map(|(name, value)| {
                        if method == b"values" {
                            number(*value)
                        } else {
                            ExpDesc::string(*name)
                        }
                    })
                    .collect();
                self.new_list_table(v, items)
            }
            b"kvmap" | b"vkmap" => {
                self.next();
                self.checknext(ch(b'('))?;
                self.checknext(ch(b')'))?;
                let pairs = members
                    .iter()
                    .map(|(name, value)| {
                        if method == b"kvmap" {
                            (ExpDesc::string(*name), number(*value))
                        } else {
                            (number(*value), ExpDesc::string(*name))
                        }
                    })
                    .collect();
                self.new_map_table(v, pairs)
            }
            _ => Err(self.error_here(
                &format!(
                    "{} is not a member of enums",
                    String::from_utf8_lossy(&method)
                ),
                "unknown member.",
            )),
        }
    }

    pub fn new_table_cons(&mut self, v: &mut ExpDesc) -> Result<(i32, ConsControl)> {
        let pc = self.code_vabc_k(OP_NEWTABLE, 0, 0, 0, 0)?;
        self.code(0)?;
        let freereg = i32::from(self.fs_ref().freereg);
        *v = ExpDesc::new(ExpKind::NonReloc, freereg);
        self.reserve_regs(1)?;

        let cc = ConsControl {
            v: ExpDesc::new(ExpKind::Void, 0),
            t: *v,
            td: None,
            fields: std::collections::HashSet::new(),
            nh: 0,
            na: 0,
            tostore: 0,
            maxtostore: max_to_store(self.fs_ref().freereg),
        };

        Ok((pc, cc))
    }

    pub fn new_symbol_table(
        &mut self,
        v: &mut ExpDesc,
        symbols: &[StrId],
        types: &[StrId],
    ) -> Result<()> {
        let (pc, mut cc) = self.new_table_cons(v)?;

        for &symbol in symbols {
            let reg = self.fs_ref().freereg;
            let mut key = ExpDesc::string(symbol);
            let mut value = ExpDesc::default();

            if types.contains(&symbol) {
                self.type_reader(&mut value, symbol)?;
                self.exp2anyreg(&mut value)?;
            } else {
                self.build_var(symbol, &mut value, false)?;
            }

            self.exp2val(&mut key)?;
            cc.nh += 1;
            let mut tab = cc.t;
            self.indexed(&mut tab, &mut key)?;
            self.store_var(&tab, &mut value)?;
            self.fs().freereg = reg;
        }

        self.last_list_field(&mut cc)?;
        self.set_table_size(pc, v.reg(), cc.na, cc.nh);
        Ok(())
    }

    fn new_list_table(&mut self, v: &mut ExpDesc, items: Vec<ExpDesc>) -> Result<()> {
        let (pc, mut cc) = self.new_table_cons(v)?;

        for item in items {
            cc.v = item;
            cc.tostore += 1;
            self.close_list_field(&mut cc)?;
        }

        self.last_list_field(&mut cc)?;
        self.set_table_size(pc, v.reg(), cc.na, cc.nh);
        Ok(())
    }

    fn new_map_table(&mut self, v: &mut ExpDesc, pairs: Vec<(ExpDesc, ExpDesc)>) -> Result<()> {
        let (pc, mut cc) = self.new_table_cons(v)?;

        for (mut key, mut value) in pairs {
            let reg = self.fs_ref().freereg;
            self.exp2val(&mut key)?;
            cc.nh += 1;
            let mut tab = cc.t;
            self.indexed(&mut tab, &mut key)?;
            self.store_var(&tab, &mut value)?;
            self.fs().freereg = reg;
        }

        self.last_list_field(&mut cc)?;
        self.set_table_size(pc, v.reg(), cc.na, cc.nh);
        Ok(())
    }

    fn custom_binary_operator(
        &mut self,
        v: &mut ExpDesc,
        flags: i32,
        implementation: &[u8],
    ) -> Result<BinOpr> {
        let line = self.line_number();
        let mut func = ExpDesc::default();
        self.builtin_operator(implementation, &mut func)?;
        self.prep_call_first_arg(v, &mut func)?;
        let base = v.info();
        let mut arg2 = ExpDesc::default();
        let nextop = self.subexpr(&mut arg2, 3, None, flags | E_NESTED)?;
        self.exp2nextreg(&mut arg2)?;
        let nparams = i32::from(self.fs_ref().freereg) - (base + 1);
        let pc = self.code_abc_k(OP_CALL, base, nparams + 1, 2, 0)?;
        *v = ExpDesc::new(ExpKind::Call, pc);
        self.fix_line(line);
        self.fs().freereg = (base + 1) as u8;
        Ok(nextop)
    }

    fn lookbehind_is_access_word(&self) -> bool {
        let behind = self.tokens[self.tidx - 1];
        behind.token == TK_NAME
            && behind.str().is_some_and(|id| {
                matches!(self.str_bytes(id), b"private" | b"protected" | b"public")
            })
    }

    pub fn singlevaraux_current(&mut self, name: StrId, var: &mut ExpDesc) -> Result<()> {
        let fsi = self.fs.len() - 1;
        self.singlevaraux(fsi, name, var, false)
    }

    pub fn block(&mut self, prop: Option<&mut Prop>) -> Result<()> {
        self.enter_block(BlockType::Default);
        self.statlist(prop)?;
        self.leave_block()
    }

    pub fn plusplus_statement(&mut self) -> Result<()> {
        let mut v = ExpDesc::default();
        self.primaryexp(&mut v, 0)?;

        while self.t.token == ch(b'.') {
            self.fieldsel(&mut v, None)?;
        }

        self.prefix_plusplus_aux(&mut v)
    }
}
