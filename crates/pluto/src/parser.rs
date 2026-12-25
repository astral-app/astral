use std::collections::{HashMap, HashSet};

use crate::expdesc::{ExpDesc, ExpKind};
use crate::expr::ch;
use crate::func::*;
use crate::lexer::*;
use crate::opcodes::*;
use crate::operators::COMPARE;
use crate::proto::{Constant, LocVar, Proto, Upvaldesc, put};
use crate::record::Findings;
use crate::report::{Place, Reporter, quoted, quoted_kind};
use crate::strings::{StrId, Strings};
use crate::types::{HintId, TypeHint, Types, ValType};
use crate::{Error, Result};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeywordState {
    EnabledByPlutoUninformed,
    EnabledByPlutoInformed,
    DisabledByPlutoInformed,
    EnabledByScripter,
    DisabledByScripter,
}

impl KeywordState {
    pub fn enabled(self) -> bool {
        matches!(
            self,
            KeywordState::EnabledByPlutoUninformed
                | KeywordState::EnabledByPlutoInformed
                | KeywordState::EnabledByScripter
        )
    }
}

pub const N_RESERVED_NON_VALUE: i32 = 1;
pub const N_RESERVED: i32 = 2;
pub const N_OVERRIDABLE: i32 = 4;

pub struct Parser<'s> {
    pub strings: &'s mut Strings,
    pub tokens: Vec<Token>,
    pub tidx: usize,
    pub prelude: Option<Vec<Token>>,
    pub t: Token,
    pub lastline: i32,
    pub fs: Vec<FuncState>,
    pub actvar: Vec<Vardesc>,
    pub actvar_n: usize,
    pub gt: Vec<Labeldesc>,
    pub label: Vec<Labeldesc>,
    pub types: Types,
    pub keyword_states: [KeywordState; (END_NON_COMPAT - FIRST_NON_COMPAT) as usize],
    pub global_props: HashMap<StrId, HintId>,
    pub named_types: HashMap<StrId, HintId>,
    /// What the next call reads its value as.
    pub read_type: Option<HintId>,
    pub envn: StrId,
    pub source: StrId,
    pub next_block_id: u32,
    pub laststat: i32,
    pub switch_depth: usize,
    pub used_walrus: bool,
    pub enums: Vec<Vec<(StrId, i64)>>,
    pub classes: Vec<crate::class::ClassData>,
    pub class_protected_fields: HashMap<Vec<u8>, HashSet<Vec<u8>>>,
    pub glbn: StrId,
    pub defern: StrId,
    pub tryn: StrId,
    pub recordn: StrId,
    pub isn: StrId,
    pub typen: StrId,
    pub matchn: StrId,
    pub findings: Vec<Findings>,
    pub optimizer: Option<crate::optimize::Optimizer>,
    pub reporter: Reporter<'s>,
    pub warnings: Vec<crate::warnings::Warning>,
    pub quiet: bool,
    /// The token that the last statement of the block read before starts with.
    pub last_statement: Option<usize>,
    /// Whether an `else` behind a local in a branch of an `if` belongs to the local.
    pub prefers_guards: bool,
    pub met_unclear_guard: bool,
    /// The jumps over an assignment to a field of a value that is missing.
    pub skipped_assignment: i32,
    /// The register of the list that the statement being read adds to, as in `names[] = 1`.
    pub appended: Option<i32>,
    /// The globals that exist without a declaration, when any other one is a mistake.
    pub known_globals: Option<HashSet<StrId>>,
    pub nodiscard: bool,
    pub depth: usize,
    pub reads: usize,
}

impl<'s> Parser<'s> {
    pub fn new(
        strings: &'s mut Strings,
        tokens: Vec<Token>,
        source: StrId,
        reporter: Reporter<'s>,
    ) -> Self {
        let envn = strings.intern(b"_ENV");
        let glbn = strings.intern(b"global");
        let defern = strings.intern(b"defer");
        let tryn = strings.intern(b"try");
        let recordn = strings.intern(b"record");
        let isn = strings.intern(b"is");
        let typen = strings.intern(b"type");
        let matchn = strings.intern(b"match");
        let first = tokens[0];

        Parser {
            strings,
            tokens,
            tidx: 0,
            prelude: None,
            t: first,
            lastline: 0,
            fs: Vec::new(),
            actvar: Vec::new(),
            actvar_n: 0,
            gt: Vec::new(),
            label: Vec::new(),
            types: Types::default(),
            keyword_states: [KeywordState::EnabledByPlutoUninformed;
                (END_NON_COMPAT - FIRST_NON_COMPAT) as usize],
            global_props: HashMap::new(),
            named_types: HashMap::new(),
            envn,
            source,
            next_block_id: 0,
            laststat: TK_EOS,
            switch_depth: 0,
            used_walrus: false,
            enums: Vec::new(),
            classes: Vec::new(),
            class_protected_fields: HashMap::new(),
            glbn,
            defern,
            tryn,
            recordn,
            isn,
            typen,
            read_type: None,
            matchn,
            findings: Vec::new(),
            optimizer: None,
            reporter,
            warnings: Vec::new(),
            quiet: true,
            last_statement: None,
            prefers_guards: false,
            met_unclear_guard: false,
            skipped_assignment: NO_JUMP,
            appended: None,
            known_globals: None,
            nodiscard: false,
            depth: 0,
            reads: 0,
        }
    }

