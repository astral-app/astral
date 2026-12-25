use crate::expdesc::{ExpDesc, ExpKind};
use crate::expr::ch;
use crate::lexer::{TK_NAME, TK_STRING};
use crate::parser::{N_RESERVED, Parser};
use crate::strings::StrId;
use crate::types::{HintId, TypeDesc, TypeHint, ValType};
use crate::{Error, Result};

/// The type that a name such as `string` stands for.
pub fn kind_named(name: &[u8]) -> Option<ValType> {
    Some(match name {
        b"number" => ValType::Number,
        b"int" | b"integer" => ValType::Int,
        b"float" => ValType::Flt,
        b"table" => ValType::Table,
        b"string" => ValType::Str,
        b"boolean" | b"bool" => ValType::Bool,
        b"nil" => ValType::Nil,
        b"userdata" => ValType::Userdata,
        b"function" => ValType::Func,
        b"any" => ValType::Any,
        _ => return None,
    })
}

impl Parser<'_> {
    /// Whether `type` names a type here, instead of being the function.
    pub fn is_type_name(&self) -> bool {
        self.t.str() == Some(self.typen) && self.lookahead() == TK_NAME
    }

    /// Whether `export` stands before a record or a type, and not before a variable with that name.
    pub fn exports_type(&self) -> bool {
        (self.is_record() || self.is_type_name())
            && self
                .tokens
                .get(self.tidx + 1)
                .is_some_and(|name| name.line == self.t.line)
    }

    /// `users.User`, a type of the file that `users` holds. Only the editor knows what it is.
    pub fn type_elsewhere(&mut self, module: StrId) -> Result<()> {
        let Some(variable) = self.actvar[..self.actvar_n]
            .iter()
            .rposition(|variable| variable.name == module)
        else {
            let text = self.text(module);
            return Err(self.name_error(
                module,
                &format!("a type of '{text}' needs local {text} = require(...) before it"),
            ));
        };

        self.actvar[variable].used = true;

        while self.testnext(ch(b'.')) {
            self.str_checkname(N_RESERVED)?;
        }

        Ok(())
    }

    /// `type Status = "online" | "idle"`.
    pub fn typestat(&mut self) -> Result<()> {
        self.next();
        let name = self.str_checkname(0)?;

        if self.named_types.contains_key(&name) || kind_named(self.str_bytes(name)).is_some() {
            let text = self.text(name);
            return Err(self.name_error(name, &format!("type '{text}' is already declared")));
        }

        self.checknext(ch(b'='))?;
        let mut hint = TypeHint::default();
        self.check_type_hint(&mut hint)?;
        let id = self.named_type(name);
        self.types.set(id, hint);

        Ok(())
    }

    /// `"online"` in a type, which only this text fits.
    pub fn choice(&mut self) -> Option<TypeDesc> {
        if self.t.token != TK_STRING {
            return None;
        }

        let text = self.t.str()?;
        self.next();

        Some(TypeDesc {
            choices: vec![text],
            ..TypeDesc::new(ValType::Str)
        })
    }

    /// Whether `[]` makes a list of the type before it.
    fn starts_list(&self) -> bool {
        self.t.token == ch(b'[') && self.lookahead() == ch(b']')
    }

    /// Wraps a type in a list for every `[]` after it.
    pub fn lists_of(&mut self, mut hint: TypeHint) -> Result<TypeHint> {
        while self.starts_list() {
            self.next();
            self.next();
            let item = self.types.alloc(hint);
            hint = TypeHint::default();
            self.types.declare(
                &mut hint,
                TypeDesc {
                    item: Some(item),
                    ..TypeDesc::new(ValType::Table)
                },
            );
        }

        Ok(hint)
    }

    /// What `name` stands for where a value is tested or read: a record, a named type or a kind.
    fn described(&mut self, name: StrId) -> Result<Option<TypeHint>> {
        if self.names_type(name)? {
            return self.known_type(name).map(Some);
        }

        let Some(kind) = kind_named(self.str_bytes(name)) else {
            return Ok(None);
        };

        let mut hint = TypeHint::default();
        self.types.emplace_type(&mut hint, kind);

        Ok(Some(hint))
    }

    /// What a named type stands for, which has to be known where values are checked.
    fn known_type(&mut self, name: StrId) -> Result<TypeHint> {
        let hint = self.types.get(self.named_types[&name]).clone();

        if hint.empty() {
            let text = self.text(name);
            return Err(self.name_error(
                name,
                &format!("type '{text}' names a type that isn't declared before it in this file"),
            ));
        }

        Ok(hint)
    }

    /// Whether `name` is a record or a named type that no local variable hides here.
    pub fn names_type(&mut self, name: StrId) -> Result<bool> {
        if !self.named_types.contains_key(&name) {
            return Ok(false);
        }

        let mut variable = ExpDesc::new(ExpKind::Global, -1);
        self.singlevaraux_current(name, &mut variable)?;

        Ok(variable.k == ExpKind::Global)
    }

    /// `value is Reply`, `value is string` or `value is User[]`: whether the value has every field
    /// and item that the type describes. Returns the name of a type that describes a record.
    pub fn type_test(&mut self, v: &mut ExpDesc) -> Result<Option<StrId>> {
        self.next();
        let name = self.str_checkname(N_RESERVED)?;

        let Some(hint) = self.described(name)? else {
            return Err(self.no_type(name));
        };

        let is_list = self.starts_list();
        let record = hint.record().filter(|_| !is_list);
        let hint = self.lists_of(hint)?;
        let findings =
            (v.k == ExpKind::Local && record.is_some()).then(|| self.finding(v.var_vidx(), name));
        let shape = self.shape(&hint);
        self.kind_test(v, &shape)?;
        v.findings = findings;

        Ok(record.map(|_| name))
    }

    fn no_type(&mut self, name: StrId) -> Error {
        let text = self.text(name);

        if self.t.token == ch(b'.') {
            return self.name_error(
                name,
                &format!(
                    "'is' needs a type of this file; read one of another with {text}.Name(value), which gives nil when it doesn't fit"
                ),
            );
        }

        self.name_error(
            name,
            &format!(
                "'is' needs a type or a record, and '{text}' is neither; declare it with record {text} {{ ... }}"
            ),
        )
    }

    /// Whether `name` reads a value here, as in `Reply(answer)`.
    pub fn reads_type(&mut self, name: StrId) -> Result<bool> {
        Ok(self.t.token == ch(b'(') && self.names_type(name)?)
    }

    /// The function that gives a value back when it fits the type `name`, and otherwise nil and
    /// what is wrong with it.
    pub fn type_reader(&mut self, v: &mut ExpDesc, name: StrId) -> Result<()> {
        let mut read = self.known_type(name)?;
        let shape = format!("{READER}{}", self.shape(&read));
        *v = ExpDesc::new(ExpKind::Nil, 0);
        self.kind_test(v, &shape)?;
        v.code_primitive = ValType::Func;
        self.types.emplace_type(&mut read, ValType::Null);
        self.read_type = Some(self.types.alloc(read));

        Ok(())
    }

    /// The type of the items in the list that `v` names.
    pub fn item_hint(&self, v: &ExpDesc) -> Option<HintId> {
        let hint = self.types.get(self.declared_hint(v)?);
        hint.only()?.item
    }
}

/// What the VM looks for at the start of a shape that it should make a reader of.
const READER: char = '>';
