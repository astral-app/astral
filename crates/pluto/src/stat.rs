use crate::code::BinOpr;
use crate::expdesc::{ExpDesc, ExpKind};
use crate::expr::{E_TARGET, E_WALRUS, Prop, UnpackedParameter, binopr, ch};

use crate::func::{
    BlockType, COLLECTIVE, GDKCONST, GDKREG, LabelName, Narrowed, RDKCONST, RDKCTC, RDKENUM,
    RDKTOCLOSE, VDKREG,
};

use crate::lexer::*;
use crate::lists::Filling;
use crate::opcodes::*;
use crate::operators::COMPARE;
use crate::parser::{KeywordState, N_OVERRIDABLE, N_RESERVED, Parser};
use crate::proto::{Constant, Upvaldesc};
use crate::report::Place;
use crate::strings::StrId;
use crate::types::{MAX_TYPED_RETURNS, TDN_NOINFO, TypeHint, ValType};
use crate::warnings::WarningKind;
use crate::{Error, Result};

pub const GUARD_STAYS: &str =
    "the 'else' of a local has to leave with 'return', 'break', 'continue', 'goto' or 'error'";

/// What a loop does each time.
enum Rounds<'p> {
    Block(Option<&'p mut Prop>),
    Filling(Filling),
}

impl Parser<'_> {
    pub fn statlist(&mut self, mut prop: Option<&mut Prop>) -> Result<()> {
        let mut ret = false;
        self.last_statement = None;

        while !self.block_follow(true) {
            ret = self.t.token == TK_RETURN;
            let start = self.getpos();
            let mut local = Prop::default();
            self.statement(Some(&mut local))?;
            self.last_statement = Some(start);

            if let Some(prop) = prop.as_deref_mut()
                && local.n != TDN_NOINFO
            {
                if local.n > prop.n {
                    prop.n = local.n;
                }

                for i in 0..local.n as usize {
                    let source = local.h[i].clone();
                    self.types.merge(&mut prop.h[i], &source);
                }
            }

            if ret {
                break;
            }
        }

        if self.fs_ref().block().export_symbols.is_empty() {
            return Ok(());
        }

        if ret {
            self.prev();
            return Err(self.syntax_error("'export' used but body already returns something"));
        }

        self.return_exports()
    }

    fn return_exports(&mut self) -> Result<()> {
        let symbols = std::mem::take(&mut self.fs().block_mut().export_symbols);
        let types = std::mem::take(&mut self.fs().block_mut().export_types);
        let mut table = ExpDesc::default();
        self.new_symbol_table(&mut table, &symbols, &types)?;
        let mut tablib = ExpDesc::default();
        let name = self.intern(b"table");
        self.build_var(name, &mut tablib, false)?;
        self.exp2anyregup(&mut tablib)?;
        let mut key = ExpDesc::string(self.intern(b"freeze"));
        self.indexed(&mut tablib, &mut key)?;
        self.exp2nextreg(&mut tablib)?;
        let mut cond = tablib;
        self.go_if_true(&mut cond)?;
        let base = tablib.reg();
        self.code_abc_k(OP_MOVE, base + 1, table.reg(), 0, 0)?;
        self.code_abc_k(OP_CALL, base, 2, 1, 0)?;
        let line = self.line_number();
        self.fix_line(line);
        self.patch_to_here(cond.f)?;
        let reg = self.exp2anyreg(&mut table)?;
        self.ret(reg, 1)
    }

    pub fn cond(&mut self, for_while_loop: bool) -> Result<i32> {
        let mut v = ExpDesc::default();
        self.used_walrus = false;
        self.expr(&mut v, None, if for_while_loop { E_WALRUS } else { 0 })?;
        v.normalize_false();
        self.go_if_true(&mut v)?;
        Ok(v.f)
    }

    fn check_conflict(&mut self, lhs: &mut [ExpDesc], v: &ExpDesc) -> Result<()> {
        let extra = i32::from(self.fs_ref().freereg);
        let mut conflict = false;

        for lh in lhs.iter_mut().rev() {
            if !lh.k.is_indexed() {
                continue;
            }

            if lh.k == ExpKind::IndexUp {
                if v.k == ExpKind::Upval && lh.ind_t() == v.info() {
                    conflict = true;
                    lh.k = ExpKind::IndexStr;
                    lh.set_ind_t(extra);
                }
            } else {
                if v.k == ExpKind::Local && lh.ind_t() == v.var_ridx() {
                    conflict = true;
                    lh.set_ind_t(extra);
                }

                if lh.k == ExpKind::Indexed && v.k == ExpKind::Local && lh.ind_idx() == v.var_ridx()
                {
                    conflict = true;
                    lh.set_ind_idx(extra);
                }
            }
        }

        if conflict {
            if v.k == ExpKind::Local {
                self.code_abc_k(OP_MOVE, extra, v.var_ridx(), 0, 0)?;
            } else {
                self.code_abc_k(OP_GETUPVAL, extra, v.info(), 0, 0)?;
            }

            self.reserve_regs(1)?;
        }

        Ok(())
    }

    fn compound_ipow(&mut self, v: &ExpDesc, mut e: ExpDesc, line: i32) -> Result<()> {
        let complex = v.k != ExpKind::Local;

        if complex {
            let regs = i32::from(self.fs_ref().freereg) - self.nvarstack();
            self.discharge_vars(&mut e)?;
            self.reserve_regs(regs)?;
        }

        let mut func = ExpDesc::default();
        self.builtin_operator(b"Pluto_operator_ipow", &mut func)?;
        self.prep_call_first_arg(&mut e, &mut func)?;
        let mut v2 = ExpDesc::default();
        self.expr(&mut v2, None, 0)?;
        self.exp2nextreg(&mut v2)?;
        let base = e.info();
        let nparams = i32::from(self.fs_ref().freereg) - (base + 1);
        let pc = self.code_abc_k(OP_CALL, base, nparams + 1, 2, 0)?;
        e = ExpDesc::new(ExpKind::Call, pc);
        self.fix_line(line);
        self.fs().freereg = (base + 1) as u8;

        if complex {
            self.exp2nextreg(&mut e)?;
        }

        self.set_one_ret(&mut e);
        self.store_var(v, &mut e)
    }

    fn compound_assign(&mut self, v: &ExpDesc, op: BinOpr) -> Result<()> {
        self.next();
        let line = self.line_number();
        let mut e = *v;
        let mut v2 = ExpDesc::default();

        if op == BinOpr::IPow {
            return self.compound_ipow(v, e, line);
        }

        if v.k != ExpKind::Local {
            let regs = i32::from(self.fs_ref().freereg) - self.nvarstack();
            self.discharge_vars(&mut e)?;
            self.reserve_regs(regs)?;
            self.infix(op, &mut e)?;
            self.expr(&mut v2, None, 0)?;
            self.posfix(op, &mut e, &mut v2, line)?;
            self.exp2nextreg(&mut e)?;
        } else {
            self.infix(op, &mut e)?;
            self.expr(&mut v2, None, 0)?;
            self.posfix(op, &mut e, &mut v2, line)?;
        }

        self.set_one_ret(&mut e);
        self.store_var(v, &mut e)
    }

    fn store_var_top(&mut self, var: &ExpDesc) -> Result<()> {
        let freereg = i32::from(self.fs_ref().freereg);
        let mut e = ExpDesc::new(ExpKind::NonReloc, freereg - 1);
        self.store_var(var, &mut e)
    }

    fn restassign(&mut self, lhs: &mut Vec<ExpDesc>) -> Result<()> {
        let line = self.line_number();
        let nvars = lhs.len() as i32;
        let mut last = *lhs.last().expect("assignment target");

        if !last.k.is_var() {
            return Err(self.syntax_error("syntax error"));
        }

        self.check_readonly(&mut last)?;
        *lhs.last_mut().expect("assignment target") = last;

        if self.testnext(ch(b',')) {
            let mut nv = ExpDesc::default();
            self.suffixedexp(&mut nv, 0, None)?;

            if !nv.k.is_indexed() {
                self.check_conflict(lhs, &nv)?;
            }

            lhs.push(nv);
            self.nested(|parser| parser.restassign(lhs))?;
            lhs.pop();
        } else {
            if self.t.token != TK_NE {
                self.check(ch(b'='))?;
            }

            let compound = if self.t.token == TK_NE {
                BinOpr::BXor
            } else {
                binopr(self.t.int() as i32)
            };

            if compound != BinOpr::None {
                if nvars != 1 {
                    return Err(self.syntax_error("unsupported tuple assignment"));
                }

                return self.compound_assign(&last, compound);
            }

            self.next();
            let mut prop = Prop::default();
            let mut e = ExpDesc::default();
            let nexps = self.explist(&mut e, Some(&mut prop))?;

            if nexps != nvars {
                self.adjust_assign(nvars, nexps, &mut e)?;
            } else {
                self.set_one_ret(&mut e);

                if last.k == ExpKind::IndexUp
                    && let Some(crate::proto::Constant::Str(key)) =
                        self.fs_ref().f.k.get(last.ind_idx() as usize).copied()
                {
                    let id = self.global_prop(key);
                    self.types.merge_into(id, &prop.h[0]);
                }

                if last.k.is_indexed()
                    && let Some(declared) = last.hint
                {
                    let field = self.written_field(&last);
                    self.check_field_value(field, declared, &prop.h[0])?;
                }

                if last.k == ExpKind::Local {
                    let mut hint = prop.h[0].clone();
                    self.exp_propagate(&e, &mut hint);
                    self.process_assign(last.var_vidx(), &hint, line);
                }

                return self.store_var(&last, &mut e);
            }
        }

        let target = *lhs.last().expect("assignment target");
        self.store_var_top(&target)
    }

    fn labelstat(&mut self, name: crate::strings::StrId) -> Result<()> {
        self.checknext(TK_DBCOLON)?;

        while self.t.token == ch(b';') || self.t.token == TK_DBCOLON {
            self.statement(None)?;
        }

        let from = self.fs_ref().firstlabel as usize;

        if self.label[from..]
            .iter()
            .any(|label| label.name == LabelName::Name(name))
        {
            let text = self.text(name);
            return Err(self.name_error(name, &format!("label '{text}' already defined")));
        }

        let last = self.block_follow(false);
        self.create_label(LabelName::Name(name), last);
        Ok(())
    }

    fn whilestat(&mut self, line: i32) -> Result<()> {
        self.next();
        let whileinit = self.get_label();
        self.enter_block(BlockType::Break);
        self.enter_block(BlockType::Continue);
        let condexit = self.header(|parser| parser.cond(true))?;
        self.checknext(TK_DO)?;
        self.statlist(None)?;
        self.leave_block()?;
        self.jump_to(whileinit)?;
        self.check_match(TK_END, TK_WHILE, line)?;
        self.leave_block()?;
        self.patch_to_here(condexit)
    }

    fn repeatstat(&mut self) -> Result<()> {
        let repeat_init = self.get_label();
        self.enter_block(BlockType::Break);
        let inner = self.enter_block(BlockType::Continue);
        self.next();
        self.statlist(None)?;
        self.create_label(LabelName::Block(inner), false);
        self.fs().block_mut().ty = BlockType::Default;
        self.checknext(TK_UNTIL)?;
        let mut condexit = self.cond(false)?;
        let block = self.fs_ref().block().clone();

        if block.upval {
            let exit = self.jump()?;
            self.patch_to_here(condexit)?;
            let level = self.reglevel(i32::from(block.nactvar));
            self.code_abc_k(OP_CLOSE, level, 0, 0, 0)?;
            condexit = self.jump()?;
            self.patch_to_here(exit)?;
        }

        self.patch_list(condexit, repeat_init)?;
        self.leave_block()?;
        self.leave_block()
    }

    fn exp1(&mut self) -> Result<()> {
        let mut e = ExpDesc::default();
        self.expr(&mut e, None, 0)?;
        self.exp2nextreg(&mut e)
    }

    fn fix_for_jump(&mut self, pc: i32, dest: i32, back: bool) -> Result<()> {
        let mut offset = dest - (pc + 1);

        if back {
            offset = -offset;
        }

        if offset > MAXARG_BX {
            return Err(self.syntax_error("control structure too long"));
        }

        let code = &mut self.fs().f.code[pc as usize];
        set_bx(code, offset);
        Ok(())
    }

    fn forbody(
        &mut self,
        base: i32,
        line: i32,
        nvars: i32,
        isgen: bool,
        rounds: Rounds,
    ) -> Result<()> {
        if matches!(rounds, Rounds::Block(_)) {
            self.checknext(TK_DO)?;
        }

        let prep = self.code_abx(if isgen { OP_TFORPREP } else { OP_FORPREP }, base, 0)?;
        self.fs().freereg -= 1;
        self.enter_block(BlockType::Continue);
        self.adjust_local_vars(nvars);
        self.reserve_regs(nvars)?;

        match rounds {
            Rounds::Block(prop) => self.block(prop)?,
            Rounds::Filling(filling) => self.filled(filling, base + if isgen { 3 } else { 2 })?,
        }

        self.leave_block()?;
        let here = self.get_label();
        self.fix_for_jump(prep, here, false)?;

        if isgen {
            self.code_abc_k(OP_TFORCALL, base, 0, nvars, 0)?;
            self.fix_line(line);
        }

        let endfor = self.code_abx(if isgen { OP_TFORLOOP } else { OP_FORLOOP }, base, 0)?;
        self.fix_for_jump(endfor, prep + 1, true)?;
        self.fix_line(line);
        Ok(())
    }

    fn fornum(&mut self, varname: crate::strings::StrId, rounds: Rounds, line: i32) -> Result<()> {
        let base = i32::from(self.fs_ref().freereg);
        self.new_localvar_literal(b"(for state)");
        self.new_localvar_literal(b"(for state)");
        self.new_varkind(varname, RDKCONST, None, false);
        self.checknext(ch(b'='))?;
        self.header(Self::exp1)?;
        self.checknext(ch(b','))?;
        self.header(Self::exp1)?;

        if self.testnext(ch(b',')) {
            self.header(Self::exp1)?;
        } else {
            let freereg = i32::from(self.fs_ref().freereg);
            self.k_int(freereg, 1)?;
            self.reserve_regs(1)?;
        }

        self.adjust_local_vars(2);
        self.forbody(base, line, 1, false, rounds)
    }

    fn forlist(&mut self, indexname: crate::strings::StrId, mut rounds: Rounds) -> Result<()> {
        let mut nvars = 4;
        let picks = matches!(rounds, Rounds::Filling(_)) && self.t.token == TK_IN;

        if picks {
            self.keep_given(&mut rounds)?;
        }

        let base = i32::from(self.fs_ref().freereg);
        self.new_localvar_literal(b"(for state)");
        self.new_localvar_literal(b"(for state)");
        self.new_localvar_literal(b"(for state)");

        if picks {
            self.new_localvar_literal(b"(for state)");
            self.new_localvar_literal(b"(for state)");
            self.new_varkind(indexname, RDKCONST, None, false);
            nvars += 1;
        } else {
            self.new_varkind(indexname, RDKCONST, None, false);
        }

        while self.testnext(ch(b',')) {
            let name = self.str_checkname(0)?;
            self.new_localvar(name, None);
            nvars += 1;
        }

        self.checknext(TK_IN)?;
        let line = self.line_number();
        let mut e = ExpDesc::default();
        let nexps = self.header(|parser| parser.explist(&mut e, None))?;
        self.adjust_assign(4, nexps, &mut e)?;

        if let Rounds::Filling(Filling {
            given: Some(given), ..
        }) = rounds
        {
            self.code_abc_k(OP_MOVE, given, base, 0, 0)?;
        }

        self.adjust_local_vars(3);
        self.mark_to_be_closed();
        self.check_stack(2)?;
        self.forbody(base, line, nvars - 3, true, rounds)
    }

    /// Keeps what a loop with one name goes through, to tell later whether it is a table.
    fn keep_given(&mut self, rounds: &mut Rounds) -> Result<()> {
        if let Rounds::Filling(filling) = rounds {
            filling.given = Some(i32::from(self.fs_ref().freereg));
            self.new_localvar_literal(b"(for state)");
            self.reserve_regs(1)?;
            self.adjust_local_vars(1);
        }

        Ok(())
    }

    fn forvlist(&mut self, rounds: Rounds) -> Result<()> {
        let nvars = 5;
        let base = i32::from(self.fs_ref().freereg);
        self.new_localvar_literal(b"(for state)");
        self.new_localvar_literal(b"(for state)");
        self.new_localvar_literal(b"(for state)");
        let state = self.intern(b"(for state)");
        self.new_varkind(state, RDKCONST, None, false);
        let vidx = self.new_localvar(state, None);
        let line = self.line_number();
        let mut e = ExpDesc::default();
        let nexps = self.header(|parser| parser.explist(&mut e, None))?;
        self.adjust_assign(4, nexps, &mut e)?;
        self.adjust_local_vars(3);
        self.mark_to_be_closed();
        self.check_stack(2)?;
        self.checknext(TK_AS)?;
        let name = self.str_checkname(0)?;
        self.warn_shadowing(name, line);
        self.local_vardesc_mut(vidx).name = name;
        self.forbody(base, line, nvars - 3, true, rounds)
    }

    fn forstat(&mut self, line: i32, prop: Option<&mut Prop>) -> Result<()> {
        self.enter_block(BlockType::Break);
        self.next();
        self.loop_clause(line, Rounds::Block(prop))?;
        self.check_match(TK_END, TK_FOR, line)?;
        self.leave_block()
    }

    /// The loop of a list that fills itself, from its `for` to the value.
    pub fn list_loop(&mut self, list: i32) -> Result<()> {
        let line = self.line_number();
        self.enter_block(BlockType::Break);
        self.next();
        self.loop_clause(line, Rounds::Filling(Filling { list, given: None }))?;
        self.leave_block()
    }

    fn loop_clause(&mut self, line: i32, rounds: Rounds) -> Result<()> {
        let ahead = self.lookahead();

        if ahead == ch(b'=') {
            let varname = self.str_checkname(0)?;
            self.fornum(varname, rounds, line)
        } else if ahead == ch(b',') || ahead == TK_IN {
            let varname = self.str_checkname(0)?;
            self.forlist(varname, rounds)
        } else {
            self.forvlist(rounds)
        }
    }

    fn type_filter(&self, name: &[u8]) -> ValType {
        match name {
            b"nil" => ValType::Nil,
            b"boolean" => ValType::Bool,
            b"number" => ValType::Number,
            b"string" => ValType::Str,
            b"table" => ValType::Table,
            b"function" => ValType::Func,
            _ => ValType::None,
        }
    }

    fn type_narrowing(&mut self) -> Result<Option<(crate::types::HintId, u16)>> {
        let mut result = None;
        let is_type_call =
            self.t.token == TK_NAME && self.t.str().is_some_and(|id| self.str_bytes(id) == b"type");

        if !is_type_call {
            return Ok(None);
        }

        self.next();

        if self.testnext(ch(b'(')) {
            if self.is_name_token(0) {
                let mut var = ExpDesc::default();
                self.singlevar(&mut var)?;

                if var.k == ExpKind::Local && self.testnext(ch(b')')) {
                    let iseq = self.t.token == TK_EQ;

                    let matched = if iseq {
                        self.next();
                        true
                    } else {
                        self.testnext(TK_NE) || self.testnext(TK_NE2)
                    };

                    if matched {
                        if self.t.token == TK_STRING {
                            let name = self
                                .t
                                .str()
                                .map(|id| self.str_bytes(id).to_vec())
                                .unwrap_or_default();
                            let filter = self.type_filter(&name);

                            if filter != ValType::None {
                                let vidx = var.var_vidx();
                                let prop = self.local_vardesc(vidx).prop;
                                let current = self.types.get(prop).clone();

                                if !current.empty() {
                                    let mut narrowed = TypeHint::default();

                                    for desc in current.descs.iter() {
                                        let keep = if iseq {
                                            desc.ty == filter
                                        } else {
                                            desc.ty != ValType::None && desc.ty != filter
                                        };

                                        if keep {
                                            self.types.emplace(&mut narrowed, desc.clone());
                                        }
                                    }

                                    result = Some((self.types.alloc(narrowed), vidx as u16));
                                } else if iseq {
                                    let mut narrowed = TypeHint::default();
                                    self.types.emplace_type(&mut narrowed, filter);
                                    result = Some((self.types.alloc(narrowed), vidx as u16));
                                }
                            }
                        }

                        self.prev();
                    }

                    self.prev();
                }

                self.prev();
            }

            self.prev();
        }

        self.prev();
        Ok(result)
    }

    /// Returns what holds when the condition is false, and whether its block runs into what follows.
    fn test_then_block(
        &mut self,
        escapelist: &mut i32,
        prop: Option<&mut Prop>,
    ) -> Result<(Vec<Narrowed>, bool)> {
        let line = self.line_number();
        self.next();
        let narrowing = self.type_narrowing()?;
        self.used_walrus = false;
        let mut v = ExpDesc::default();
        self.header(|parser| parser.expr(&mut v, None, E_WALRUS))?;
        let findings = self.findings_of(&v);
        v.normalize_false();
        self.go_if_true(&mut v)?;
        let condtrue = v.f;

        if self.is_always_false(&v, false) {
            let line = self.line_number();
            self.warn(
                WarningKind::UnreachableCode,
                line,
                "unreachable code: this condition will never be truthy".into(),
            );
        }

        if !self.testnext(TK_THEN) && !self.testnext(TK_DO) {
            return Err(self.unexpected_symbol(if self.is_comparison_mistake() {
                COMPARE
            } else {
                "expected 'then' or 'do' to open the block"
            }));
        }

        self.enter_block(BlockType::Default);
        self.fs().block_mut().branch_line = Some(line);

        if let Some((hint, vidx)) = narrowing {
            let block = self.fs().block_mut();
            block.var_override_th = Some(hint);
            block.var_override_vidx = vidx;
        }

        self.narrow(&findings.when_true);
        self.laststat = TK_EOS;
        self.statlist(prop)?;
        let runs_on = !matches!(
            self.laststat,
            TK_RETURN | TK_BREAK | TK_GOTO | TK_CONTINUE | TK_PCONTINUE
        );
        self.leave_block()?;

        if self.t.token == TK_ELSE || self.t.token == TK_ELSEIF {
            let jump = self.jump()?;
            self.concat_jumps(escapelist, jump)?;
        }

        self.patch_to_here(condtrue)?;
        Ok((findings.when_false, runs_on))
    }

    fn ifstat(&mut self, line: i32, mut prop: Option<&mut Prop>) -> Result<()> {
        self.enter_block(BlockType::Default);
        let mut escapelist = NO_JUMP;
        let (mut otherwise, mut runs_on) =
            self.test_then_block(&mut escapelist, prop.as_deref_mut())?;

        while self.t.token == TK_ELSEIF {
            self.leave_block()?;
            self.enter_block(BlockType::Default);
            self.narrow(&otherwise);
            let (more, also_runs_on) =
                self.test_then_block(&mut escapelist, prop.as_deref_mut())?;
            otherwise.extend(more);
            runs_on |= also_runs_on;
        }

        if self.testnext(TK_ELSE) {
            self.leave_block()?;
            self.enter_block(BlockType::Default);
            self.narrow(&otherwise);
            self.block(prop)?;
            runs_on = true;
        }

        self.check_match(TK_END, TK_IF, line)?;
        self.patch_to_here(escapelist)?;
        self.leave_block()?;

        if !runs_on {
            self.narrow(&otherwise);
        }

        Ok(())
    }

    fn skip_constexpr_block(&mut self) {
        let mut depth = 0;

        while self.t.token != TK_EOS {
            if self.t.token == ch(b'$') {
                let ahead = self.lookahead();

                if ahead == TK_IF {
                    depth += 1;
                } else if ahead == TK_ELSE || ahead == TK_ELSEIF {
                    if depth == 0 {
                        break;
                    }
                } else if ahead == TK_END {
                    if depth == 0 {
                        break;
                    }

                    depth -= 1;
                }

                self.next();
            }

            self.next();
        }
    }

    fn constexpr_condition(&mut self) -> Result<Option<bool>> {
        let mut c = ExpDesc::default();
        self.header(|parser| parser.expr(&mut c, None, 0))?;

        if !self.testnext(TK_DO) {
            self.checknext(TK_THEN)?;
        }

        if self.is_always_true(&c, false) {
            return Ok(Some(true));
        }

        if self.is_always_false(&c, false) {
            return Ok(Some(false));
        }

        Err(self.error_on_line(
            "this condition cannot be evaluated at compile-time",
            "",
            self.lastline,
        ))
    }

    fn constexpr_ifstat(&mut self, line: i32) -> Result<()> {
        let mut hit = false;

        if self.constexpr_condition()? == Some(true) {
            hit = true;
            self.block(None)?;
        } else {
            self.skip_constexpr_block();
        }

        loop {
            self.checknext(ch(b'$'))?;

            if !self.testnext(TK_ELSEIF) {
                break;
            }

            if self.constexpr_condition()? == Some(true) && !hit {
                hit = true;
                self.block(None)?;
            } else {
                self.skip_constexpr_block();
            }
        }

        if self.testnext(TK_ELSE) {
            if hit {
                self.skip_constexpr_block();
            } else {
                self.block(None)?;
            }

            self.checknext(ch(b'$'))?;
        }

        self.check_match(TK_END, TK_IF, line)
    }

    fn constexpr_definestat(&mut self) -> Result<()> {
        let name = self.str_checkname(N_OVERRIDABLE)?;
        let vidx = self.new_varkind(name, VDKREG, None, false);
        let hint = self.get_type_hint()?;
        let hint_id = self.local_vardesc(vidx).hint;
        self.local_vardesc_mut(vidx).kind = RDKCTC;
        self.types.set(hint_id, hint);
        self.checknext(ch(b'='))?;
        let mut e = ExpDesc::default();
        let mut t = TypeHint::default();
        self.expr_propagate(&mut e, &mut t)?;

        match self.exp2const(&e) {
            Some(value) => {
                self.local_vardesc_mut(vidx).k = value;
                self.fs().nactvar += 1;
                Ok(())
            }
            None => Err(self.error_on_line(
                "variable was not assigned a compile-time constant value",
                "expression not constant",
                self.lastline,
            )),
        }
    }

    fn constexprstat(&mut self, line: i32) -> Result<()> {
        if self.testnext(TK_IF) {
            return self.constexpr_ifstat(line);
        }

        if self.t.token == TK_NAME
            && self
                .t
                .str()
                .is_some_and(|id| self.str_bytes(id) == b"define")
        {
            self.next();
            return self.constexpr_definestat();
        }

        let mut discarded = ExpDesc::default();
        self.const_expr(&mut discarded)
    }

    fn exportstat(&mut self) -> Result<()> {
        self.next();

        let name_position = |parser: &mut Self| -> Result<()> {
            let name = parser.str_checkname(0)?;
            parser.fs().block_mut().export_symbols.push(name);
            parser.prev();
            Ok(())
        };

        if self.exports_type() {
            self.next();
            let name = self.str_checkname(0)?;
            let block = self.fs().block_mut();
            block.export_symbols.push(name);
            block.export_types.push(name);
            self.prev();
            self.prev();

            return if self.is_record() {
                self.recordstat()
            } else {
                self.typestat()
            };
        }

        if self.testnext(TK_FUNCTION) {
            name_position(self)?;
            return self.localfunc(true);
        }

        if self.t.token == TK_CLASS || self.t.token == TK_PCLASS {
            self.next();
            name_position(self)?;
            return self.localclass(true);
        }

        name_position(self)?;
        self.localstat(true, None)
    }

    fn unused_local_function(&mut self, line: i32) -> Result<()> {
        let mut closure = ExpDesc::default();
        self.body(&mut closure, 0, line, None)?;
        self.remove_last_instruction();
        let fs = self.fs();
        fs.np -= 1;
        fs.freereg -= 1;
        Ok(())
    }

    fn localfunc(&mut self, exported: bool) -> Result<()> {
        let fvar = i32::from(self.fs_ref().nactvar);
        let name = self.str_checkname(N_OVERRIDABLE)?;

        if !exported
            && self
                .optimizer
                .as_ref()
                .is_some_and(|optimizer| optimizer.is_unused(name))
        {
            let line = self.line_number();
            return self.unused_local_function(line);
        }

        self.new_localvar(name, None);
        self.adjust_local_vars(1);
        let mut funcdesc = crate::types::TypeDesc::default();
        let mut b = ExpDesc::default();
        let line = self.line_number();
        self.body(&mut b, 0, line, Some(&mut funcdesc))?;
        let prop = self.local_vardesc(fvar).prop;
        let mut hint = self.types.get(prop).clone();
        self.types.emplace(&mut hint, funcdesc);
        self.types.set(prop, hint);

        if exported {
            self.local_vardesc_mut(fvar).kind = RDKCONST;
        }

        let pidx = self.local_vardesc(fvar).pidx as usize;
        let pc = self.fs_ref().pc;
        self.fs().f.locvars[pidx].startpc = pc;
        Ok(())
    }

    fn get_var_attribute(&mut self, default: u8) -> Result<u8> {
        if self.testnext(ch(b'<')) {
            let name = self.str_checkname(0)?;
            self.checknext(ch(b'>'))?;
            return match self.str_bytes(name) {
                b"const" => Ok(RDKCONST),
                b"close" => Ok(RDKTOCLOSE),
                _ => {
                    let text = self.text(name);
                    Err(self.name_error(name, &format!("unknown attribute '{text}'")))
                }
            };
        }

        Ok(default)
    }

    fn get_global_attribute(&mut self, default: u8) -> Result<u8> {
        match self.get_var_attribute(default)? {
            RDKTOCLOSE => Err(self.semantic_error("global variables cannot be to-be-closed")),
            RDKCONST => Ok(GDKCONST),
            kind => Ok(kind),
        }
    }

    fn check_global(&mut self, varname: StrId, line: i32) -> Result<()> {
        let mut var = ExpDesc::default();
        self.build_global(varname, &mut var)?;
        let k = var.ind_keystr();
        self.exp2anyreg(&mut var)?;
        self.fix_line(line);
        let k = if k >= MAXARG_BX { 0 } else { k + 1 };
        self.code_abx(OP_ERRNNIL, var.info(), k)?;
        self.fix_line(line);
        self.free_exp(&var);
        Ok(())
    }

    fn init_global(&mut self, nvars: i32, firstidx: i32, n: i32, line: i32) -> Result<()> {
        if n == nvars {
            let mut e = ExpDesc::default();
            let nexps = self.explist(&mut e, None)?;
            return self.adjust_assign(nvars, nexps, &mut e);
        }

        let varname = self.local_vardesc(firstidx + n).name;
        let mut var = ExpDesc::default();
        self.build_global(varname, &mut var)?;
        self.init_global(nvars, firstidx, n + 1, line)?;
        self.check_global(varname, line)?;
        self.store_var_top(&var)
    }

    fn global_names(&mut self, defkind: u8) -> Result<()> {
        let mut nvars = 0;
        let mut lastidx;

        loop {
            let vname = self.str_checkname(0)?;
            let kind = self.get_global_attribute(defkind)?;
            lastidx = self.new_varkind(vname, kind, None, false);
            nvars += 1;

            if !self.testnext(ch(b',')) {
                break;
            }
        }

        if self.testnext(ch(b'=')) {
            let line = self.line_number();
            self.init_global(nvars, lastidx - nvars + 1, 0, line)?;
        }

        let fs = self.fs();
        fs.nactvar = (i32::from(fs.nactvar) + nvars) as _;
        Ok(())
    }

    fn globalstat(&mut self) -> Result<()> {
        let defkind = self.get_global_attribute(GDKREG)?;

        if !self.testnext(ch(b'*')) {
            return self.global_names(defkind);
        }

        self.new_varkind(COLLECTIVE, defkind, None, false);
        self.fs().nactvar += 1;
        Ok(())
    }

    fn globalfunc(&mut self, line: i32) -> Result<()> {
        let fname = self.str_checkname(0)?;
        self.new_varkind(fname, GDKREG, None, false);
        self.fs().nactvar += 1;
        let mut var = ExpDesc::default();
        self.build_var(fname, &mut var, false)?;
        let mut b = ExpDesc::default();
        let body_line = self.line_number();
        self.body(&mut b, 0, body_line, None)?;
        self.check_global(fname, line)?;
        self.store_var(&var, &mut b)?;
        self.fix_line(line);
        Ok(())
    }

    fn check_keyword(&mut self) -> Result<i32> {
        if self.t.token == TK_NAME {
            let name = self.t.str().map(|id| self.str_bytes(id).to_vec());

            if let Some(token) = (FIRST_NON_COMPAT..END_NON_COMPAT)
                .find(|token| name.as_deref() == Some(reserved_name(*token).as_bytes()))
            {
                self.next();
                return Ok(token);
            }
        }

        if !self.t.is_non_compatible() {
            return Err(self.syntax_error("expected keyword"));
        }

        let token = self.t.token;
        self.next();
        Ok(token)
    }

    fn version_tokens(&self, version: &[u8]) -> Result<Vec<i32>> {
        let parts: Vec<u64> = String::from_utf8_lossy(version)
            .split('.')
            .map(|part| part.parse().unwrap_or(0))
            .collect();

        let at_least = |major: u64, minor: u64| {
            let (have_major, have_minor) = (
                parts.first().copied().unwrap_or(0),
                parts.get(1).copied().unwrap_or(0),
            );
            (have_major, have_minor) >= (major, minor)
        };

        if at_least(0, 6) {
            Ok(vec![
                TK_SWITCH,
                TK_CONTINUE,
                TK_ENUM,
                TK_NEW,
                TK_CLASS,
                TK_PARENT,
                TK_EXPORT,
            ])
        } else if at_least(0, 5) {
            Ok(vec![TK_SWITCH, TK_CONTINUE, TK_ENUM])
        } else if at_least(0, 2) {
            Ok(vec![TK_SWITCH, TK_CONTINUE])
        } else {
            Err(self.syntax_error("'pluto_use <version>' is not valid"))
        }
    }

    fn enumstat(&mut self) -> Result<()> {
        self.next();
        let mut enum_index = None;
        let mut is_enum_class = false;

        if self.t.token != TK_BEGIN && self.t.token != TK_DO {
            let names_class = self.t.token == TK_CLASS
                || (self.t.token == TK_NAME
                    && self
                        .t
                        .str()
                        .is_some_and(|id| self.str_bytes(id) == b"class"));

            if names_class {
                is_enum_class = true;
                self.next();
            }

            let name = self.str_checkname(0)?;
            let vidx = self.new_localvar(name, None);
            let index = self.enums.len();
            let var = self.local_vardesc_mut(vidx);
            var.kind = RDKENUM;
            var.k = Constant::Int(index as i64);
            self.enums.push(Vec::new());
            self.fs().nactvar += 1;
            enum_index = Some(index);
        }

        let line_begin = self.line_number();

        if !self.testnext(TK_DO) {
            self.checknext(TK_BEGIN)?;
        }

        let mut value: i64 = 1;

        while self.t.token != TK_END {
            let name = self.str_checkname(0)?;
            let vidx = (!is_enum_class).then(|| self.new_localvar(name, None));

            if self.testnext(ch(b'=')) {
                let mut v = ExpDesc::default();
                self.expr(&mut v, None, 0)?;

                if v.k == ExpKind::Const
                    && let Constant::Int(constant) = self.actvar[v.info() as usize].k
                {
                    v = ExpDesc::new(ExpKind::KInt, 0);
                    v.set_ival(constant);
                }

                if v.k != ExpKind::KInt {
                    return Err(self.error_on_line(
                        "expected integer constant",
                        "unexpected expression type",
                        self.lastline,
                    ));
                }

                value = v.ival();
            }

            if let Some(index) = enum_index {
                self.enums[index].push((name, value));
            }

            if let Some(vidx) = vidx {
                let var = self.local_vardesc_mut(vidx);
                var.kind = RDKCTC;
                var.k = Constant::Int(value);
                self.fs().nactvar += 1;
            }

            value += 1;

            if self.t.token != ch(b',') {
                break;
            }

            self.next();
        }

        self.check_match(TK_END, TK_ENUM, line_begin)
    }

    fn usestat(&mut self) -> Result<()> {
        let is_annotation = self.t.token == TK_USEANN;
        let line = self.t.line;
        self.next();

        loop {
            let mut is_version = false;

            let tokens = if self.t.token == ch(b'*') {
                self.next();
                (FIRST_NON_COMPAT..END_NON_COMPAT).collect()
            } else if self.t.token == TK_STRING {
                is_version = true;
                let version = self
                    .t
                    .str()
                    .map(|id| self.str_bytes(id).to_vec())
                    .unwrap_or_default();
                let tokens = self.version_tokens(&version)?;
                self.next();
                tokens
            } else {
                vec![self.check_keyword()?]
            };

            let mut enable = true;

            if self.testnext(ch(b'=')) {
                if self.testnext(TK_FALSE) {
                    enable = false;
                } else {
                    self.checknext(TK_TRUE)?;
                }
            }

            if is_version && !enable {
                return Err(self.error_on_line(
                    "'pluto_use <version>' is not valid for disabling tokens",
                    "did you mean 'pluto_use * = false'?",
                    self.lastline,
                ));
            }

            if is_version {
                for token in FIRST_NON_COMPAT..END_NON_COMPAT {
                    if self.keyword_state(token).enabled() {
                        self.disable_keyword(token);
                    }

                    self.set_keyword_state(token, KeywordState::DisabledByScripter);
                }
            }

            for token in tokens {
                self.toggle_keyword(token, enable);
            }

            if !self.testnext(ch(b',')) {
                break;
            }
        }

        let pos = self.getpos();
        self.setpos(pos);

        if is_annotation {
            while self.t.line == line && self.t.token != TK_EOS {
                self.next();
            }
        }

        Ok(())
    }

    fn globalstatfunc(&mut self, line: i32) -> Result<()> {
        self.next();

        if self.testnext(TK_FUNCTION) {
            self.globalfunc(line)
        } else {
            self.globalstat()
        }
    }

    fn deferstat(&mut self, line: i32) -> Result<()> {
        self.next();
        let reg = i32::from(self.fs_ref().freereg);
        let index = self.open_child(line);
        self.fs().in_defer = true;
        self.statlist(None)?;
        let last = self.line_number();
        self.fs().f.lastlinedefined = last;
        self.check_match(TK_END, TK_NAME, line)?;
        let mut body = ExpDesc::default();
        self.close_child(index, &mut body)?;
        self.new_localvar_literal(b"(defer)");
        self.adjust_local_vars(1);
        self.mark_to_be_closed();
        self.code_abc_k(OP_DEFER, reg, 0, 0, 0)?;
        Ok(())
    }

    fn check_to_close(&mut self, level: i32) -> Result<()> {
        if level != -1 {
            self.mark_to_be_closed();
            let reg = self.reglevel(level);
            self.code_abc_k(OP_TBC, reg, 0, 0, 0)?;
        }

        Ok(())
    }

    fn declare_unpacked(&mut self, pairs: &[(StrId, ExpDesc)]) -> Result<()> {
        let count = pairs.len() as i32;

        for (name, _) in pairs {
            self.new_localvar(*name, None);
        }

        let mut nothing = ExpDesc {
            k: ExpKind::Void,
            ..ExpDesc::default()
        };

        self.adjust_assign(count, 0, &mut nothing)?;
        self.adjust_local_vars(count);
        Ok(())
    }

    fn store_unpacked(&mut self, name: StrId, key: &mut ExpDesc, mut value: ExpDesc) -> Result<()> {
        self.indexed(&mut value, key)?;
        let mut local = ExpDesc::default();
        self.build_var(name, &mut local, false)?;
        self.store_var(&local, &mut value)?;

        if local.k == ExpKind::Local {
            self.local_vardesc_mut(local.var_vidx()).used = false;
        }

        Ok(())
    }

    fn rest_destructuring(&mut self, pairs: Vec<(StrId, ExpDesc)>) -> Result<()> {
        self.checknext(ch(b'='))?;
        self.declare_unpacked(&pairs)?;
        let mut table = ExpDesc::default();
        self.expr(&mut table, None, 0)?;
        let mut temporary = None;

        if table.k != ExpKind::Local {
            if pairs.len() == 1 {
                self.exp2anyreg(&mut table)?;
            } else {
                let name = self.intern(b"(temporary)");
                self.new_localvar(name, None);
                self.adjust_assign(1, 1, &mut table)?;
                self.adjust_local_vars(1);
                temporary = Some(name);
            }
        }

        for (name, mut key) in pairs {
            let mut value = table;

            if let Some(temporary) = temporary {
                self.build_var(temporary, &mut value, false)?;
            }

            self.store_unpacked(name, &mut key, value)?;
        }

        if temporary.is_some() {
            let level = i32::from(self.fs_ref().nactvar) - 1;
            self.remove_vars(level);
        }

        Ok(())
    }

    /// Fills the names that stand in braces where a parameter does.
    pub fn unpack_parameters(&mut self, unpacked: Vec<UnpackedParameter>) -> Result<()> {
        for UnpackedParameter { parameter, pairs } in unpacked {
            self.declare_unpacked(&pairs)?;

            for (name, mut key) in pairs {
                let mut table = ExpDesc::default();
                self.singlevaraux_current(parameter, &mut table)?;
                self.store_unpacked(name, &mut key, table)?;
            }
        }

        Ok(())
    }

    /// The names in `{ name, who = author }` or `[first, second]`, each with its key.
    pub fn unpacked_names(&mut self) -> Result<Vec<(StrId, ExpDesc)>> {
        if self.t.token == ch(b'{') {
            self.names_by_key()
        } else {
            self.names_in_order()
        }
    }

    fn names_by_key(&mut self) -> Result<Vec<(StrId, ExpDesc)>> {
        let line = self.line_number();
        self.next();
        let mut pairs = Vec::new();

        loop {
            let var = self.str_checkname(N_OVERRIDABLE)?;
            let mut prop = var;

            if self.testnext(ch(b'=')) {
                if self.testnext(ch(b'[')) {
                    self.check(TK_STRING)?;
                    prop = self.t.str().unwrap_or(prop);
                    self.next();
                    self.checknext(ch(b']'))?;
                } else {
                    prop = self.str_checkname(0)?;
                }
            }

            pairs.push((var, ExpDesc::string(prop)));

            if !(self.testnext(ch(b',')) && self.t.token != ch(b'}')) {
                break;
            }
        }

        self.check_match(ch(b'}'), ch(b'{'), line)?;
        Ok(pairs)
    }

    fn names_in_order(&mut self) -> Result<Vec<(StrId, ExpDesc)>> {
        let line = self.line_number();
        self.next();
        let mut pairs = Vec::new();
        let mut index = 1;

        loop {
            let name = self.str_checkname(N_OVERRIDABLE)?;
            let mut key = ExpDesc::new(ExpKind::KInt, 0);
            key.set_ival(index);
            pairs.push((name, key));
            index += 1;

            if !(self.testnext(ch(b',')) && self.t.token != ch(b']')) {
                break;
            }
        }

        self.check_match(ch(b']'), ch(b'['), line)?;
        Ok(pairs)
    }

    pub fn localstat(&mut self, exported: bool, prop: Option<&mut Prop>) -> Result<()> {
        if self.t.token == ch(b'{') || self.t.token == ch(b'[') {
            let pairs = self.unpacked_names()?;
            return self.rest_destructuring(pairs);
        }

        let line = self.line_number();
        let mut toclose = -1;
        let mut nvars = 0;
        let defkind = self.get_var_attribute(VDKREG)?;
        let mut vidx;

        loop {
            let vname = self.str_checkname(N_OVERRIDABLE)?;
            let hint = self.get_type_hint()?;
            vidx = self.new_varkind_on_line(vname, VDKREG, Some(hint), false, line);

            let kind = if exported {
                RDKCONST
            } else {
                self.get_var_attribute(defkind)?
            };

            let kind = if kind == VDKREG
                && self
                    .optimizer
                    .as_ref()
                    .is_some_and(|optimizer| optimizer.is_never_reassigned(vname))
            {
                RDKCONST
            } else {
                kind
            };

            self.local_vardesc_mut(vidx).kind = kind;

            if kind == RDKTOCLOSE {
                if toclose != -1 {
                    return Err(
                        self.semantic_error("multiple to-be-closed variables in local list")
                    );
                }

                toclose = i32::from(self.fs_ref().nactvar) + nvars;
            }

            nvars += 1;

            if !self.testnext(ch(b',')) {
                break;
            }
        }

        let mut e = ExpDesc::default();
        let mut ts: Vec<TypeHint> = Vec::new();
        let nexps;

        if self.testnext(ch(b'=')) {
            let mut t = TypeHint::default();
            self.expr_propagate(&mut e, &mut t)?;
            ts.push(t);
            let mut count = 1;

            while self.testnext(ch(b',')) {
                self.exp2nextreg(&mut e)?;
                let mut t = TypeHint::default();
                self.expr_propagate(&mut e, &mut t)?;
                ts.push(t);
                count += 1;
            }

            nexps = count;
        } else {
            e.k = ExpKind::Void;
            nexps = 0;
            let mut null = TypeHint::default();
            self.types.emplace_type(&mut null, ValType::Null);
            self.process_assign(vidx, &null, line);
        }

        if nvars == nexps {
            let constant = if self.local_vardesc(vidx).kind == RDKCONST {
                self.exp2const(&e)
            } else {
                None
            };

            if let Some(value) = constant {
                let var = self.local_vardesc_mut(vidx);
                var.kind = RDKCTC;
                var.k = value;
                self.adjust_local_vars(nvars - 1);
                self.fs().nactvar += 1;
            } else {
                let first = vidx - nvars + 1;

                for (offset, t) in ts.iter().enumerate() {
                    self.adopt_record(first + offset as i32, t);
                    self.process_assign(first + offset as i32, t, line);
                }

                self.adjust_assign(nvars, nexps, &mut e)?;
                self.adjust_local_vars(nvars);
            }
        } else {
            self.adjust_assign(nvars, nexps, &mut e)?;
            self.adjust_local_vars(nvars);
        }

        self.check_to_close(toclose)?;

        if self.is_guard() {
            self.guard(vidx - nvars + 1, prop)?;
        }

        Ok(())
    }

    /// Whether an `else` on the line of a local belongs to it, as in
    /// `local user = find(id) else return end`. Right in a branch of an `if` it ends that branch,
    /// unless the file only makes sense when the `else` is the local's own.
    fn is_guard(&mut self) -> bool {
        let line = self.line_number();

        if self.t.token != TK_ELSE || self.lastline != line {
            return false;
        }

        let Some(branch) = self.fs_ref().block().branch_line else {
            return true;
        };

        let is_unclear = branch < line;
        self.met_unclear_guard |= is_unclear;
        is_unclear && self.prefers_guards
    }

    /// Runs the block after `else` when the first variable is nil. The block has to leave, so what
    /// follows it can count on the variable.
    fn guard(&mut self, variable: i32, prop: Option<&mut Prop>) -> Result<()> {
        let line = self.line_number();
        let keyword = self.getpos();
        self.next();

        let name = self.local_vardesc(variable).name;
        let mut value = ExpDesc::default();
        self.build_var(name, &mut value, true)?;
        let record = self.declared_record(&value);
        let is_local = value.k == ExpKind::Local;
        let mut nil = ExpDesc::new(ExpKind::Nil, 0);
        self.infix(BinOpr::Eq, &mut value)?;
        self.posfix(BinOpr::Eq, &mut value, &mut nil, line)?;
        self.go_if_true(&mut value)?;
        let present = value.f;

        self.enter_block(BlockType::Default);
        self.statlist(prop)?;

        if !self.last_statement.is_some_and(|start| self.leaves(start)) {
            return Err(self.reporter.error(
                GUARD_STAYS,
                "end this block with one of them.",
                Place::Token(self.tokens[keyword]),
            ));
        }

        self.leave_block()?;
        self.check_match(TK_END, TK_ELSE, line)?;
        self.patch_to_here(present)?;

        if let Some(record) = record.filter(|_| is_local) {
            self.narrow(&[Narrowed { variable, record }]);
        }

        Ok(())
    }

    /// Whether the statement at `start` leaves the block it is in.
    fn leaves(&self, start: usize) -> bool {
        let first = &self.tokens[start];
        let is_error = first
            .str()
            .is_some_and(|name| self.str_bytes(name) == b"error")
            && self
                .tokens
                .get(start + 1)
                .is_some_and(|next| next.token == ch(b'(') || next.token == TK_STRING);

        is_error
            || matches!(
                first.token,
                TK_RETURN | TK_BREAK | TK_GOTO | TK_CONTINUE | TK_PCONTINUE
            )
    }

    fn funcname(&mut self, v: &mut ExpDesc) -> Result<i32> {
        let mut ismethod = 0;
        self.singlevar(v)?;

        while self.t.token == ch(b'.') {
            self.fieldsel(v, None)?;
        }

        if self.t.token == ch(b':') {
            ismethod = 1;
            self.fieldsel(v, None)?;
        }

        Ok(ismethod)
    }

    fn funcstat(&mut self, line: i32) -> Result<()> {
        let mut v = ExpDesc::default();
        let ismethod = self.funcname(&mut v)?;
        self.check_readonly(&mut v)?;
        let mut td = crate::types::TypeDesc::default();
        let mut b = ExpDesc::default();
        self.body(&mut b, ismethod, line, Some(&mut td))?;

        if v.k == ExpKind::IndexUp
            && let Some(crate::proto::Constant::Str(key)) =
                self.fs_ref().f.k.get(v.ind_idx() as usize).copied()
        {
            let id = self.global_prop(key);
            let mut hint = TypeHint::default();
            self.types.emplace(&mut hint, td);
            self.types.set(id, hint);
        }

        self.store_var(&v, &mut b)?;
        self.fix_line(line);
        Ok(())
    }

    fn exprstat(&mut self) -> Result<()> {
        let mut v = ExpDesc::default();
        self.suffixedexp(&mut v, E_TARGET, None)?;
        let skipped = std::mem::replace(&mut self.skipped_assignment, NO_JUMP);

        if let Some(list) = self.appended.take() {
            self.append_statement(list)?;
            return self.patch_to_here(skipped);
        }

        if self.t.token == ch(b'=') || self.t.token == ch(b',') || self.t.token == TK_NE {
            let mut lhs = vec![v];
            self.restassign(&mut lhs)?;

            if skipped != NO_JUMP {
                self.patch_to_here(skipped)?;
            }

            return Ok(());
        }

        if v.k != ExpKind::Call && !v.k.is_skippable_call() {
            return Err(self.syntax_error("syntax error"));
        }

        let pc = v.pc() as usize;
        let code = &mut self.fs().f.code[pc];
        set_c(code, 1);

        if self.nodiscard {
            let line = self.lastline;
            self.warn(
                WarningKind::DiscardedReturn,
                line,
                "discarding return value of function declared '<nodiscard>'".into(),
            );
        }

        Ok(())
    }

    fn retstat(&mut self, prop: Option<&mut Prop>) -> Result<()> {
        if self.fs_ref().in_defer {
            return Err(self.error_on_line(
                "defer cannot return",
                "the function around it is already returning.",
                self.lastline,
            ));
        }

        let mut first = self.nvarstack();
        let mut nret;
        let token = self.t.token;
        let ends = self.block_follow(true)
            || token == ch(b';')
            || (self.switch_depth > 0
                && (token == TK_CASE || token == TK_DEFAULT || token == TK_BREAK));

        if ends {
            nret = 0;

            if let Some(prop) = prop {
                prop.n = 0;
            }
        } else {
            let mut e = ExpDesc::default();

            match prop {
                Some(prop) => {
                    nret = self.explist(&mut e, Some(prop))?;
                    prop.n = nret.min(MAX_TYPED_RETURNS as i32) as i8;

                    for i in 0..prop.n as usize {
                        if prop.h[i].empty() {
                            self.types.emplace_type(&mut prop.h[i], ValType::Any);
                        }
                    }
                }
                None => nret = self.explist(&mut e, None)?,
            }

            if e.k.has_multret() {
                self.set_multret(&mut e)?;

                if e.k == ExpKind::Call && nret == 1 && !self.fs_ref().block().insidetbc {
                    let pc = e.pc() as usize;
                    let code = &mut self.fs().f.code[pc];
                    set_opcode(code, OP_TAILCALL);
                }

                nret = LUA_MULTRET;
            } else if nret == 1 {
                first = self.exp2anyreg(&mut e)?;
            } else {
                self.exp2nextreg(&mut e)?;
            }
        }

        self.ret(first, nret)?;
        self.testnext(ch(b';'));
        Ok(())
    }

    fn breakstat(&mut self) -> Result<()> {
        self.next();
        let mut backwards = 1;

        if self.t.token == TK_INT {
            backwards = self.t.int();

            if backwards == 0 {
                return Err(self.error_here(
                    "expected number of blocks to skip, found '0'",
                    "unexpected '0'",
                ));
            }

            self.next();
        }

        self.lbreak(backwards)
    }

    fn continuestat(&mut self) -> Result<()> {
        self.next();
        let mut backwards = 1;

        if self.t.token == TK_INT {
            backwards = self.t.int();

            if backwards == 0 {
                return Err(self.error_here(
                    "expected number of blocks to skip, found '0'",
                    "unexpected '0'",
                ));
            }

            self.next();
        }

        match self.search_loop(BlockType::Continue, backwards) {
            Some(id) => {
                self.new_goto_entry(LabelName::Block(id))?;
                Ok(())
            }
            None => Err(self.lost_jump(
                "continue",
                BlockType::Continue,
                "'continue' can only be used inside the context of a loop.",
            )),
        }
    }

    /// The error for a `break` or `continue` without enough loops around it.
    pub fn lost_jump(&self, word: &str, blocks: BlockType, alone: &str) -> Error {
        let around = (1..)
            .take_while(|depth| self.search_loop(blocks, *depth).is_some())
            .count();
        let exceeds = format!("'{word}' argument exceeds the amount of enclosing loops");

        match around {
            0 => self.error_on_line(&format!("'{word}' outside of a loop"), alone, self.lastline),
            1 => self.error_on_line(&exceeds, "there is only 1 enclosing loop.", self.lastline),
            _ => self.error_on_line(
                &exceeds,
                &format!("there are only {around} enclosing loops."),
                self.lastline,
            ),
        }
    }

    fn gotostat(&mut self) -> Result<()> {
        let name = self.str_checkname(N_RESERVED)?;
        self.new_goto_entry(LabelName::Name(name))?;
        Ok(())
    }

    pub fn statement(&mut self, prop: Option<&mut Prop>) -> Result<()> {
        self.nested(|parser| parser.any_statement(prop))
    }

    fn any_statement(&mut self, prop: Option<&mut Prop>) -> Result<()> {
        let line = self.line_number();

        if self.t.token != ch(b';') {
            self.warn_unreachable(line);
            self.laststat = self.t.token;
        }

        self.check_for_non_portable_code();

        match self.t.token {
            t if t == ch(b';') => self.next(),
            TK_IF => self.ifstat(line, prop)?,
            t if t == ch(b'$') => {
                self.next();
                self.constexprstat(line)?;
            }
            TK_WHILE => self.whilestat(line)?,
            TK_DO => {
                self.next();
                self.block(None)?;
                self.check_match(TK_END, TK_DO, line)?;
            }
            TK_FOR => self.forstat(line, prop)?,
            TK_REPEAT => self.repeatstat()?,
            TK_FUNCTION => {
                self.next();
                self.funcstat(line)?;
            }
            TK_CLASS | TK_PCLASS => {
                self.next();
                self.classstat(line)?;
            }
            TK_LOCAL => {
                self.next();

                if self.testnext(TK_FUNCTION) {
                    self.localfunc(false)?;
                } else if self.t.token == TK_CLASS || self.t.token == TK_PCLASS {
                    self.next();
                    self.local_class_statement()?;
                } else {
                    self.localstat(false, prop)?;
                }
            }
            TK_EXPORT | TK_PEXPORT => self.exportstat()?,
            TK_GLOBAL => self.globalstatfunc(line)?,
            TK_DBCOLON => {
                self.next();
                let name = self.str_checkname(N_RESERVED)?;
                self.labelstat(name)?;
            }
            TK_RETURN => {
                self.next();
                self.retstat(prop)?;
            }
            TK_BREAK => self.breakstat()?,
            TK_CONTINUE | TK_PCONTINUE => self.continuestat()?,
            TK_GOTO => {
                self.next();
                self.gotostat()?;
            }
            TK_SWITCH | TK_PSWITCH => self.switch_impl(ch(b':'), None)?,
            TK_ENUM | TK_PENUM => self.enumstat()?,
            TK_PUSE | TK_USEANN => self.usestat()?,
            TK_PLUSPLUS => {
                self.next();
                self.plusplus_statement()?;
            }
            TK_NEW | TK_PNEW => {
                let mut v = ExpDesc::default();
                self.newexpr(&mut v)?;
                self.expsuffix(&mut v, line, 0, prop)?;
            }
            TK_NAME
                if self.t.str() == Some(self.glbn)
                    && matches!(self.lookahead(), t if t == ch(b'<') || t == TK_NAME || t == ch(b'*') || t == TK_FUNCTION) =>
            {
                self.globalstatfunc(line)?;
            }
            TK_NAME if self.is_record() => self.recordstat()?,
            TK_NAME if self.is_type_name() => self.typestat()?,
            TK_NAME if self.is_match() => self.matchstat(line, prop)?,
            TK_NAME if self.is_defer() => self.deferstat(line)?,
            TK_NAME if self.is_try() => {
                let mut nothing = ExpDesc::default();
                self.tryexp(&mut nothing)?;
            }
            _ => self.exprstat()?,
        }

        let level = self.nvarstack() as u8;
        self.fs().freereg = level;
        Ok(())
    }

    pub fn mainfunc(&mut self) -> Result<crate::proto::Proto> {
        self.open_func(crate::proto::Proto::default());
        self.fs().f.flag |= crate::proto::PF_VAHID;
        self.code_abc_k(OP_VARARGPREP, 0, 0, 0, 0)?;
        let envn = self.envn;
        let fs = self.fs();
        crate::proto::put(
            &mut fs.f.upvalues,
            0,
            Upvaldesc {
                name: Some(envn),
                instack: true,
                idx: 0,
                kind: VDKREG,
            },
        );
        fs.nups = 1;
        self.parse_prelude()?;
        self.lastline = 1;
        self.statlist(None)?;
        self.check(TK_EOS)?;
        self.close_func()
    }

    fn parse_prelude(&mut self) -> Result<()> {
        let Some(prelude) = self.prelude.take() else {
            return Ok(());
        };

        let source = std::mem::replace(&mut self.tokens, prelude);
        self.setpos(0);
        let quiet = std::mem::replace(&mut self.quiet, true);
        self.statlist(None)?;
        self.quiet = quiet;
        self.tokens = source;
        self.setpos(0);
        Ok(())
    }
}