    pub fn intern(&mut self, bytes: &[u8]) -> StrId {
        self.strings.intern(bytes)
    }

    pub fn str_bytes(&self, id: StrId) -> &[u8] {
        self.strings.get(id)
    }

    pub fn line_number(&self) -> i32 {
        self.tokens[self.tidx].line
    }

    fn on_pos_update(&mut self) {
        self.t = self.tokens[self.tidx];

        self.lastline = if self.tidx == 0 {
            1
        } else {
            self.tokens[self.tidx - 1].line
        };
    }

    pub fn next(&mut self) {
        self.reads += 1;

        if self.tidx + 1 < self.tokens.len() {
            self.tidx += 1;
        }

        self.on_pos_update();
    }

    pub fn prev(&mut self) {
        self.tidx -= 1;
        self.on_pos_update();
    }

    pub fn getpos(&self) -> usize {
        self.tidx
    }

    pub fn setpos(&mut self, pos: usize) {
        self.tidx = pos;
        self.on_pos_update();
    }

    pub fn lookahead(&self) -> i32 {
        self.tokens
            .get(self.tidx + 1)
            .map_or(TK_EOS, |token| token.token)
    }

    /// Whether `try` stands before a call here, instead of naming a variable.
    pub fn is_try(&self) -> bool {
        self.t.str() == Some(self.tryn)
            && self
                .tokens
                .get(self.tidx + 1)
                .is_some_and(|next| next.token == TK_NAME && next.line == self.t.line)
    }

    /// Whether `defer` opens a block here, instead of naming a variable.
    pub fn is_defer(&self) -> bool {
        self.t.str() == Some(self.defern)
            && matches!(
                self.lookahead(),
                TK_NAME
                    | TK_LOCAL
                    | TK_GLOBAL
                    | TK_FUNCTION
                    | TK_IF
                    | TK_FOR
                    | TK_WHILE
                    | TK_REPEAT
                    | TK_DO
                    | TK_SWITCH
                    | TK_PSWITCH
                    | TK_RETURN
                    | TK_BREAK
                    | TK_GOTO
                    | TK_END
            )
    }

    pub fn keyword_state(&self, token: i32) -> KeywordState {
        let normalized = if (FIRST_COMPAT..END_COMPAT).contains(&token) && token != TK_PUSE {
            token + (FIRST_NON_COMPAT - FIRST_COMPAT - 1)
        } else {
            token
        };

        self.keyword_states[(normalized - FIRST_NON_COMPAT) as usize]
    }

    pub fn set_keyword_state(&mut self, token: i32, state: KeywordState) {
        self.keyword_states[(token - FIRST_NON_COMPAT) as usize] = state;
    }

    pub fn disable_keyword(&mut self, token: i32) {
        for entry in &mut self.tokens[self.tidx..] {
            if entry.token == token {
                entry.token = TK_NAME;
            }
        }
    }

    fn enable_keyword(&mut self, token: i32) {
        let word = reserved_name(token).as_bytes();

        let Some(id) = self.tokens[self.tidx..]
            .iter()
            .filter(|entry| entry.token == TK_NAME)
            .filter_map(Token::str)
            .find(|id| self.strings.get(*id) == word)
        else {
            return;
        };

        for entry in &mut self.tokens[self.tidx..] {
            if entry.token == TK_NAME && entry.str() == Some(id) {
                entry.token = token;
            }
        }
    }

    pub fn toggle_keyword(&mut self, token: i32, enable: bool) {
        if self.keyword_state(token).enabled() != enable {
            if enable {
                self.enable_keyword(token);
            } else {
                self.disable_keyword(token);
            }
        }

        let state = if enable {
            KeywordState::EnabledByScripter
        } else {
            KeywordState::DisabledByScripter
        };

        self.set_keyword_state(token, state);
    }

    pub fn check_for_non_portable_code(&mut self) {
        if self.t.is_non_compatible() && !self.t.is_overridable() {
            let token = self.t.token;

            if self.keyword_state(token) == KeywordState::EnabledByPlutoUninformed {
                let next = self.lookahead();

                if next == b'=' as i32
                    || next == b'.' as i32
                    || next == b':' as i32
                    || next == b'[' as i32
                    || next == b';' as i32
                {
                    self.disable_keyword(token);
                    self.set_keyword_state(token, KeywordState::DisabledByPlutoInformed);
                    let pos = self.getpos();
                    self.setpos(pos);
                } else {
                    self.set_keyword_state(token, KeywordState::EnabledByPlutoInformed);
                }
            }
        }
    }

    pub fn try_disable_keyword(&mut self) -> bool {
        let token = self.t.token;

        if self.keyword_state(token) == KeywordState::EnabledByPlutoUninformed {
            self.disable_keyword(token);
            self.set_keyword_state(token, KeywordState::DisabledByPlutoInformed);
            let pos = self.getpos();
            self.setpos(pos);
            return true;
        }

        false
    }

