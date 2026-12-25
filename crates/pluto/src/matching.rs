use crate::code::BinOpr;
use crate::expdesc::{ExpDesc, ExpKind};
use crate::expr::{Prop, ch};
use crate::func::{BlockType, LabelName, Narrowed, VDKREG};
use crate::lexer::*;
use crate::opcodes::NO_JUMP;
use crate::parser::{N_RESERVED, Parser};
use crate::strings::StrId;
use crate::{Error, Result};

const ANYTHING: &[u8] = b"_";
const TABLE_KIND: &str = "=t";

/// The variables of one `case`: the names it binds, then one for each table inside a table.
struct Arm {
    names: Vec<StrId>,
    first_variable: i32,
    first_register: i32,
    tables: usize,
    narrowed: Vec<Narrowed>,
}

impl Arm {
    fn count(&self) -> i32 {
        (self.names.len() + self.tables) as i32
    }

    fn position(&self, name: StrId) -> Option<i32> {
        self.names
            .iter()
            .position(|known| *known == name)
            .map(|index| index as i32)
    }

    fn table(&self, depth: usize) -> i32 {
        self.first_register + (self.names.len() + depth) as i32
    }
}

fn register(index: i32) -> ExpDesc {
    ExpDesc::new(ExpKind::NonReloc, index)
}

