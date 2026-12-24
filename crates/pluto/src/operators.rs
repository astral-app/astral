use crate::Error;
use crate::expr::ch;
use crate::lexer::{Sem, TK_ARROW, TK_EQ, TK_NE, TK_NE2, Token};
use crate::parser::Parser;
use crate::report::Place;

pub const COMPARE: &str = "write '==' to compare.";

/// Operators of other languages: the tokens they are read as, and what to write instead.
const FOREIGN: [([i32; 2], &str, &str); 5] = [
    ([b'&' as i32, b'&' as i32], "&&", "and"),
    ([b'|' as i32, b'|' as i32], "||", "or"),
    ([TK_EQ, b'=' as i32], "===", "=="),
    ([TK_NE2, b'=' as i32], "!==", "!="),
    ([TK_NE, b'=' as i32], "~==", "~="),
];

/// How many tokens behind such an operator an error can come up: `a || b then`.
const NOTICED_AFTER: usize = 2;

impl Parser<'_> {
    /// Whether an assignment stands where a value ended.
    pub fn is_comparison_mistake(&self) -> bool {
        self.t.token == ch(b'=') && self.t.sem == Sem::Int(0)
    }

    /// The error for an operator Pluto doesn't have, when one stands just before the current token.
    pub fn foreign_operator(&self) -> Option<Error> {
        let line = self.tokens[self.tidx].line;

        (self.tidx.saturating_sub(NOTICED_AFTER)..=self.tidx)
            .rev()
            .filter(|last| {
                let next = self.tokens.get(last + 1).map_or(0, |next| next.token);
                ![TK_ARROW, ch(b':'), ch(b'<')].contains(&next)
            })
            .filter_map(|last| Some((self.tokens[last.checked_sub(1)?], self.tokens[last])))
            .filter(|(first, second)| second.line == line && first.end == second.start)
            .filter(|(first, second)| first.end > first.start && second.sem == Sem::Int(0))
            .find_map(|(first, second)| {
                let (_, written, meant) = FOREIGN
                    .iter()
                    .find(|(tokens, ..)| *tokens == [first.token, second.token])?;

                Some(self.reporter.error(
                    &format!("'{written}' is not an operator"),
                    &format!("write '{meant}' instead."),
                    Place::Token(Token {
                        end: second.end,
                        ..first
                    }),
                ))
            })
    }
}
