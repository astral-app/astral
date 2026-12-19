use std::collections::{HashMap, HashSet};

use crate::lexer::{TK_FUNCTION, TK_LOCAL, TK_NAME, TK_NE, TK_PLUSPLUS, TK_WALRUS, Token};
use crate::strings::StrId;

#[derive(Default)]
pub struct Optimizer {
    name_uses: HashMap<StrId, usize>,
    written: HashSet<StrId>,
}

fn ch(byte: u8) -> i32 {
    i32::from(byte)
}

fn name_of(token: &Token) -> Option<StrId> {
    (token.token == TK_NAME).then(|| token.str()).flatten()
}

fn is_write(tokens: &[Token], at: usize) -> bool {
    let next = tokens.get(at + 1).map_or(0, |token| token.token);
    let previous = at.checked_sub(1).map_or(0, |index| tokens[index].token);
    if previous == TK_LOCAL && next == ch(b'=') {
        return false;
    }
    previous == TK_PLUSPLUS
        || previous == TK_FUNCTION
        || [ch(b'='), ch(b','), TK_PLUSPLUS, TK_WALRUS, TK_NE].contains(&next)
}

impl Optimizer {
    pub fn new(tokens: &[Token]) -> Self {
        let mut optimizer = Optimizer::default();
        for (at, token) in tokens.iter().enumerate() {
            let Some(name) = name_of(token) else {
                continue;
            };
            *optimizer.name_uses.entry(name).or_default() += 1;
            if is_write(tokens, at) {
                optimizer.written.insert(name);
            }
        }
        optimizer
    }

    pub fn is_unused(&self, name: StrId) -> bool {
        self.name_uses.get(&name).copied() == Some(1)
    }

    pub fn is_never_reassigned(&self, name: StrId) -> bool {
        !self.written.contains(&name)
    }
}