impl Parser<'_> {
    /// Whether `match` starts a choice between patterns here, instead of naming a variable.
    pub fn is_match(&self) -> bool {
        if self.t.name() != Some(self.matchn) {
            return false;
        }

        let mut depth = 0;
        let mut previous = TK_NAME;
        let mut list_end = 0;

        for (index, token) in self.tokens[self.tidx + 1..].iter().enumerate() {
            let position = self.tidx + 1 + index;

            list_end = self.end_of_list(position).unwrap_or(list_end);

            if position <= list_end {
                previous = token.token;
                continue;
            }

            let is_member = b".:".iter().any(|sign| ch(*sign) == previous);
            let starts_another =
                token.name() == Some(self.matchn) && token.line > self.t.line && !is_member;
            previous = token.token;

            match token.token {
                TK_EOS => return false,
                TK_NAME if depth == 0 && starts_another => return false,
                TK_FUNCTION | TK_IF | TK_REPEAT => depth += 1,
                TK_DO if depth == 0 => {
                    return self
                        .tokens
                        .get(self.tidx + index + 2)
                        .is_some_and(|next| next.token == TK_CASE);
                }
                TK_DO => depth += 1,
                TK_END | TK_UNTIL if depth == 0 => return false,
                TK_END | TK_UNTIL => depth -= 1,
                TK_LOCAL | TK_WHILE | TK_FOR | TK_RETURN | TK_BREAK | TK_GOTO | TK_THEN
                | TK_ELSE | TK_ELSEIF | TK_DBCOLON | TK_SWITCH | TK_PSWITCH
                    if depth == 0 =>
                {
                    return false;
                }
                token if b"({[".iter().any(|open| ch(*open) == token) => {
                    if index == 0 && token == ch(b'[') {
                        return false;
                    }

                    depth += 1;
                }
                token if b")}]".iter().any(|close| ch(*close) == token) => {
                    if depth == 0 {
                        return false;
                    }

                    depth -= 1;
                }
                token if depth == 0 && (token == ch(b'=') || token == ch(b';')) => return false,
                token if index == 0 && b".:,?".iter().any(|sign| ch(*sign) == token) => {
                    return false;
                }
                _ => {}
            }
        }

        false
    }

    /// `match value do case pattern if condition then ... end`: runs the first arm that fits.
    pub fn matchstat(&mut self, line: i32, prop: Option<&mut Prop>) -> Result<()> {
        self.match_arms(line, None, prop)
    }

    /// `match value do case pattern if condition -> value ... end`: the value of the first arm
    /// that fits, or nil.
    pub fn match_expr(&mut self, v: &mut ExpDesc) -> Result<()> {
        self.with_own_variables(|parser| parser.match_value(v))
    }

    fn match_value(&mut self, v: &mut ExpDesc) -> Result<()> {
        let line = self.line_number();
        let target = i32::from(self.fs_ref().freereg);
        let level = self.nvarstack();
        self.k_nil(target, 1)?;
        self.reserve_regs(1)?;

        self.fs().freereg = level as u8;
        self.enter_block(BlockType::Default);
        self.fs().freereg = (target + 1) as u8;

        for _ in level..=target {
            self.new_localvar_literal(b"(temporary)");
        }

        self.adjust_local_vars(target + 1 - level);
        self.match_arms(line, Some(target), None)?;
        self.leave_block()?;

        self.fs().freereg = (target + 1) as u8;
        *v = register(target);
        Ok(())
    }

    fn match_arms(
        &mut self,
        line: i32,
        target: Option<i32>,
        mut prop: Option<&mut Prop>,
    ) -> Result<()> {
        self.next();
        let whole = self.enter_block(BlockType::Match);
        let mut subject = ExpDesc::default();
        self.header(|parser| parser.expr(&mut subject, None, 0))?;
        self.exp2nextreg(&mut subject)?;
        let subject = subject.reg();
        self.new_localvar_literal(b"(match)");
        self.adjust_local_vars(1);
        self.checknext(TK_DO)?;

        while self.t.token == TK_CASE {
            self.match_arm(whole, subject, target, prop.as_deref_mut())?;
        }

        if !self.testnext(TK_END) {
            return Err(self.error_here(
                &format!("missing 'end' to terminate 'match' on line {line}"),
                "expected 'case' or 'end'.",
            ));
        }

        self.leave_block()
    }

    fn match_arm(
        &mut self,
        whole: u32,
        subject: i32,
        target: Option<i32>,
        prop: Option<&mut Prop>,
    ) -> Result<()> {
        self.next();
        self.enter_block(BlockType::Arm);
        let mut arm = self.declare_arm()?;
        let mut matched = NO_JUMP;
        let mut failed = NO_JUMP;

        loop {
            self.pattern(&mut arm, subject, &mut failed)?;

            if !self.testnext(ch(b',')) {
                break;
            }

            let jump = self.jump()?;
            self.concat_jumps(&mut matched, jump)?;
            self.patch_to_here(failed)?;
            failed = NO_JUMP;

            if arm.count() > 0 {
                self.k_nil(arm.first_register, arm.count())?;
            }
        }

        let has_alternatives = matched != NO_JUMP;
        self.patch_to_here(matched)?;

        if !has_alternatives {
            self.narrow(&arm.narrowed);
        }

        let has_condition = self.testnext(TK_IF);

        if has_condition {
            let mut condition = ExpDesc::default();
            self.expr(&mut condition, None, 0)?;
            let findings = self.findings_of(&condition);
            self.require(condition, &mut failed)?;
            self.narrow(&findings.when_true);
        }

        self.match_result(target, has_condition, prop)?;

        if self.t.token == TK_CASE {
            self.new_goto_entry(LabelName::Block(whole))?;
        }

        self.patch_to_here(failed)?;
        self.leave_block()
    }

    /// The part of an arm after its pattern: `then` and statements, or `->` and the value of a
    /// `match` that gives one.
    fn match_result(
        &mut self,
        target: Option<i32>,
        has_condition: bool,
        prop: Option<&mut Prop>,
    ) -> Result<()> {
        let (opening, other) = match target {
            Some(_) => (TK_ARROW, TK_THEN),
            None => (TK_THEN, TK_ARROW),
        };

        if !self.testnext(opening) {
            let expected = match (target.is_some(), self.t.token == other, has_condition) {
                (true, true, _) => "a 'match' that gives a value takes '->' here.",
                (false, true, _) => "a 'match' takes 'then' here, unless it gives a value.",
                (true, _, true) => "expected '->' after the condition.",
                (true, _, false) => "expected 'if' or '->' after the pattern.",
                (false, _, true) => "expected 'then' after the condition.",
                (false, _, false) => "expected 'if' or 'then' after the pattern.",
            };

            return Err(self.unexpected_symbol(expected));
        }

        let Some(target) = target else {
            self.laststat = TK_EOS;
            return self.statlist(prop);
        };

        let mut value = ExpDesc::default();
        self.enclosed(|parser| parser.expr(&mut value, None, 0))?;
        self.exp2reg(&mut value, target)
    }

    fn declare_arm(&mut self) -> Result<Arm> {
        let start = self.getpos();
        let mut names = Vec::new();
        let mut tables = 0;

        while !matches!(self.t.token, TK_THEN | TK_ARROW | TK_IF | TK_EOS) {
            if self.t.token == ch(b'{') {
                self.pattern_names(&mut names, &mut tables, 0)?;
            } else {
                self.skip_pattern_value();
            }

            if !self.testnext(ch(b',')) {
                break;
            }
        }

        self.setpos(start);

        let mut arm = Arm {
            names,
            first_variable: 0,
            first_register: self.nvarstack(),
            tables,
            narrowed: Vec::new(),
        };

        for (index, name) in arm.names.clone().into_iter().enumerate() {
            let variable = self.new_varkind(name, VDKREG, None, true);

            if index == 0 {
                arm.first_variable = variable;
            }
        }

        for _ in 0..arm.tables {
            self.new_localvar_literal(b"(shape)");
        }

        if arm.count() > 0 {
            let mut nothing = ExpDesc::new(ExpKind::Void, 0);
            self.adjust_assign(arm.count(), 0, &mut nothing)?;
            self.adjust_local_vars(arm.count());
        }

        Ok(arm)
    }

    fn pattern_names(
        &mut self,
        names: &mut Vec<StrId>,
        tables: &mut usize,
        depth: usize,
    ) -> Result<()> {
        *tables = (*tables).max(depth);
        self.next();

        while self.t.token != ch(b'}') && self.t.token != TK_EOS {
            let name = self.t.str();

            if self.lookahead() == ch(b'=') {
                self.next();
                self.next();

                if self.t.token == ch(b'{') {
                    self.nested(|parser| parser.pattern_names(names, tables, depth + 1))?;
                } else {
                    self.skip_pattern_value();
                }
            } else {
                if let Some(name) = name.filter(|name| !names.contains(name)) {
                    names.push(name);
                }

                self.skip_pattern_value();
            }

            if !self.testnext(ch(b',')) && !self.testnext(ch(b';')) {
                break;
            }
        }

        self.testnext(ch(b'}'));
        Ok(())
    }

    fn skip_pattern_value(&mut self) {
        let mut depth = 0;

        while self.t.token != TK_EOS {
            self.skip_list();
            let token = self.t.token;
            let closes = b")}]".iter().any(|close| ch(*close) == token);
            let ends = closes
                || token == ch(b',')
                || token == ch(b';')
                || matches!(token, TK_THEN | TK_ARROW | TK_IF);

            if depth == 0 && ends {
                return;
            }

            if closes {
                depth -= 1;
            } else if b"({[".iter().any(|open| ch(*open) == token) {
                depth += 1;
            }

            self.next();
        }
    }

    fn pattern(&mut self, arm: &mut Arm, subject: i32, failed: &mut i32) -> Result<()> {
        let is_anything = self.t.name().map(|name| self.str_bytes(name)) == Some(ANYTHING)
            && (matches!(self.lookahead(), TK_THEN | TK_ARROW | TK_IF)
                || self.lookahead() == ch(b','));

        if is_anything {
            self.next();
            return Ok(());
        }

        if self.t.token == ch(b'{') {
            return self.table_pattern(arm, subject, 0, failed);
        }

        if self.is_type_test() {
            self.pattern_type(subject, failed)?;
            return Ok(());
        }

        if matches!(self.t.token, TK_THEN | TK_ARROW) {
            return Err(self.unexpected_symbol("a case needs a pattern."));
        }

        self.equal_pattern(register(subject), failed)
    }

    fn table_pattern(
        &mut self,
        arm: &mut Arm,
        table: i32,
        depth: usize,
        failed: &mut i32,
    ) -> Result<()> {
        let line = self.line_number();
        self.next();
        let mut is_table = register(table);
        self.kind_test(&mut is_table, TABLE_KIND)?;
        self.require(is_table, failed)?;

        while self.t.token != ch(b'}') {
            let field = self.str_checkname(N_RESERVED)?;
            let mut value = register(table);
            let mut key = ExpDesc::string(field);
            self.indexed(&mut value, &mut key)?;

            if self.testnext(ch(b'=')) {
                if self.t.token == ch(b'{') {
                    let inner = arm.table(depth);
                    self.exp2reg(&mut value, inner)?;
                    self.nested(|parser| parser.table_pattern(arm, inner, depth + 1, failed))?;
                } else {
                    self.equal_pattern(value, failed)?;
                }
            } else {
                self.bound_field(arm, field, value, failed)?;
            }

            if !self.testnext(ch(b',')) && !self.testnext(ch(b';')) {
                break;
            }
        }

        self.check_match(ch(b'}'), ch(b'{'), line)
    }

    fn bound_field(
        &mut self,
        arm: &mut Arm,
        field: StrId,
        mut value: ExpDesc,
        failed: &mut i32,
    ) -> Result<()> {
        let is_whole = self.is_type_test()
            || self.t.token == ch(b',')
            || self.t.token == ch(b';')
            || self.t.token == ch(b'}');
        let position = arm.position(field).filter(|_| is_whole);

        let Some(position) = position else {
            return Err(self.not_a_field(field));
        };

        let target = arm.first_register + position;
        self.exp2reg(&mut value, target)?;

        if self.is_type_test() {
            if let Some(record) = self.pattern_type(target, failed)? {
                arm.narrowed.push(Narrowed {
                    variable: arm.first_variable + position,
                    record,
                });
            }

            return Ok(());
        }

        let line = self.line_number();
        let mut found = register(target);
        self.infix(BinOpr::Ne, &mut found)?;
        let mut nothing = ExpDesc::new(ExpKind::Nil, 0);
        self.posfix(BinOpr::Ne, &mut found, &mut nothing, line)?;
        self.require(found, failed)
    }

    fn not_a_field(&self, field: StrId) -> Error {
        let field = self.text(field);

        self.error_here(
            &format!("'{field}' starts a field that is no pattern"),
            &format!(
                "write '{field}', '{field} = value', '{field} = {{ ... }}' or '{field} is type'."
            ),
        )
    }

    fn pattern_type(&mut self, value: i32, failed: &mut i32) -> Result<Option<StrId>> {
        let mut tested = register(value);
        let record = self.type_test(&mut tested)?;
        self.require(tested, failed)?;

        Ok(record)
    }

    fn equal_pattern(&mut self, mut value: ExpDesc, failed: &mut i32) -> Result<()> {
        let line = self.line_number();
        self.infix(BinOpr::Eq, &mut value)?;
        let mut wanted = ExpDesc::default();
        self.expr(&mut wanted, None, 0)?;
        self.posfix(BinOpr::Eq, &mut value, &mut wanted, line)?;
        self.require(value, failed)
    }

    /// Goes on when `condition` holds, and otherwise jumps along with `failed`.
    fn require(&mut self, mut condition: ExpDesc, failed: &mut i32) -> Result<()> {
        condition.normalize_false();
        self.go_if_true(&mut condition)?;
        self.concat_jumps(failed, condition.f)?;
        let level = self.nvarstack() as u8;
        self.fs().freereg = level;

        Ok(())
    }
}