    pub fn near(&self) -> String {
        quoted(&self.t, self.strings)
    }

    fn report(&self, message: &str, label: &str, place: Place) -> Error {
        if let Some(error) = self.foreign_operator() {
            return error;
        }

        if self.t.token == TK_EOS && !message.contains("near '<eof>'") {
            return self
                .reporter
                .error(&format!("{message} near '<eof>'"), label, place);
        }

        self.reporter.error(message, label, place)
    }

    /// An error about the line being read, naming the current token.
    pub fn syntax_error(&self, message: &str) -> Error {
        if let Some(error) = self.foreign_operator() {
            return error;
        }

        let message = format!("{message} near {}", self.near());
        self.reporter
            .error(&message, "", Place::Token(self.tokens[self.tidx]))
    }

    /// An error that points at the current token and says what is wrong with it.
    pub fn error_here(&self, message: &str, label: &str) -> Error {
        self.report(message, label, Place::Token(self.tokens[self.tidx]))
    }

    pub fn error_on_line(&self, message: &str, label: &str, line: i32) -> Error {
        self.report(message, label, Place::Line(line))
    }

    pub fn unexpected_symbol(&self, label: &str) -> Error {
        self.error_here(&format!("unexpected symbol near {}", self.near()), label)
    }

    /// An error about what the last tokens mean rather than how they are written.
    pub fn semantic_error(&self, message: &str) -> Error {
        let line = self.tokens[self.tidx.saturating_sub(1)].line;
        self.reporter.error(message, "", Place::Line(line))
    }

    /// An error about everything from the token at `start` up to the current one.
    pub fn error_since(&self, start: usize, message: &str) -> Error {
        let first = self.tokens[start];
        let end = self.tokens[self.tidx.saturating_sub(1).max(start)].end;

        self.reporter
            .error(message, "", Place::Token(Token { end, ..first }))
    }

    /// An error that points at the last place where `name` was written.
    pub fn name_error(&self, name: StrId, message: &str) -> Error {
        let last = self.tokens[..=self.tidx]
            .iter()
            .rfind(|token| token.str() == Some(name));

        match last {
            Some(token) => self.reporter.error(message, "", Place::Token(*token)),
            None => self.semantic_error(message),
        }
    }

    pub fn text(&self, name: StrId) -> String {
        String::from_utf8_lossy(self.str_bytes(name)).into_owned()
    }

    fn expected(&self, token: i32) -> Error {
        if self.is_comparison_mistake() && (token == TK_DO || token == ch(b')')) {
            return self.unexpected_symbol(COMPARE);
        }

        let (message, label) = match token {
            TK_IN => (
                "expected 'in' to delimit loop iterator",
                "expected 'in' symbol.",
            ),
            TK_DO => (
                "expected 'do' to establish block",
                "you need to replace this with the 'do' symbol.",
            ),
            TK_END => (
                "expected 'end' to terminate block",
                "expected 'end' symbol after or on this line.",
            ),
            TK_NAME => ("expected an identifier", "this needs a name."),
            _ => return self.expected_symbol(&quoted_kind(token)),
        };

        self.error_here(message, label)
    }

    fn expected_symbol(&self, symbol: &str) -> Error {
        self.error_here(
            &format!("{symbol} expected near {}", self.near()),
            "this is invalid syntax.",
        )
    }

    /// Reads the end of `(value)` or of a value in the braces of a text template.
    pub fn close_bracket(&mut self, opening: Token) -> Result<()> {
        if !opening.is_template_brace() {
            return self.check_match(ch(b')'), ch(b'('), opening.line);
        }

        if self.is_comparison_mistake() {
            return Err(self.unexpected_symbol(COMPARE));
        }

        if self.t.token != ch(b')') || !self.t.is_template_brace() {
            return Err(self.expected_symbol("'}'"));
        }

        self.next();
        Ok(())
    }

    fn unmatched(&self, what: i32, who: i32, line: i32) -> Error {
        if line == self.line_number() {
            return self.expected(what);
        }

        let opener = quoted_kind(who);

        let message = match (what, who) {
            (TK_END, TK_ARROW) => {
                format!("missing 'end' to terminate lambda starting on line {line}")
            }
            (TK_END, _) => format!("missing 'end' to terminate {opener} on line {line}"),
            _ => format!(
                "{} expected (to close {opener} on line {line})",
                quoted_kind(what)
            ),
        };

        let last = self.reporter.last_written_line(self.line_number());
        self.error_on_line(&message, "this was the last statement.", last)
    }

    pub fn check_limit(&self, value: i32, limit: i32, what: &str) -> Result<()> {
        if value > limit {
            let start = self.fs_ref().f.linedefined;

            let place = if start == 0 {
                "main function".to_owned()
            } else {
                format!("function at line {start}")
            };

            return Err(
                self.syntax_error(&format!("too many {what} (limit is {limit}) in {place}"))
            );
        }

        Ok(())
    }

