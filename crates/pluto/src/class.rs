use std::collections::HashSet;

use crate::Result;
use crate::expdesc::{ExpDesc, ExpKind};
use crate::expr::ch;
use crate::func::RDKCONST;
use crate::lexer::*;
use crate::opcodes::*;
use crate::parser::{KeywordState, N_RESERVED, Parser};

const RESTRICTED_PREFIX: &[u8] = b"__restricted__";

#[derive(Default)]
pub struct ClassData {
    pub parent_name_pos: usize,
    pub private_fields: HashSet<Vec<u8>>,
    pub protected_fields: HashSet<Vec<u8>>,
}

impl ClassData {
    pub fn add_private_field(&mut self, name: &[u8]) -> Vec<u8> {
        self.private_fields.insert(name.to_vec());
        restricted(name)
    }

    pub fn add_protected_field(&mut self, name: &[u8]) -> Vec<u8> {
        self.protected_fields.insert(name.to_vec());
        restricted(name)
    }

    pub fn special_name(&self, name: &[u8]) -> Option<Vec<u8>> {
        (self.private_fields.contains(name) || self.protected_fields.contains(name))
            .then(|| restricted(name))
    }
}

fn restricted(name: &[u8]) -> Vec<u8> {
    [RESTRICTED_PREFIX, name].concat()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SpecialBlock {
    Root,
    Plain,
    Switch,
}

fn normalized(token: i32) -> i32 {
    if (FIRST_COMPAT..END_COMPAT).contains(&token) && token != TK_PUSE {
        token + (FIRST_NON_COMPAT - FIRST_COMPAT - 1)
    } else {
        token
    }
}

impl Parser<'_> {
    fn lookbehind(&self) -> i32 {
        self.tokens[self.tidx - 1].token
    }

    fn current_class(&mut self) -> &mut ClassData {
        self.classes.last_mut().expect("inside a class")
    }

    pub fn restricted_name(&mut self, name: &[u8], private: bool) -> crate::strings::StrId {
        let class = self.current_class();

        let field = if private {
            class.add_private_field(name)
        } else {
            class.add_protected_field(name)
        };

        self.intern(&field)
    }

    pub fn classname(&mut self, v: &mut ExpDesc) -> Result<()> {
        let name = self.str_checkname(0)?;
        self.build_var(name, v, false)?;

        while self.t.token == ch(b'.') {
            self.fieldsel(v, None)?;
        }

        Ok(())
    }

    fn skip_classname(&mut self) -> Result<()> {
        self.str_checkname(0)?;

        while self.t.token == ch(b'.') {
            self.next();
            self.str_checkname(N_RESERVED)?;
        }

        Ok(())
    }

    fn classname_text(&mut self, position: usize) -> Result<Vec<u8>> {
        let saved = self.getpos();
        self.setpos(position);
        let name = self.str_checkname(0)?;
        let mut text = self.str_bytes(name).to_vec();

        while self.t.token == ch(b'.') {
            self.next();
            let name = self.str_checkname(N_RESERVED)?;
            text.push(b'.');
            text.extend_from_slice(self.str_bytes(name));
        }

        self.setpos(saved);
        Ok(text)
    }

    fn check_extends(&mut self) -> Result<usize> {
        let mut position = 0;

        if self.t.token == TK_EXTENDS {
            self.next();
            position = self.getpos();
            self.skip_classname()?;
        }

        self.current_class().parent_name_pos = position;
        Ok(position)
    }

    fn inherit_protected_fields(&mut self, parent_pos: usize) -> Result<()> {
        if parent_pos == 0 {
            return Ok(());
        }

        let parent = self.classname_text(parent_pos)?;

        if let Some(fields) = self.class_protected_fields.get(&parent).cloned() {
            self.current_class().protected_fields.extend(fields);
        }

        Ok(())
    }

    fn remember_protected_fields(&mut self, name_pos: usize) -> Result<()> {
        if self.current_class().protected_fields.is_empty() {
            return Ok(());
        }

        let name = self.classname_text(name_pos)?;
        let fields = std::mem::take(&mut self.current_class().protected_fields);
        self.class_protected_fields.entry(name).or_insert(fields);
        Ok(())
    }

    fn apply_extends(&mut self, name_pos: usize, parent_pos: usize, line: i32) -> Result<()> {
        let mut f = ExpDesc::default();
        self.builtin_operator(b"Pluto_operator_extends", &mut f)?;
        self.exp2nextreg(&mut f)?;
        let mut args = ExpDesc::default();
        let saved = self.getpos();
        self.setpos(name_pos);
        self.classname(&mut args)?;
        self.exp2nextreg(&mut args)?;
        self.setpos(parent_pos);
        self.classname(&mut args)?;
        self.setpos(saved);
        let base = f.reg();
        self.exp2nextreg(&mut args)?;
        let nparams = i32::from(self.fs_ref().freereg) - (base + 1);
        self.code_abc_k(OP_CALL, base, nparams + 1, 2, 0)?;
        self.fix_line(line);
        self.fs().freereg = (base + 1) as u8;
        Ok(())
    }

    fn preprocess_class(&mut self) -> usize {
        let mut blocks = vec![SpecialBlock::Root];
        let mut expect_block_opener = false;
        let start = self.getpos();

        while self.t.token != TK_EOS {
            self.skip_list();

            if self.t.token == TK_END
                && self.lookbehind() != ch(b'.')
                && self.lookbehind() != ch(b':')
                && self.lookahead() != ch(b'=')
            {
                if blocks.last() == Some(&SpecialBlock::Root) {
                    break;
                }

                blocks.pop();
            }

            match normalized(self.t.token) {
                TK_IF | TK_ENUM | TK_CLASS | TK_FUNCTION | TK_SWITCH => {
                    let top = *blocks.last().unwrap_or(&SpecialBlock::Root);
                    let behind = self.lookbehind();

                    if self.lookahead() != ch(b'=')
                        && (behind != ch(b':') || top == SpecialBlock::Switch)
                        && behind != ch(b'.')
                        && behind != TK_GOTO
                        && (behind != TK_DBCOLON || self.lookahead() != TK_DBCOLON)
                    {
                        expect_block_opener = self.t.token != TK_FUNCTION;

                        if self.t.token != TK_ENUM || self.lookahead() != TK_CLASS {
                            let is_switch = self.t.token == TK_SWITCH || self.t.token == TK_PSWITCH;
                            blocks.push(if is_switch {
                                SpecialBlock::Switch
                            } else {
                                SpecialBlock::Plain
                            });
                        }

                        if self.t.token == TK_FUNCTION {
                            self.next();
                        }
                    }
                }
                TK_THEN | TK_BEGIN => expect_block_opener = false,
                TK_DO => {
                    if expect_block_opener {
                        expect_block_opener = false;
                    } else {
                        blocks.push(SpecialBlock::Plain);
                    }
                }
                _ => {}
            }

            let access = self
                .t
                .str()
                .filter(|_| self.t.token == TK_NAME)
                .map(|id| self.str_bytes(id).to_vec());

            let private = match access.as_deref() {
                Some(b"protected") => Some(false),
                Some(b"private") => Some(true),
                _ => None,
            };

            if let Some(private) = private {
                if self.lookahead() == TK_FUNCTION {
                    self.next();
                    self.next();
                    self.restrict_current_name(private);
                    blocks.push(SpecialBlock::Plain);
                } else if self.lookahead() == TK_NAME {
                    self.next();
                    self.restrict_current_name(private);
                }
            }

            self.next();
        }

        let finish = self.getpos();
        self.setpos(start);
        finish
    }

    fn restrict_current_name(&mut self, private: bool) {
        let name = self
            .t
            .str()
            .map(|id| self.str_bytes(id).to_vec())
            .unwrap_or_else(|| reserved_name(self.t.token).as_bytes().to_vec());
        let class = self.current_class();

        if private {
            class.add_private_field(&name);
        } else {
            class.add_protected_field(&name);
        }
    }

    pub fn classexpr(&mut self, t: &mut ExpDesc) -> Result<()> {
        let line = self.line_number();

        if !self.testnext(TK_BEGIN) {
            self.testnext(TK_DO);
        }

        let (pc, mut cc) = self.new_table_cons(t)?;
        let finish = self.preprocess_class();

        while self.t.token != TK_END {
            if cc.v.k != ExpKind::Void {
                self.close_list_field(&mut cc)?;
            }

            self.field(&mut cc, true)?;

            if !self.testnext(ch(b',')) {
                self.testnext(ch(b';'));
            }
        }

        if finish != self.getpos() {
            return Err(self.error_here(
                "internal error: 'preprocessclass' failed to handle a block",
                "",
            ));
        }

        self.check_match(TK_END, TK_CLASS, line)?;
        self.last_list_field(&mut cc)?;
        self.set_table_size(pc, t.reg(), cc.na, cc.nh);
        Ok(())
    }

    pub fn class_expression(&mut self, v: &mut ExpDesc) -> Result<()> {
        self.next();
        self.classes.push(ClassData::default());
        let result = self.classexpr(v);
        self.classes.pop();
        result
    }

    pub fn classstat(&mut self, line: i32) -> Result<()> {
        self.classes.push(ClassData::default());
        let name_pos = self.getpos();
        let mut v = ExpDesc::default();
        self.classname(&mut v)?;
        let parent_pos = self.check_extends()?;
        self.inherit_protected_fields(parent_pos)?;
        let mut t = ExpDesc::default();
        self.classexpr(&mut t)?;
        self.check_readonly(&mut v)?;
        self.store_var(&v, &mut t)?;
        self.fix_line(line);
        self.remember_protected_fields(name_pos)?;
        self.classes.pop();

        if parent_pos != 0 {
            self.apply_extends(name_pos, parent_pos, line)?;
        }

        Ok(())
    }

    pub fn local_class_statement(&mut self) -> Result<()> {
        if self.t.token == ch(b'=') || self.t.token == ch(b',') {
            if self.lookbehind() == TK_CLASS
                && self.keyword_state(TK_CLASS) == KeywordState::EnabledByPlutoUninformed
            {
                self.prev();
                self.disable_keyword(TK_CLASS);
                self.set_keyword_state(TK_CLASS, KeywordState::DisabledByPlutoInformed);
                let position = self.getpos();
                self.setpos(position);
                return self.localstat(false, None);
            }

            return Err(self.syntax_error("expected a class name, found '='"));
        }

        self.localclass(false)
    }

    pub fn localclass(&mut self, exported: bool) -> Result<()> {
        self.prev();
        self.check_for_non_portable_code();
        self.next();
        let line = self.line_number();
        self.classes.push(ClassData::default());
        let name_pos = self.getpos();
        let name = self.str_checkname(0)?;
        let parent_pos = self.check_extends()?;
        self.inherit_protected_fields(parent_pos)?;
        let vidx = self.new_localvar(name, None);

        if exported {
            self.local_vardesc_mut(vidx).kind = RDKCONST;
        }

        self.adjust_local_vars(1);
        let mut t = ExpDesc::default();
        self.classexpr(&mut t)?;
        self.remember_protected_fields(name_pos)?;
        self.classes.pop();

        if parent_pos != 0 {
            self.apply_extends(name_pos, parent_pos, line)?;
        }

        Ok(())
    }

    pub fn parentexp(&mut self, v: &mut ExpDesc) -> Result<()> {
        let parent_pos = self.classes.last().map_or(0, |class| class.parent_name_pos);

        if parent_pos == 0 {
            let name = self.intern(b"parent");
            return self.build_var(name, v, false);
        }

        let self_name = self.intern(b"self");

        if self.testnext(ch(b':')) {
            let saved = self.getpos();
            self.setpos(parent_pos);
            self.classname(v)?;
            self.setpos(saved);
            self.exp2nextreg(v)?;
            let mut key = self.codename(0)?;
            self.indexed(v, &mut key)?;
            self.exp2nextreg(v)?;
            let mut first_arg = ExpDesc::default();
            self.build_var(self_name, &mut first_arg, false)?;
            self.exp2nextreg(&mut first_arg)?;
            return self.funcargs(v);
        }

        self.build_var(self_name, v, false)?;
        self.exp2anyregup(v)?;
        let mut key = ExpDesc::string(self.intern(b"__parent"));
        self.indexed(v, &mut key)
    }

    pub fn selfexp(&mut self, v: &mut ExpDesc) -> Result<()> {
        let is_method = self.testnext(ch(b':'));

        if !(self.testnext(ch(b'.')) || is_method) {
            return Ok(());
        }

        if !is_method {
            self.exp2anyregup(v)?;
        }

        let name = self.str_checkname(N_RESERVED)?;
        let bytes = self.str_bytes(name).to_vec();
        let special = self
            .classes
            .last()
            .and_then(|class| class.special_name(&bytes));

        let mut key = match special {
            Some(special) => ExpDesc::string(self.intern(&special)),
            None => ExpDesc::string(name),
        };

        if is_method {
            self.k_self(v, &mut key)?;
            self.method_call_funcargs(v)
        } else {
            self.indexed(v, &mut key)
        }
    }
}
