use crate::func::{COLLECTIVE, RDKTOCLOSE, VDKREG};
use crate::lexer::{TK_BREAK, TK_CONTINUE, TK_DBCOLON, TK_GOTO, Token, token_name};
use crate::parser::Parser;
use crate::strings::StrId;
use crate::types::{MAX_TYPED_RETURNS, TDN_NOINFO, TypeDesc, TypeHint, ValType};

const COMMON_GLOBALS: [&[u8]; 3] = [b"table", b"string", b"arg"];

const HIDE_NEXT: [&str; 2] = [
    "@pluto_warnings: disable-next",
    "@pluto_warnings disable-next",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarningKind {
    VarShadow,
    GlobalShadow,
    TypeMismatch,
    UnreachableCode,
    ExcessiveArguments,
    DiscardedReturn,
    FieldShadow,
    Unused,
    Undeclared,
}

impl WarningKind {
    pub fn name(self) -> &'static str {
        match self {
            WarningKind::VarShadow => "var-shadow",
            WarningKind::GlobalShadow => "global-shadow",
            WarningKind::TypeMismatch => "type-mismatch",
            WarningKind::UnreachableCode => "unreachable-code",
            WarningKind::ExcessiveArguments => "excessive-arguments",
            WarningKind::DiscardedReturn => "discarded-return",
            WarningKind::FieldShadow => "field-shadow",
            WarningKind::Unused => "unused",
            WarningKind::Undeclared => "undeclared",
        }
    }

    pub fn on_by_default(self) -> bool {
        self != WarningKind::GlobalShadow
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub kind: WarningKind,
    pub line: i32,
    /// Where the name that it is about starts and ends in the source.
    pub name: Option<[usize; 2]>,
    pub message: String,
}

fn joined(parts: impl Iterator<Item = String>) -> String {
    parts.collect::<Vec<_>>().join(", ")
}

impl Parser<'_> {
    pub fn warn(&mut self, kind: WarningKind, line: i32, message: String) {
        self.warn_at(kind, line, None, message);
    }

    fn warn_about(&mut self, kind: WarningKind, line: i32, name: StrId, message: String) {
        let first = self.tokens.partition_point(|token| token.line < line);
        let found = self.tokens[first..]
            .iter()
            .take_while(|token| token.line == line)
            .find(|token| token.str() == Some(name))
            .copied();
        self.warn_at(kind, line, found, message);
    }

    /// Warns about a global that neither the source nor the caller declares.
    pub fn warn_undeclared(&mut self, name: StrId) {
        let is_known = self
            .known_globals
            .as_ref()
            .is_none_or(|known| known.contains(&name));

        if self.quiet || is_known {
            return;
        }

        let found = self.tokens[..=self.tidx]
            .iter()
            .rfind(|token| token.str() == Some(name))
            .copied();
        let line = found.map_or(self.line_number(), |token| token.line);
        let message = format!("variable '{}' not declared", self.text(name));
        self.warn_at(WarningKind::Undeclared, line, found, message);
    }

    fn warn_at(&mut self, kind: WarningKind, line: i32, name: Option<Token>, message: String) {
        let warning = Warning {
            kind,
            line,
            name: name.map(|token| [token.start as usize, token.end as usize]),
            message,
        };

        if self.quiet || self.warnings.contains(&warning) {
            return;
        }

        let above = self
            .reporter
            .line_text(if line > 1 { line - 1 } else { line });

        if !HIDE_NEXT.iter().any(|mark| above.contains(mark)) {
            self.warnings.push(warning);
        }
    }

    fn describe_returns(&self, returns: &[TypeHint]) -> String {
        match returns {
            [] => "void".into(),
            [only] => self.hint_to_string(only),
            several => format!(
                "({})",
                joined(several.iter().map(|hint| self.hint_to_string(hint)))
            ),
        }
    }

    pub fn warn_shadowing(&mut self, name: StrId, line: i32) {
        if self.quiet || name == COLLECTIVE || self.str_bytes(name).starts_with(b"(") {
            return;
        }

        for fsi in (0..self.fs.len()).rev() {
            let shadowed = (0..i32::from(self.fs[fsi].nactvar))
                .rev()
                .find(|index| self.local_vardesc_in(fsi, *index).name == name);

            if let Some(index) = shadowed
                && self.local_debug_info(fsi, index).is_some()
            {
                let slot = self.fs[fsi].firstlocal + index;
                self.actvar[slot as usize].used = true;
                let first = self.local_vardesc_in(fsi, index).line;
                let text = self.text(name);
                self.warn_about(
                    WarningKind::VarShadow,
                    line,
                    name,
                    format!("duplicate local declaration: this shadows the initial declaration of '{text}' on line {first}"),
                );
                return;
            }
        }

        if COMMON_GLOBALS.contains(&self.str_bytes(name)) {
            let name = self.text(name);
            self.warn(
                WarningKind::GlobalShadow,
                line,
                format!("duplicate global declaration: this shadows the initial global definition of '{name}'"),
            );
        }
    }

    pub fn warn_unused(&mut self, vidx: i32) {
        let variable = self.local_vardesc(vidx);
        let (name, line) = (variable.name, variable.line);
        let checked = !self.quiet && !variable.used && matches!(variable.kind, VDKREG | RDKTOCLOSE);

        if !checked || self.str_bytes(name).starts_with(b"_") || self.str_bytes(name) == b"self" {
            return;
        }

        let text = self.text(name);
        self.warn_about(
            WarningKind::Unused,
            line,
            name,
            format!("unused local variable: '{text}' is unused"),
        );
    }

    /// A value's type, or the text itself where only some texts fit.
    pub fn provided_to_string(&self, declared: &TypeHint, provided: &TypeHint) -> String {
        match provided.literal {
            Some(text) if declared.has_choices() => format!("\"{}\"", self.text(text)),
            _ => self.hint_to_string(provided),
        }
    }

    pub fn warn_assignment(&mut self, name: StrId, hint: &TypeHint, value: &TypeHint, line: i32) {
        if self.quiet {
            return;
        }

        let message = format!(
            "variable type mismatch: '{}' type-hinted as '{}', but provided with '{}' value",
            self.text(name),
            self.hint_to_string(hint),
            self.provided_to_string(hint, value)
        );
        self.warn(WarningKind::TypeMismatch, line, message);
    }

    pub fn warn_return(
        &mut self,
        hinted: i8,
        hints: &[TypeHint; MAX_TYPED_RETURNS],
        returned: i8,
        types: &[TypeHint; MAX_TYPED_RETURNS],
        line: i32,
    ) {
        if self.quiet || hinted == TDN_NOINFO {
            return;
        }

        let hints = &hints[..hinted.max(0) as usize];
        let types = &types[..returned.max(0) as usize];
        let compatible = hints.len() == types.len()
            && hints
                .iter()
                .zip(types)
                .all(|(hint, value)| self.types.is_compatible_with_hint(hint, value));

        if !compatible {
            let message = format!(
                "function was hinted to return {} but actually returns {}",
                self.describe_returns(hints),
                self.describe_returns(types)
            );
            self.warn(WarningKind::TypeMismatch, line, message);
        }
    }

    pub fn warn_arguments(&mut self, function: &TypeDesc, arguments: &[TypeHint], line: i32) {
        if self.quiet {
            return;
        }

        for (index, parameter) in function.params.iter().enumerate() {
            let hint = self.types.get(*parameter).clone();
            let mut argument = arguments.get(index).cloned().unwrap_or_default();

            if index >= arguments.len() {
                self.types.emplace_type(&mut argument, ValType::Null);
            }

            if hint.empty()
                || argument.empty()
                || self.types.is_compatible_with_hint(&hint, &argument)
            {
                continue;
            }

            let named = match function.pnames.get(index) {
                Some(Some(name)) => format!("Function's '{}' parameter", self.text(*name)),
                _ => format!("Parameter {}", index + 1),
            };

            let message = format!(
                "argument type mismatch: {named} was type-hinted as '{}' but provided with '{}'",
                self.hint_to_string(&hint),
                self.provided_to_string(&hint, &argument)
            );
            self.warn(WarningKind::TypeMismatch, line, message);
        }

        let expected = function.nparam;

        if expected != TDN_NOINFO && !function.vararg && arguments.len() > expected.max(0) as usize
        {
            let plural = if expected == 1 { "" } else { "s" };
            self.warn(
                WarningKind::ExcessiveArguments,
                line,
                format!(
                    "too many arguments: expected {expected} argument{plural}, got {}",
                    arguments.len()
                ),
            );
        }
    }

    pub fn warn_repeated_field(&mut self, name: StrId) {
        let line = self.line_number();
        let text = self.text(name);
        self.warn_about(
            WarningKind::FieldShadow,
            line,
            name,
            format!("duplicate table field: this overwrites the value assigned to field '{text}' earlier"),
        );
    }

    pub fn warn_unreachable(&mut self, line: i32) {
        let escaped = matches!(self.laststat, TK_BREAK | TK_CONTINUE)
            || (self.laststat == TK_GOTO && self.t.token != TK_DBCOLON);

        if escaped {
            let statement = token_name(self.laststat);
            self.warn(
                WarningKind::UnreachableCode,
                line,
                format!(
                    "unreachable code: this code comes after an escaping '{statement}' statement"
                ),
            );
        }
    }
}