    pub fn testnext(&mut self, c: i32) -> bool {
        if self.t.token == c {
            self.next();
            true
        } else {
            false
        }
    }

    pub fn check(&self, c: i32) -> Result<()> {
        if self.t.token != c {
            return Err(self.expected(c));
        }

        Ok(())
    }

    pub fn checknext(&mut self, c: i32) -> Result<()> {
        self.check(c)?;
        self.next();
        Ok(())
    }

    pub fn check_match(&mut self, what: i32, who: i32, line: i32) -> Result<()> {
        if !self.testnext(what) {
            return Err(self.unmatched(what, who, line));
        }

        Ok(())
    }

    pub fn is_name_token(&self, flags: i32) -> bool {
        self.t.token == TK_NAME
            || self.t.is_narrow()
            || ((flags & N_RESERVED_NON_VALUE) != 0 && self.t.is_reserved_non_value())
            || ((flags & N_RESERVED) != 0 && self.t.is_reserved())
            || ((flags & N_OVERRIDABLE) != 0 && self.t.is_overridable())
    }

    pub fn str_checkname(&mut self, flags: i32) -> Result<StrId> {
        if !self.is_name_token(flags) {
            if self.t.is_non_compatible() && self.try_disable_keyword() {
                return self.str_checkname(flags);
            }

            if self.t.is_non_compatible() {
                let found = self.near();
                return Err(self.error_here(
                    &format!("expected a name, found {found}"),
                    &format!("{found} has a different meaning in Pluto, but you can disable this: https://pluto.do/compat"),
                ));
            }

            return Err(self.expected(TK_NAME));
        }

        let name = self.t.str().ok_or_else(|| self.expected(TK_NAME))?;
        self.next();
        Ok(name)
    }

    pub fn codename(&mut self, flags: i32) -> Result<ExpDesc> {
        Ok(ExpDesc::string(self.str_checkname(flags)?))
    }

    pub fn new_typehint(&mut self) -> HintId {
        self.types.alloc(TypeHint::default())
    }

    pub fn local_vardesc(&self, vidx: i32) -> &Vardesc {
        self.local_vardesc_in(self.fs.len() - 1, vidx)
    }

    pub fn local_vardesc_mut(&mut self, vidx: i32) -> &mut Vardesc {
        let first = self.fs_ref().firstlocal;
        &mut self.actvar[(first + vidx) as usize]
    }

    pub fn local_vardesc_in(&self, fsi: usize, vidx: i32) -> &Vardesc {
        &self.actvar[(self.fs[fsi].firstlocal + vidx) as usize]
    }

    fn register_local_var(&mut self, fsi: usize, name: StrId) -> i16 {
        let fs = &mut self.fs[fsi];
        let index = fs.ndebugvars as usize;
        let startpc = fs.pc;
        put(
            &mut fs.f.locvars,
            index,
            LocVar {
                varname: Some(name),
                startpc,
                endpc: 0,
            },
        );
        fs.ndebugvars += 1;
        fs.ndebugvars - 1
    }

    pub fn exp_propagate(&self, e: &ExpDesc, t: &mut TypeHint) {
        t.literal = (e.k == ExpKind::KStr && !e.has_jumps()).then(|| e.strval());

        if e.k == ExpKind::Local {
            let block = self.fs_ref().block();

            if let Some(record) = self.narrowed_hint(e.var_vidx()) {
                let source = self.types.get(record).clone();
                self.types.merge(t, &source);
            } else if let Some(over) = block.var_override_th
                && i32::from(block.var_override_vidx) == e.var_vidx()
            {
                let source = self.types.get(over).clone();
                self.types.merge(t, &source);
            } else {
                let prop = self.local_vardesc(e.var_vidx()).prop;
                let source = self.types.get(prop).clone();
                self.types.merge(t, &source);
            }
        } else if e.k == ExpKind::Const {
            let ty = match self.actvar[e.info() as usize].k {
                Constant::Nil => ValType::Nil,
                Constant::False | Constant::True => ValType::Bool,
                Constant::Int(_) => ValType::Int,
                Constant::Float(_) => ValType::Flt,
                Constant::Str(_) => ValType::Str,
            };

            self.types.emplace_type(t, ty);
        }
    }

    pub fn process_assign(&mut self, vidx: i32, t: &TypeHint, line: i32) {
        let var = self.local_vardesc(vidx).clone();
        let hint = self.types.get(var.hint).clone();
        let hinted = !hint.empty();
        let known_value = !t.empty();
        let incompatible = !self.types.is_compatible_with_hint(&hint, t);

        if hinted && known_value && incompatible {
            self.warn_assignment(var.name, &hint, t, line);
            self.types.hints[var.prop].clear();
        } else {
            self.types.merge_into(var.prop, t);
        }

        let block = self.fs_ref().block();

        if let Some(over) = block.var_override_th
            && i32::from(block.var_override_vidx) == vidx
        {
            self.types.set(over, t.clone());
        }
    }

    pub fn named_type(&mut self, name: StrId) -> HintId {
        if let Some(id) = self.named_types.get(&name) {
            return *id;
        }

        let id = self.new_typehint();
        self.named_types.insert(name, id);
        id
    }

