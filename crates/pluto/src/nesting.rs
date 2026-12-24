use crate::parser::Parser;
use crate::report::{Place, Reporter};
use crate::{Error, Result, stack_room};

/// How deep blocks, brackets, functions and text templates may stand in each other, as in Lua.
pub const MOST_NESTED: usize = 200;

/// Some code is read more than once, and more often the deeper it stands.
const MOST_READS: usize = 1 << 22;

impl Reporter<'_> {
    /// Fails where code already stands `depth` levels deep and can't go deeper. A thread with a
    /// small stack ends sooner than the limit.
    pub fn check_nesting(&self, depth: usize, place: impl FnOnce() -> Place) -> Result<()> {
        if depth < MOST_NESTED && !stack_room::is_short() {
            return Ok(());
        }

        Err(self.nested_too_deeply(depth, place()))
    }

    #[cold]
    fn nested_too_deeply(&self, depth: usize, place: Place) -> Error {
        let message = if depth < MOST_NESTED {
            "too many nested levels".to_owned()
        } else {
            format!("too many nested levels (limit is {MOST_NESTED})")
        };

        self.error(&message, "this code is nested too deeply.", place)
    }
}

impl Parser<'_> {
    /// Reads code that can hold more code of its kind, which may only go on for so long.
    pub fn nested<T>(&mut self, read: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let depth = if self.reads > MOST_READS {
            MOST_NESTED
        } else {
            self.depth
        };

        self.reporter
            .check_nesting(depth, || Place::Token(self.tokens[self.tidx]))?;

        self.depth += 1;
        let outcome = read(self);
        self.depth -= 1;

        outcome
    }
}
