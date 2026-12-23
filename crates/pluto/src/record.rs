use crate::expdesc::{ExpDesc, ExpKind};
use crate::expr::ch;
use crate::lexer::TK_NAME;
use crate::opcodes::OP_NEWTABLE;
use crate::parser::{N_RESERVED, Parser};
use crate::proto::Constant;
use crate::strings::StrId;
use crate::types::{HintId, TypeDesc, TypeHint, ValType};
use crate::{Error, Result};

const MAX_FIELDS: usize = 255;

impl Parser<'_> {
    /// Whether `record` declares a type here, instead of naming a variable.
    pub fn is_record(&self) -> bool {
        self.t.str() == Some(self.recordn) && self.lookahead() == TK_NAME
    }

    pub fn recordstat(&mut self) -> Result<()> {
        self.next();
        let name = self.str_checkname(0)?;

        if self.types.records.contains_key(&name) {
            let text = self.text(name);
            return Err(self.semantic_error(&format!("record '{text}' is already declared")));
        }

        let mut hint = TypeHint::default();
        self.types.emplace(
            &mut hint,
            TypeDesc {
                record: Some(name),
                ..TypeDesc::new(ValType::Table)
            },
        );
        let id = self.named_type(name);
        self.types.hints[id] = hint;
        self.types.records.insert(name, Vec::new());
        let line = self.line_number();
        self.checknext(ch(b'{'))?;
        let mut fields: Vec<(StrId, HintId)> = Vec::new();

        while self.t.token != ch(b'}') {
            let field = self.str_checkname(N_RESERVED)?;

            if fields.iter().any(|(known, _)| *known == field) {
                return Err(self.field_error(name, field, "declares", "twice"));
            }

            self.checknext(ch(b':'))?;
            let mut hint = TypeHint::default();
            self.check_type_hint(&mut hint)?;
            fields.push((field, self.types.alloc(hint)));

            if !self.testnext(ch(b',')) && !self.testnext(ch(b';')) {
                break;
            }
        }

        self.check_match(ch(b'}'), ch(b'{'), line)?;

        if fields.is_empty() || fields.len() > MAX_FIELDS {
            let text = self.text(name);
            return Err(
                self.semantic_error(&format!("record '{text}' needs 1 to {MAX_FIELDS} fields"))
            );
        }

        self.types.records.insert(name, fields);

        Ok(())
    }

    /// Whether `name` is a record that no local variable hides here.
    pub fn names_record(&mut self, name: StrId) -> Result<bool> {
        if !self.types.records.contains_key(&name) {
            return Ok(false);
        }

        let mut variable = ExpDesc::new(ExpKind::Global, -1);
        self.singlevaraux_current(name, &mut variable)?;

        Ok(variable.k == ExpKind::Global)
    }

    pub fn record_constructor(&mut self, v: &mut ExpDesc, record: StrId) -> Result<()> {
        if self.t.token != ch(b'{') {
            let text = self.text(record);
            return Err(self.semantic_error(&format!(
                "record '{text}' is a type; build one with {text} {{ ... }}"
            )));
        }

        let line = self.line_number();
        let pc = self.code_vabc_k(OP_NEWTABLE, 0, 0, 0, 0)?;
        self.code(0)?;
        *v = ExpDesc::new(ExpKind::NonReloc, i32::from(self.fs_ref().freereg));
        self.reserve_regs(1)?;
        self.next();
        let mut given: Vec<StrId> = Vec::new();

        while self.t.token != ch(b'}') {
            let field = self.str_checkname(N_RESERVED)?;
            let hint = self.record_field(record, field)?;

            if given.contains(&field) {
                return Err(self.field_error(record, field, "gets", "twice"));
            }

            given.push(field);
            self.checknext(ch(b'='))?;
            let registers = self.fs_ref().freereg;
            let mut target = *v;
            let mut key = ExpDesc::string(field);
            self.indexed(&mut target, &mut key)?;
            let mut value = ExpDesc::default();
            let mut provided = TypeHint::default();
            self.expr_propagate(&mut value, &mut provided)?;
            self.check_field_value(Some(field), hint, &provided)?;
            self.store_var(&target, &mut value)?;
            self.fs().freereg = registers;

            if !self.testnext(ch(b',')) && !self.testnext(ch(b';')) {
                break;
            }
        }

        self.check_match(ch(b'}'), ch(b'{'), line)?;
        self.check_required(record, &given)?;
        self.set_table_size(pc, v.reg(), 0, given.len() as i32);
        v.hint = self.named_types.get(&record).copied();

        Ok(())
    }

    fn check_required(&mut self, record: StrId, given: &[StrId]) -> Result<()> {
        let missing: Vec<StrId> = self.types.records[&record]
            .iter()
            .filter(|(name, hint)| {
                !given.contains(name) && !self.types.get(*hint).accepts_nothing()
            })
            .map(|(name, _)| *name)
            .collect();

        if missing.is_empty() {
            return Ok(());
        }

        let names: Vec<String> = missing
            .iter()
            .map(|name| format!("'{}'", self.text(*name)))
            .collect();
        let text = self.text(record);

        Err(self.semantic_error(&format!("record '{text}' is missing {}", names.join(", "))))
    }

    fn field_error(&mut self, record: StrId, field: StrId, verb: &str, problem: &str) -> Error {
        let (record, field) = (self.text(record), self.text(field));

        self.semantic_error(&format!("record '{record}' {verb} '{field}' {problem}"))
    }

    /// The type `record` declares for `field`; an error when it has no such field.
    pub fn record_field(&mut self, record: StrId, field: StrId) -> Result<HintId> {
        let found = self.types.records[&record]
            .iter()
            .find(|(name, _)| *name == field)
            .map(|(_, hint)| *hint);

        if let Some(hint) = found {
            return Ok(hint);
        }

        let known: Vec<String> = self.types.records[&record]
            .iter()
            .map(|(name, _)| self.text(*name))
            .collect();
        let (record, field) = (self.text(record), self.text(field));

        Err(self.semantic_error(&format!(
            "record '{record}' has no field '{field}'; it has {}",
            known.join(", ")
        )))
    }

    pub fn check_field_value(
        &mut self,
        field: Option<StrId>,
        declared: HintId,
        provided: &TypeHint,
    ) -> Result<()> {
        let declared = self.types.get(declared).clone();

        if provided.empty()
            || declared.empty()
            || self.types.is_compatible_with_hint(&declared, provided)
        {
            return Ok(());
        }

        let message = format!(
            "{} is '{}', but gets a '{}' value",
            field.map_or_else(
                || "this field".to_owned(),
                |field| format!("field '{}'", self.text(field))
            ),
            self.hint_to_string(&declared),
            self.hint_to_string(provided)
        );

        Err(self.semantic_error(&message))
    }

    /// The name in an assignment such as `point.x = 1`, unless it had to go into a register.
    pub fn written_field(&self, target: &ExpDesc) -> Option<StrId> {
        if target.k != ExpKind::IndexStr {
            return None;
        }

        match self.fs_ref().f.k.get(target.ind_idx() as usize) {
            Some(Constant::Str(name)) => Some(*name),
            _ => None,
        }
    }

    /// The declared type of what `v` names: a variable, one captured from outside, or a record's field.
    pub fn declared_hint(&self, v: &ExpDesc) -> Option<HintId> {
        match v.k {
            ExpKind::Local => Some(self.local_vardesc(v.var_vidx()).hint),
            ExpKind::Upval => self
                .captured_variable(v.info() as usize)
                .map(|variable| variable.hint),
            _ => v.hint,
        }
    }

    pub fn declared_record(&self, v: &ExpDesc) -> Option<StrId> {
        self.declared_hint(v)
            .and_then(|hint| self.types.get(hint).record())
    }

    /// A local without a type that starts as a record keeps being one, or becomes nil.
    pub fn adopt_record(&mut self, variable: i32, value: &TypeHint) {
        let hint = self.local_vardesc(variable).hint;

        if value.record().is_some() && self.types.get(hint).empty() {
            let mut adopted = value.clone();
            self.types.emplace_type(&mut adopted, ValType::Null);
            self.types.hints[hint] = adopted;
        }
    }
}
