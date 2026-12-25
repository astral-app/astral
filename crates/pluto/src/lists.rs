use crate::Result;
use crate::code::BinOpr;
use crate::expdesc::{ExpDesc, ExpKind};
use crate::expr::ch;
use crate::func::BlockType;
use crate::lexer::*;
use crate::opcodes::{NO_JUMP, OP_EQ, OP_LEN, OP_MOVE, OP_SETTABLE};
use crate::parser::Parser;

/// The list that a loop fills, and where the loop keeps what it goes through.
#[derive(Clone, Copy)]
pub struct Filling {
    pub list: i32,
    /// The register of the value a loop with one name was given, whose items the name stands for
    /// when it is a table.
    pub given: Option<i32>,
}

impl Parser<'_> {
    /// `[for user in users if user.bot -> user.name]`: a list of the value for each round.
    pub fn list_expression(&mut self, v: &mut ExpDesc) -> Result<()> {
        self.with_own_variables(|parser| parser.filled_list(v))
    }

    fn filled_list(&mut self, v: &mut ExpDesc) -> Result<()> {
        let line = self.line_number();
        self.next();
        let level = self.nvarstack();
        let (created, _) = self.new_table_cons(v)?;
        let list = v.reg();
        self.set_table_size(created, list, 0, 0);

        self.fs().freereg = level as u8;
        self.enter_block(BlockType::Default);
        self.fs().freereg = (list + 1) as u8;

        for _ in level..=list {
            self.new_localvar_literal(b"(temporary)");
        }

        self.adjust_local_vars(list + 1 - level);
        self.enclosed(|parser| parser.list_loop(list))?;
        self.check_match(ch(b']'), ch(b'['), line)?;
        self.leave_block()?;

        self.fs().freereg = (list + 1) as u8;
        *v = ExpDesc::new(ExpKind::NonReloc, list);
        Ok(())
    }

    /// The part of a list's loop after what it goes through: `if condition -> value`.
    pub fn filled(&mut self, filling: Filling, first: i32) -> Result<()> {
        if let Some(given) = filling.given {
            self.pick_item(given, first)?;
        }

        let mut skipped = NO_JUMP;

        if self.testnext(TK_IF) {
            let mut condition = ExpDesc::default();
            self.expr(&mut condition, None, 0)?;
            let findings = self.findings_of(&condition);
            condition.normalize_false();
            self.go_if_true(&mut condition)?;
            skipped = condition.f;
            self.narrow(&findings.when_true);
        }

        if !self.testnext(TK_ARROW) {
            return Err(self.unexpected_symbol("expected 'if' or '->' and the value of an item."));
        }

        let mut value = ExpDesc::default();
        self.expr(&mut value, None, 0)?;
        self.append(filling.list, &mut value)?;
        self.patch_to_here(skipped)
    }

    /// Puts the item rather than its key into the variable when the loop goes through a table,
    /// which shows in the table being what the loop hands to `next`.
    fn pick_item(&mut self, given: i32, first: i32) -> Result<()> {
        let state = first - 2;
        let item = i32::from(self.fs_ref().freereg);
        self.code_abc_k(OP_MOVE, item, first, 0, 0)?;
        self.code_abc_k(OP_EQ, given, state, 0, 0)?;
        let keeps = self.jump()?;
        self.code_abc_k(OP_MOVE, item, first + 1, 0, 0)?;
        self.patch_to_here(keeps)?;
        self.reserve_regs(1)?;
        self.adjust_local_vars(1);
        Ok(())
    }

    /// Adds a value to the end of the list in a register.
    pub fn append(&mut self, list: i32, value: &mut ExpDesc) -> Result<()> {
        let line = self.lastline;
        let is_constant = self.exp2rk(value)?;
        let place = i32::from(self.fs_ref().freereg);
        self.code_abc_k(OP_LEN, place, list, 0, 0)?;
        self.reserve_regs(1)?;
        let mut end = ExpDesc::new(ExpKind::NonReloc, place);
        self.infix(BinOpr::Add, &mut end)?;
        let mut one = ExpDesc::new(ExpKind::KInt, 0);
        one.set_ival(1);
        self.posfix(BinOpr::Add, &mut end, &mut one, line)?;
        self.exp2nextreg(&mut end)?;
        self.code_abc_k(
            OP_SETTABLE,
            list,
            end.reg(),
            value.info(),
            i32::from(is_constant),
        )?;
        Ok(())
    }

    /// `names[] = value`, after the brackets.
    pub fn append_statement(&mut self, list: i32) -> Result<()> {
        let is_plain = self.t.token == ch(b'=') && self.t.int() == 0;

        if !is_plain {
            return Err(self.unexpected_symbol("expected '=' and the value to add."));
        }

        self.next();
        let mut value = ExpDesc::default();
        self.expr(&mut value, None, 0)?;

        if self.t.token == ch(b',') {
            return Err(self.unexpected_symbol("'[]' adds one value at a time."));
        }

        self.append(list, &mut value)
    }

    /// Where the `]` of a list that fills itself stands, when one starts at `index`.
    pub fn end_of_list(&self, index: usize) -> Option<usize> {
        let is_list = self.tokens.get(index)?.token == ch(b'[')
            && self.tokens.get(index + 1)?.token == TK_FOR;

        if !is_list {
            return None;
        }

        let mut depth = 0;

        for (offset, token) in self.tokens[index..].iter().enumerate() {
            if token.token == ch(b'[') {
                depth += 1;
            } else if token.token == ch(b']') {
                depth -= 1;

                if depth == 0 {
                    return Some(index + offset);
                }
            }
        }

        None
    }

    /// Goes to the end of a list that fills itself, when one starts here.
    pub fn skip_list(&mut self) {
        if let Some(end) = self.end_of_list(self.getpos()) {
            self.setpos(end);
        }
    }
}
