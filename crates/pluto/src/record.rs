use crate::code::BinOpr;
use crate::expdesc::{ExpDesc, ExpKind};
use crate::expr::ch;
use crate::func::Narrowed;
use crate::lexer::{TK_CONCAT, TK_FUNCTION, TK_NAME, TK_NIL};
use crate::opcodes::{MAXARG_BX, OP_ISRECORD, OP_NEWTABLE};
use crate::parser::{N_RESERVED, Parser};
use crate::proto::Constant;
use crate::strings::StrId;
use crate::types::{HintId, TDN_LIMIT, TypeDesc, TypeHint, ValType};
use crate::{Error, Result};

const MAX_FIELDS: usize = 255;
const ONLY_KIND: char = '=';

/// What a condition tells about local variables when it is true, and when it is false.
#[derive(Clone, Debug, Default)]
pub struct Findings {
    pub when_true: Vec<Narrowed>,
    pub when_false: Vec<Narrowed>,
}

fn kind_of(ty: ValType) -> char {
    match ty {
        ValType::None | ValType::Any => '*',
        ValType::Null | ValType::Nil => '0',
        ValType::Number => 'n',
        ValType::Int => 'i',
        ValType::Flt => 'f',
        ValType::Bool => 'b',
        ValType::Str => 's',
        ValType::Func => 'c',
        ValType::Userdata => 'u',
        ValType::Table => 't',
    }
}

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
            return Err(
                self.name_error(name, &format!("record '{text}' is already declared"))
            );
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
            return Err(self.name_error(
                record,
                &format!("record '{text}' is a type; build one with {text} {{ ... }}"),
            ));
        }

        let line = self.line_number();
        let pc = self.code_vabc_k(OP_NEWTABLE, 0, 0, 0, 0)?;
        self.code(0)?;
        *v = ExpDesc::new(ExpKind::NonReloc, i32::from(self.fs_ref().freereg));
        self.reserve_regs(1)?;
        self.next();
        let in_header = std::mem::take(&mut self.fs().in_header);
        let mut given: Vec<StrId> = Vec::new();
        let copied = self.copied_record(record)?;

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
        self.fs().in_header = in_header;

        match copied {
            Some(old) => self.copy_fields(record, &old, v, &mut given)?,
            None => self.check_required(record, &given)?,
        }

        self.set_table_size(pc, v.reg(), 0, given.len() as i32);
        v.hint = self.named_types.get(&record).copied();

        Ok(())
    }

    /// `..old` at the start of a constructor, in a register of its own.
    fn copied_record(&mut self, record: StrId) -> Result<Option<ExpDesc>> {
        if !self.testnext(TK_CONCAT) {
            return Ok(None);
        }

        let declared = self.named_types[&record];
        let declared = self.types.get(declared).clone();
        let mut old = ExpDesc::default();
        let mut provided = TypeHint::default();
        self.expr_propagate(&mut old, &mut provided)?;
        let is_other = provided.record().is_some_and(|other| other != record);

        if is_other
            || !provided.empty()
                && provided.record().is_none()
                && !self.types.is_compatible_with_hint(&declared, &provided)
        {
            let message = format!(
                "'..' copies a '{}' here, but gets a '{}' value",
                self.text(record),
                self.hint_to_string(&provided)
            );
            return Err(self.semantic_error(&message));
        }

        self.exp2nextreg(&mut old)?;

        if !self.testnext(ch(b',')) && !self.testnext(ch(b';')) && self.t.token != ch(b'}') {
            return Err(self.error_here(
                &format!("expected ',' or '}}' near {}", self.near()),
                "this is invalid syntax.",
            ));
        }

        Ok(Some(old))
    }

    /// Copies the fields the constructor leaves out from the record in `old`.
    fn copy_fields(
        &mut self,
        record: StrId,
        old: &ExpDesc,
        built: &ExpDesc,
        given: &mut Vec<StrId>,
    ) -> Result<()> {
        let fields: Vec<StrId> = self.types.records[&record]
            .iter()
            .map(|(name, _)| *name)
            .filter(|name| !given.contains(name))
            .collect();

        for field in fields {
            let registers = self.fs_ref().freereg;
            let (mut target, mut source) = (*built, *old);
            let mut key = ExpDesc::string(field);
            self.indexed(&mut target, &mut key)?;
            let mut key = ExpDesc::string(field);
            self.indexed(&mut source, &mut key)?;
            self.discharge_vars(&mut source)?;
            self.fs().freereg = registers;
            self.exp2nextreg(&mut source)?;
            self.store_var(&target, &mut source)?;
            self.fs().freereg = registers;
            given.push(field);
        }

        self.fs().freereg = built.reg() as u8 + 1;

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
        let (record, written) = (self.text(record), self.text(field));

        self.name_error(
            field,
            &format!("record '{record}' {verb} '{written}' {problem}"),
        )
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
        let (record, written) = (self.text(record), self.text(field));

        Err(self.name_error(
            field,
            &format!(
                "record '{record}' has no field '{written}'; it has {}",
                known.join(", ")
            ),
        ))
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

        Err(match field {
            Some(field) => self.name_error(field, &message),
            None => self.semantic_error(&message),
        })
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
            ExpKind::Local => Some(
                self.narrowed_hint(v.var_vidx())
                    .unwrap_or_else(|| self.local_vardesc(v.var_vidx()).hint),
            ),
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

    /// Whether `is` tests for a type here, instead of naming a variable.
    pub fn is_type_test(&self) -> bool {
        self.t.str() == Some(self.isn)
            && matches!(self.lookahead(), TK_NAME | TK_NIL | TK_FUNCTION)
    }

    /// `value is Reply`: whether the value has every field the record declares, which it returns.
    /// `value is string`: whether the value has that type.
    pub fn type_test(&mut self, v: &mut ExpDesc) -> Result<Option<StrId>> {
        self.next();
        let name = self.str_checkname(N_RESERVED)?;

        if !self.names_record(name)? {
            let Some(letter) = self.kind_letter(name) else {
                let text = self.text(name);
                return Err(self.name_error(
                    name,
                    &format!(
                        "'is' needs a type or a record, and '{text}' is neither; declare it with record {text} {{ ... }}"
                    ),
                ));
            };

            self.kind_test(v, &format!("{ONLY_KIND}{letter}"))?;
            return Ok(None);
        }

        let findings = (v.k == ExpKind::Local).then(|| Findings {
            when_true: vec![Narrowed {
                variable: v.var_vidx(),
                record: name,
            }],
            when_false: Vec::new(),
        });
        let shape = self.shape(name);
        self.kind_test(v, &shape)?;
        v.findings = findings.map(|findings| self.keep_findings(findings));

        Ok(Some(name))
    }

    /// Replaces a value with whether it fits `shape`, as `shape` below writes it.
    pub fn kind_test(&mut self, v: &mut ExpDesc, shape: &str) -> Result<()> {
        self.exp2nextreg(v)?;
        let shape = self.intern(shape.as_bytes());
        let constant = self.string_k(shape);

        if constant > MAXARG_BX {
            return Err(self.semantic_error("this function has too many constants"));
        }

        self.code_abx(OP_ISRECORD, v.reg(), constant)?;
        self.fs().f.on_pluto_op_used(0);
        v.hint = None;
        v.code_primitive = ValType::Bool;
        v.findings = None;

        Ok(())
    }

    /// The letter for a type that a name such as `string` stands for.
    fn kind_letter(&self, name: StrId) -> Option<char> {
        let ty = match self.str_bytes(name) {
            b"number" => ValType::Number,
            b"int" | b"integer" => ValType::Int,
            b"float" => ValType::Flt,
            b"table" => ValType::Table,
            b"string" => ValType::Str,
            b"boolean" | b"bool" => ValType::Bool,
            b"nil" => ValType::Nil,
            b"userdata" => ValType::Userdata,
            b"function" => ValType::Func,
            _ => return None,
        };

        Some(kind_of(ty))
    }

    fn keep_findings(&mut self, findings: Findings) -> usize {
        self.findings.push(findings);
        self.findings.len() - 1
    }

    pub fn findings_of(&self, v: &ExpDesc) -> Findings {
        v.findings
            .map_or_else(Findings::default, |index| self.findings[index].clone())
    }

    pub fn negated_findings(&mut self, findings: Option<usize>) -> Option<usize> {
        let known = self.findings[findings?].clone();

        Some(self.keep_findings(Findings {
            when_true: known.when_false,
            when_false: known.when_true,
        }))
    }

    /// What `left and right` or `left or right` tells; other operators tell nothing.
    pub fn joined_findings(
        &mut self,
        operator: BinOpr,
        left: &ExpDesc,
        right: &ExpDesc,
    ) -> Option<usize> {
        if left.findings.is_none() && right.findings.is_none() {
            return None;
        }

        let (mut joined, other) = (self.findings_of(left), self.findings_of(right));

        match operator {
            BinOpr::And => {
                joined.when_true.extend(other.when_true);
                joined.when_false.clear();
            }
            BinOpr::Or => {
                joined.when_true.clear();
                joined.when_false.extend(other.when_false);
            }
            _ => return None,
        }

        Some(self.keep_findings(joined))
    }

    pub fn narrow(&mut self, narrowed: &[Narrowed]) {
        self.fs().block_mut().narrowed.extend_from_slice(narrowed);
    }

    /// The record a local variable is known to be here.
    pub fn narrowed_hint(&self, variable: i32) -> Option<HintId> {
        self.fs_ref()
            .bl
            .iter()
            .rev()
            .find_map(|block| {
                block
                    .narrowed
                    .iter()
                    .rfind(|narrowed| narrowed.variable == variable)
            })
            .and_then(|narrowed| self.named_types.get(&narrowed.record).copied())
    }

    /// Assigning to a variable ends what a test told about it.
    pub fn forget_narrowed(&mut self, assigned: &ExpDesc) {
        match assigned.k {
            ExpKind::Local => {
                let variable = assigned.var_vidx();

                for block in &mut self.fs().bl {
                    block
                        .narrowed
                        .retain(|narrowed| narrowed.variable != variable);
                }
            }
            ExpKind::Upval => {
                for block in self.fs.iter_mut().flat_map(|function| &mut function.bl) {
                    block.narrowed.clear();
                }
            }
            _ => {}
        }
    }

    /// The record's fields and types as text, which the VM reads: records are separated by `;`
    /// and fields by `,`, and `t1` is a table that fits the second record. `=s` is any string.
    fn shape(&self, record: StrId) -> String {
        let mut known = vec![self.types.records[&record].clone()];
        let mut names = vec![Some(record)];
        let mut text = String::new();
        let mut at = 0;

        while let Some(fields) = known.get(at).cloned() {
            if at > 0 {
                text.push(';');
            }

            for (index, (name, hint)) in fields.iter().enumerate() {
                if index > 0 {
                    text.push(',');
                }

                text.push_str(&self.text(*name));
                text.push(':');
                self.kinds(&mut text, *hint, &mut known, &mut names);
            }

            at += 1;
        }

        text
    }

    fn kinds(
        &self,
        text: &mut String,
        hint: HintId,
        known: &mut Vec<Vec<(StrId, HintId)>>,
        names: &mut Vec<Option<StrId>>,
    ) {
        let hint = self.types.get(hint);

        if hint.empty() {
            text.push('*');
        }

        for desc in &hint.descs {
            if desc.ty == ValType::None {
                continue;
            }

            text.push(kind_of(desc.ty));

            if desc.ty != ValType::Table {
                continue;
            }

            let index = match desc.record {
                Some(record) => names
                    .iter()
                    .position(|name| *name == Some(record))
                    .unwrap_or_else(|| {
                        known.push(self.types.records[&record].clone());
                        names.push(Some(record));
                        names.len() - 1
                    }),
                None if desc.nfields() > 0 && desc.nfields() != TDN_LIMIT => {
                    known.push(
                        desc.names
                            .iter()
                            .copied()
                            .zip(desc.hints.iter().copied())
                            .collect(),
                    );
                    names.push(None);
                    names.len() - 1
                }
                None => continue,
            };

            text.push_str(&index.to_string());
        }
    }
}
