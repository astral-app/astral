use std::borrow::Cow;

use astral_pluto_vm::{Kind, SharedCode, Value as Held};

use super::Lua;
use crate::api::Mode;
use crate::bytecode_check::{self, is_bytecode};
use crate::fn_keyword;

impl Lua {
    pub fn load(&mut self, source: &[u8], name: &str, mode: Mode) -> bool {
        if mode == Mode::Text
            && let Some(bytecode) = crate::compiler::compile_text(source, name)
        {
            return self.load_trusted_bytecode(&bytecode, name);
        }

        if let Err(message) = bytecode_check::check(source) {
            self.push_str(&message);

            return false;
        }

        self.load_checked(source, name, mode)
    }

    fn load_trusted_bytecode(&mut self, bytecode: &[u8], name: &str) -> bool {
        self.load_checked(bytecode, name, Mode::Bytecode)
    }

    pub fn load_shared(&mut self, code: &'static SharedCode) {
        let function = self.vm().load_shared(code);
        self.push(function);
    }

    fn load_checked(&mut self, source: &[u8], name: &str, mode: Mode) -> bool {
        let desugared = fn_keyword::desugar(source);
        let rewritten = matches!(desugared, Cow::Owned(_));
        let binary = is_bytecode(&desugared);

        if binary != (mode == Mode::Bytecode) {
            self.push_str(if binary {
                "attempt to load a binary chunk (mode is 't')"
            } else {
                "attempt to load a text chunk (mode is 'b')"
            });

            return false;
        }

        let loaded = if binary {
            self.vm().load_bytecode(&desugared)
        } else {
            self.vm().load(&desugared, name)
        };

        match loaded {
            Ok(function) => {
                self.push(function);

                true
            }
            Err(error) => {
                self.push_load_error(error.value(), source, rewritten);

                false
            }
        }
    }

    fn push_load_error(&mut self, error: Held, source: &[u8], rewritten: bool) {
        match error.as_bytes() {
            Some(message) if rewritten => {
                let message = String::from_utf8_lossy(&message);
                self.push_str(&fn_keyword::restore_message(&message, source));
            }
            _ => self.push(error),
        }
    }

    pub fn dump(&self, strip: bool) -> Option<Vec<u8>> {
        match self.at(-1)?.kind() {
            Kind::Lua(closure) => Some(astral_pluto_vm::dump(&closure.proto, strip)),
            _ => None,
        }
    }
}
