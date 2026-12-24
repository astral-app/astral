use crate::Result;
use crate::expdesc::{ExpDesc, ExpKind};
use crate::lexer::{TK_DO, TK_END};
use crate::parser::Parser;

impl Parser<'_> {
    /// Parses what stands before the `do` of a loop, so that no call in it takes that `do`.
    pub fn header<T>(&mut self, parse: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        self.with_header(true, parse)
    }

    /// Parses what stands in brackets, where a call can take a block again.
    pub fn enclosed<T>(&mut self, parse: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        self.with_header(false, parse)
    }

    fn with_header<T>(
        &mut self,
        is_header: bool,
        parse: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let outer = std::mem::replace(&mut self.fs().in_header, is_header);
        let parsed = parse(self)?;
        self.fs().in_header = outer;

        Ok(parsed)
    }

    /// Whether a block follows a call's `)` on the same line.
    pub fn is_trailing_block(&self) -> bool {
        self.t.token == TK_DO && self.t.line == self.lastline && !self.fs_ref().in_header
    }

    /// `f(500) do ... end`: the block is the call's last argument, a function without parameters.
    pub fn trailing_block(&mut self, args: &mut ExpDesc) -> Result<()> {
        if args.k != ExpKind::Void {
            self.exp2nextreg(args)?;
        }

        let line = self.line_number();
        let index = self.open_child(line);
        self.next();
        self.statlist(None)?;
        let last = self.line_number();
        self.fs().f.lastlinedefined = last;
        self.check_match(TK_END, TK_DO, line)?;

        self.close_child(index, args)
    }
}
