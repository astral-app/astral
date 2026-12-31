use core::ffi::c_int;

use astral_lua::api::Mode;
use astral_lua::host::standalone;
use astral_lua::sandbox::Sandbox;

use crate::catalog::functions;
use crate::search::Fit;

const HARNESS: &str = include_str!("finder.lua");
const CHUNK: &[u8] = b"example";
const MEMORY: usize = 16 << 20;
const BUDGET_SLICES: c_int = 400;
const SLICE_INSTRUCTIONS: c_int = 5_000;

/// What code needs besides the listed functions. None of it reaches out of the sandbox.
pub const LANGUAGE: [&str; 11] = [
    "assert",
    "error",
    "ipairs",
    "math.huge",
    "math.maxinteger",
    "math.mininteger",
    "math.pi",
    "next",
    "pairs",
    "pcall",
    "select",
];

/// Runs code that only sees functions without effects.
pub struct Finder {
    sandbox: Sandbox,
    harness: c_int,
    surroundings: c_int,
}

/// What a function makes of the values it was tried with.
pub enum Answers {
    /// It takes too few of them.
    None,
    Same,
    /// Always one of its inputs.
    GivenBack,
    Several,
}

fn text(error: Vec<u8>) -> String {
    String::from_utf8_lossy(&error).into_owned()
}

impl Finder {
    pub fn new() -> Result<Self, String> {
        let mut sandbox = standalone::sandbox(MEMORY, BUDGET_SLICES, SLICE_INSTRUCTIONS)?;

        if let Some(error) = sandbox
            .load(HARNESS.as_bytes(), CHUNK, Mode::Text)
            .or_else(|| sandbox.call(0, 1))
        {
            return Err(text(error));
        }

        let harness = sandbox.lua().reference();

        let mut finder = Self {
            sandbox,
            harness,
            surroundings: harness,
        };

        finder.surroundings = finder.pure_surroundings()?;

        Ok(finder)
    }

    fn pure_surroundings(&mut self) -> Result<c_int, String> {
        let paths: Vec<&str> = functions()
            .iter()
            .map(|function| function.path.as_str())
            .chain(LANGUAGE)
            .collect();

        let lua = self.sandbox.lua();
        lua.push_reference(self.harness);
        lua.get_field(-1, "surroundings");
        lua.remove(-2);
        lua.new_table();

        for (index, path) in paths.iter().enumerate() {
            lua.push_str(path);
            lua.raw_set_index(-2, index as i64 + 1);
        }

        self.kept_result(1)
    }

    fn kept_result(&mut self, arguments: c_int) -> Result<c_int, String> {
        match self.sandbox.call(arguments, 1) {
            Some(error) => Err(text(error)),
            None => Ok(self.sandbox.lua().reference()),
        }
    }

    fn push_tool(&mut self, name: &str, arguments: &[c_int]) {
        let lua = self.sandbox.lua();
        lua.push_reference(self.harness);
        lua.get_field(-1, name);
        lua.remove(-2);

        for argument in arguments {
            lua.push_reference(*argument);
        }
    }

    /// Runs the code and keeps what it returns.
    pub fn evaluated(&mut self, source: &str) -> Result<c_int, String> {
        let code = format!("local _ENV <const> = ... {source}");

        if let Some(error) = self.sandbox.load(code.as_bytes(), CHUNK, Mode::Text) {
            return Err(text(error));
        }

        self.sandbox.lua().push_reference(self.surroundings);

        self.kept_result(1)
    }

    pub fn release(&mut self, reference: c_int) {
        self.sandbox.lua().release(reference);
    }

    /// Whether one of the calls gives the answers of the examples.
    pub fn fit(&mut self, examples: c_int, calls: c_int, position: usize) -> Option<Fit> {
        self.push_tool("fit", &[examples, calls]);
        let lua = self.sandbox.lua();
        lua.raw_get_index(-1, position as i64);
        lua.remove(-2);

        if self.sandbox.call(2, 1).is_some() {
            return None;
        }

        let lua = self.sandbox.lua();
        let answer = lua.text(-1);
        lua.pop(1);

        match answer.as_deref() {
            Some("exact") => Some(Fit::Exact),
            Some("partial") => Some(Fit::Partial),
            _ => None,
        }
    }

    /// The rows that the function has an answer for, as examples.
    pub fn answered(&mut self, rows: c_int, function: c_int) -> Result<c_int, String> {
        self.push_tool("answered", &[rows, function]);

        self.kept_result(2)
    }

    pub fn answers(&mut self, examples: c_int) -> Answers {
        self.push_tool("answers", &[examples]);

        if self.sandbox.call(1, 1).is_some() {
            return Answers::None;
        }

        let lua = self.sandbox.lua();
        let answers = lua.text(-1);
        lua.pop(1);

        match answers.as_deref() {
            Some("several") => Answers::Several,
            Some("given back") => Answers::GivenBack,
            Some("same") => Answers::Same,
            _ => Answers::None,
        }
    }
}