    pub fn global_prop(&mut self, name: StrId) -> HintId {
        if let Some(id) = self.global_props.get(&name) {
            return *id;
        }

        let id = self.new_typehint();
        self.global_props.insert(name, id);
        id
    }

    pub fn reglevel_in(&self, fsi: usize, mut nvar: i32) -> i32 {
        while nvar > 0 {
            nvar -= 1;
            let vd = self.local_vardesc_in(fsi, nvar);

            if vd.in_reg() {
                return i32::from(vd.ridx) + 1;
            }
        }

        0
    }

    pub fn reglevel(&self, nvar: i32) -> i32 {
        self.reglevel_in(self.fs.len() - 1, nvar)
    }

    pub fn nvarstack(&self) -> i32 {
        self.reglevel(i32::from(self.fs_ref().nactvar))
    }

    pub fn local_debug_info(&self, fsi: usize, vidx: i32) -> Option<usize> {
        let vd = self.local_vardesc_in(fsi, vidx);
        vd.in_reg().then_some(vd.pidx as usize)
    }

    pub fn new_varkind(
        &mut self,
        name: StrId,
        kind: u8,
        hint: Option<TypeHint>,
        used: bool,
    ) -> i32 {
        self.new_varkind_on_line(name, kind, hint, used, self.line_number())
    }

    pub fn new_varkind_on_line(
        &mut self,
        name: StrId,
        kind: u8,
        hint: Option<TypeHint>,
        used: bool,
        line: i32,
    ) -> i32 {
        self.warn_shadowing(name, line);
        let hint_id = self.new_typehint();
        let prop = self.new_typehint();

        if let Some(hint) = hint
            && !hint.empty()
        {
            self.types.set(hint_id, hint);
        }

        let slot = self.actvar_n;
        put(
            &mut self.actvar,
            slot,
            Vardesc {
                kind,
                hint: hint_id,
                prop,
                ridx: 0,
                pidx: 0,
                name,
                line,
                used,
                k: Constant::Nil,
            },
        );
        self.actvar_n += 1;
        self.actvar_n as i32 - 1 - self.fs_ref().firstlocal
    }

    pub fn new_localvar(&mut self, name: StrId, hint: Option<TypeHint>) -> i32 {
        self.new_varkind(name, VDKREG, hint, false)
    }

    pub fn new_localvar_literal(&mut self, name: &[u8]) -> i32 {
        let id = self.intern(name);
        self.new_varkind(id, VDKREG, None, true)
    }

    pub fn init_var(&mut self, fsi: usize, e: &mut ExpDesc, vidx: i32) {
        e.f = NO_JUMP;
        e.t = NO_JUMP;
        e.k = ExpKind::Local;
        e.set_var_vidx(vidx);
        let first = self.fs[fsi].firstlocal;
        let vd = &mut self.actvar[(first + vidx) as usize];
        e.set_var_ridx(i32::from(vd.ridx));
        vd.used = true;
    }

    fn read_only_error(&self, e: &ExpDesc) -> Error {
        let name = match e.k {
            ExpKind::Local | ExpKind::VargVar => Some(self.local_vardesc(e.var_vidx()).name),
            ExpKind::Upval => self.fs_ref().f.upvalues[e.info() as usize].name,
            _ => self.tokens[..self.tidx]
                .iter()
                .rev()
                .find(|token| token.token == TK_NAME)
                .and_then(Token::str),
        };

        match name {
            Some(name) => {
                let text = self.text(name);
                self.name_error(
                    name,
                    &format!("attempt to assign to const variable '{text}'"),
                )
            }
            None => self.semantic_error("attempt to assign to const variable"),
        }
    }

    pub fn check_readonly(&mut self, e: &mut ExpDesc) -> Result<()> {
        let readonly = match e.k {
            ExpKind::Const => true,
            ExpKind::Local | ExpKind::VargVar => self.local_vardesc(e.var_vidx()).kind != VDKREG,
            ExpKind::Upval => self.fs_ref().f.upvalues[e.info() as usize].kind != VDKREG,
            ExpKind::VargInd => {
                self.fs().f.need_vatab();
                e.k = ExpKind::Indexed;
                e.ind_ro()
            }
            ExpKind::IndexUp | ExpKind::IndexStr | ExpKind::Indexed => e.ind_ro(),
            _ => false,
        };

        if readonly {
            return Err(self.read_only_error(e));
        }

        Ok(())
    }

    /// Reads an expression that has variables of its own. The ones that the statement around it
    /// has declared but not given a value yet wait until it is read.
    pub fn with_own_variables<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let fs = self.fs_ref();
        let active = (fs.firstlocal + i32::from(fs.nactvar)) as usize;
        let waiting = self.actvar[active..self.actvar_n].to_vec();
        self.actvar_n = active;
        let value = read(self)?;

        for (offset, variable) in waiting.into_iter().enumerate() {
            self.actvar[active + offset] = variable;
            self.actvar_n += 1;
        }

        Ok(value)
    }

    pub fn adjust_local_vars(&mut self, nvars: i32) {
        let fsi = self.fs.len() - 1;
        let first_reg = self.nvarstack();

        for reglevel in (first_reg..).take(nvars.max(0) as usize) {
            let vidx = i32::from(self.fs[fsi].nactvar);
            self.fs[fsi].nactvar += 1;
            let name = self.local_vardesc(vidx).name;
            self.local_vardesc_mut(vidx).ridx = reglevel as u8;
            let pidx = self.register_local_var(fsi, name);
            self.local_vardesc_mut(vidx).pidx = pidx;
        }
    }

    pub fn remove_vars(&mut self, tolevel: i32) {
        let fsi = self.fs.len() - 1;
        let removed = i32::from(self.fs[fsi].nactvar) - tolevel;
        let new_len = (self.actvar_n as i32 - removed) as usize;

        while i32::from(self.fs[fsi].nactvar) > tolevel {
            self.fs[fsi].nactvar -= 1;
            let vidx = i32::from(self.fs[fsi].nactvar);
            self.warn_unused(vidx);

            if let Some(index) = self.local_debug_info(fsi, vidx) {
                let pc = self.fs[fsi].pc;
                self.fs[fsi].f.locvars[index].endpc = pc;
            }
        }

        self.actvar_n = new_len;
    }

    fn search_upvalue(&self, fsi: usize, name: StrId) -> i32 {
        let fs = &self.fs[fsi];
        (0..i32::from(fs.nups))
            .find(|index| fs.f.upvalues[*index as usize].name == Some(name))
            .unwrap_or(-1)
    }

    fn new_upvalue(&mut self, fsi: usize, name: StrId, v: &ExpDesc) -> Result<i32> {
        self.check_limit(i32::from(self.fs[fsi].nups) + 1, 255, "upvalues")?;
        let prev = fsi - 1;

        let up = if v.k == ExpKind::Local {
            let first = self.fs[prev].firstlocal;
            let vd = &mut self.actvar[(first + v.var_vidx()) as usize];
            vd.used = true;

            Upvaldesc {
                name: Some(name),
                instack: true,
                idx: v.var_ridx() as u8,
                kind: vd.kind,
            }
        } else {
            Upvaldesc {
                name: Some(name),
                instack: false,
                idx: v.info() as u8,
                kind: self.fs[prev].f.upvalues[v.info() as usize].kind,
            }
        };

        let fs = &mut self.fs[fsi];
        let index = fs.nups as usize;
        put(&mut fs.f.upvalues, index, up);
        fs.nups += 1;
        Ok(i32::from(fs.nups) - 1)
    }

    fn search_var(&mut self, fsi: usize, name: StrId, var: &mut ExpDesc) -> i32 {
        let nactvar = i32::from(self.fs[fsi].nactvar);
        let first = self.fs[fsi].firstlocal;

        for i in (0..nactvar).rev() {
            let vd = self.actvar[(first + i) as usize].clone();

            if vd.is_global() {
                if vd.name == COLLECTIVE {
                    if var.info() < 0 {
                        var.set_info(first + i);
                    }
                } else if vd.name == name {
                    *var = ExpDesc::new(ExpKind::Global, first + i);
                    return ExpKind::Global as i32;
                } else if var.info() == -1 {
                    var.set_info(-2);
                }
            } else if vd.name == name {
                if vd.kind == RDKCTC {
                    *var = ExpDesc::new(ExpKind::Const, first + i);
                } else if vd.kind == RDKENUM {
                    *var = ExpDesc::new(ExpKind::Enum, 0);

                    if let Constant::Int(value) = vd.k {
                        var.set_ival(value);
                    }
                } else {
                    self.init_var(fsi, var, i);

                    if vd.kind == RDKVAVAR {
                        var.k = ExpKind::VargVar;
                    }
                }

                return var.k as i32;
            }
        }

        -1
    }

    fn mark_upval(&mut self, fsi: usize, level: i32) {
        let fs = &mut self.fs[fsi];
        let mut index = fs.bl.len() - 1;

        while i32::from(fs.bl[index].nactvar) > level {
            index -= 1;
        }

        fs.bl[index].upval = true;
        fs.needclose = true;
    }

    pub fn mark_to_be_closed(&mut self) {
        let fs = self.fs();
        let block = fs.block_mut();
        block.upval = true;
        block.insidetbc = true;
        fs.needclose = true;
    }

    pub fn singlevaraux(
        &mut self,
        fsi: usize,
        name: StrId,
        var: &mut ExpDesc,
        base: bool,
    ) -> Result<()> {
        let v = self.search_var(fsi, name, var);

        if v >= 0 {
            if !base {
                if var.k == ExpKind::VargVar {
                    self.fs[fsi].f.need_vatab();
                    var.k = ExpKind::Local;
                }

                if var.k == ExpKind::Local {
                    self.mark_upval(fsi, var.var_vidx());
                }
            }

            return Ok(());
        }

        let mut idx = self.search_upvalue(fsi, name);

        if idx < 0 {
            if fsi > 0 {
                self.singlevaraux(fsi - 1, name, var, false)?;
            }

            if var.k == ExpKind::Local || var.k == ExpKind::Upval {
                idx = self.new_upvalue(fsi, name, var)?;
            } else {
                return Ok(());
            }
        }

        *var = ExpDesc::new(ExpKind::Upval, idx);
        Ok(())
    }

    pub fn adjust_assign(&mut self, nvars: i32, nexps: i32, e: &mut ExpDesc) -> Result<()> {
        let needed = nvars - nexps;
        self.check_stack(needed)?;

        if e.k.has_multret() || e.k == ExpKind::SafeCall {
            let extra = (needed + 1).max(0);
            self.set_returns(e, extra)?;
        } else {
            if e.k != ExpKind::Void {
                self.exp2nextreg(e)?;
            }

            if needed > 0 {
                let freereg = i32::from(self.fs_ref().freereg);
                self.k_nil(freereg, needed)?;
            }
        }

        if needed > 0 {
            self.reserve_regs(needed)?;
        } else {
            let fs = self.fs();
            fs.freereg = (i32::from(fs.freereg) + needed) as u8;
        }

        Ok(())
    }

    pub fn build_global(&mut self, varname: StrId, var: &mut ExpDesc) -> Result<()> {
        *var = ExpDesc::new(ExpKind::Global, -1);
        let fsi = self.fs.len() - 1;
        let envn = self.envn;
        self.singlevaraux(fsi, envn, var, true)?;

        if var.k == ExpKind::Global {
            let name = self.text(varname);
            return Err(
                self.semantic_error(&format!("_ENV is global when accessing variable '{name}'"))
            );
        }

        self.exp2anyregup(var)?;
        let mut key = ExpDesc::string(varname);
        self.indexed(var, &mut key)
    }

    pub fn build_var(&mut self, varname: StrId, var: &mut ExpDesc, local_only: bool) -> Result<()> {
        *var = ExpDesc::new(ExpKind::Global, -1);
        let fsi = self.fs.len() - 1;
        self.singlevaraux(fsi, varname, var, true)?;

        if var.k == ExpKind::Global && !local_only {
            let info = var.info();

            if info == -2 {
                let name = self.text(varname);
                return Err(self.name_error(varname, &format!("variable '{name}' not declared")));
            }

            if info == -1 {
                self.warn_undeclared(varname);
            }

            self.build_global(varname, var)?;

            if info != -1 && self.actvar[info as usize].kind == GDKCONST {
                var.set_ind_ro(true);
            }
        }

        Ok(())
    }

    pub fn singlevar(&mut self, var: &mut ExpDesc) -> Result<()> {
        let name = self.str_checkname(0)?;
        self.build_var(name, var, false)
    }

    fn close_goto(&mut self, g: usize, label: Labeldesc, bup: bool) -> Result<()> {
        let gt = self.gt[g];

        if gt.nactvar < label.nactvar {
            let variable = match self.local_vardesc(i32::from(gt.nactvar)).name {
                COLLECTIVE => "*".to_owned(),
                name => self.text(name),
            };

            let line = gt.line;

            let jump = match gt.name {
                LabelName::Name(name) => format!("<goto {}>", self.text(name)),
                LabelName::Block(_) => "break or continue".to_owned(),
            };

            return Err(self.semantic_error(&format!(
                "{jump} at line {line} jumps into the scope of '{variable}'"
            )));
        }

        let mut pc = gt.pc;

        if gt.close || (label.nactvar < gt.nactvar && bup) {
            let stklevel = self.reglevel(i32::from(label.nactvar));
            let code = &mut self.fs().f.code;
            code[pc as usize + 1] = code[pc as usize];
            code[pc as usize] = create_abc_k(OP_CLOSE, stklevel, 0, 0, 0);
            pc += 1;
        }

        self.patch_list(pc, label.pc)?;
        self.gt.remove(g);
        Ok(())
    }

    fn find_label(&self, name: LabelName, from: usize) -> Option<Labeldesc> {
        self.label[from..]
            .iter()
            .find(|label| label.name == name)
            .copied()
    }

    fn new_label_entry(&mut self, to_goto: bool, name: LabelName, pc: i32) -> usize {
        let entry = Labeldesc {
            name,
            pc,
            line: self.lastline,
            nactvar: self.fs_ref().nactvar,
            close: false,
        };

        let list = if to_goto {
            &mut self.gt
        } else {
            &mut self.label
        };

        list.push(entry);
        list.len() - 1
    }

    pub fn new_goto_entry(&mut self, name: LabelName) -> Result<usize> {
        let pc = self.jump()?;
        self.code_abc_k(OP_CLOSE, 0, 1, 0, 0)?;
        Ok(self.new_label_entry(true, name, pc))
    }

    pub fn create_label(&mut self, name: LabelName, last: bool) {
        let pc = self.get_label();
        let index = self.new_label_entry(false, name, pc);

        if last {
            self.label[index].nactvar = self.fs_ref().block().nactvar;
        }
    }

    fn solve_gotos(&mut self, bl: &BlockCnt) -> Result<()> {
        let outlevel = self.reglevel(i32::from(bl.nactvar));
        let mut igt = bl.firstgoto as usize;

        while igt < self.gt.len() {
            let gt = self.gt[igt];

            if let Some(label) = self.find_label(gt.name, bl.firstlabel as usize) {
                self.close_goto(igt, label, bl.upval)?;
            } else {
                if bl.upval && self.reglevel(i32::from(gt.nactvar)) > outlevel {
                    self.gt[igt].close = true;
                }

                self.gt[igt].nactvar = bl.nactvar;
                igt += 1;
            }
        }

        self.label.truncate(bl.firstlabel as usize);
        Ok(())
    }

    pub fn enter_block(&mut self, ty: BlockType) -> u32 {
        let id = self.next_block_id;
        self.next_block_id += 1;
        let firstlabel = self.label.len() as i32;
        let firstgoto = self.gt.len() as i32;
        let fs = self.fs();
        let insidetbc = fs.bl.last().is_some_and(|block| block.insidetbc);
        let nactvar = fs.nactvar;
        fs.bl.push(BlockCnt {
            id,
            firstlabel,
            firstgoto,
            nactvar,
            upval: false,
            ty,
            insidetbc,
            var_override_th: None,
            var_override_vidx: 0,
            narrowed: Vec::new(),
            branch_line: None,
            export_symbols: Vec::new(),
            export_types: Vec::new(),
        });
        id
    }

    pub fn leave_block(&mut self) -> Result<()> {
        let bl = self.fs_ref().block().clone();
        let has_previous = self.fs_ref().bl.len() > 1;
        let stklevel = self.reglevel(i32::from(bl.nactvar));

        if has_previous && bl.upval {
            self.code_abc_k(OP_CLOSE, stklevel, 0, 0, 0)?;
        }

        self.fs().freereg = stklevel as u8;
        self.remove_vars(i32::from(bl.nactvar));

        if bl.ty != BlockType::Default {
            self.create_label(LabelName::Block(bl.id), false);
        }

        self.solve_gotos(&bl)?;

        if !has_previous && (bl.firstgoto as usize) < self.gt.len() {
            let jump = self.gt[bl.firstgoto as usize];

            let name = match jump.name {
                LabelName::Name(name) => self.text(name),
                LabelName::Block(_) => "break".to_owned(),
            };

            let line = jump.line;
            return Err(self.error_on_line(
                &format!("no visible label '{name}' for <goto> at line {line}"),
                "",
                line,
            ));
        }

        self.fs().bl.pop();
        self.laststat = TK_EOS;
        Ok(())
    }

    pub fn add_prototype(&mut self) -> usize {
        let fs = self.fs();
        let index = fs.np as usize;
        put(&mut fs.f.p, index, Proto::default());
        fs.np += 1;
        index
    }

    pub fn code_closure(&mut self, v: &mut ExpDesc) -> Result<()> {
        let parent = self.fs.len() - 2;
        let np = self.fs[parent].np;
        let child = self.fs.pop().expect("child function");
        let pc = self.code_abx(OP_CLOSURE, 0, np - 1)?;
        *v = ExpDesc::new(ExpKind::Reloc, pc);
        self.exp2nextreg(v)?;
        self.fs.push(child);
        Ok(())
    }

    pub fn open_func(&mut self, mut f: Proto) {
        f.source = Some(self.source);
        f.maxstacksize = 2;

        let fs = FuncState {
            previousline: f.linedefined,
            firstlocal: self.actvar_n as i32,
            firstlabel: self.label.len() as i32,
            pinnedreg: -1,
            f,
            ..FuncState::default()
        };

        self.fs.push(fs);
        self.enter_block(BlockType::Default);
    }

    pub fn close_func(&mut self) -> Result<Proto> {
        let nvarstack = self.nvarstack();
        self.ret(nvarstack, 0)?;
        self.leave_block()?;
        self.finish()?;
        let mut fs = self.fs.pop().expect("open function");
        let f = &mut fs.f;
        f.code.truncate(fs.pc as usize);
        f.lineinfo.truncate(fs.pc as usize);
        f.abslineinfo.truncate(fs.nabslineinfo as usize);
        f.k.truncate(fs.nk as usize);
        f.p.truncate(fs.np as usize);
        f.locvars.truncate(fs.ndebugvars as usize);
        f.upvalues.truncate(fs.nups as usize);
        Ok(fs.f)
    }

    pub fn block_follow(&mut self, withuntil: bool) -> bool {
        match self.t.token {
            t if t == b'$' as i32 => {
                self.next();
                let result = self.block_follow(withuntil);
                self.prev();
                result
            }
            TK_ELSE | TK_ELSEIF | TK_END | TK_EOS => true,
            TK_UNTIL => withuntil,
            TK_CASE => self.fs_ref().block().ty == BlockType::Arm,
            _ => false,
        }
    }

    pub fn search_loop(&self, ty: BlockType, mut depth: i64) -> Option<u32> {
        for block in self.fs_ref().bl.iter().rev() {
            if block.ty == ty {
                depth -= 1;

                if depth == 0 {
                    return Some(block.id);
                }
            }
        }

        None
    }
}
