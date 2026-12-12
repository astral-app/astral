use std::sync::OnceLock;

pub use astral_lint::signatures::{Param, Signature, parse};

const LIBRARY: &str = include_str!("../../../../packages/sdk/library/astral.lua");

pub fn library() -> &'static [Signature] {
    static PARSED: OnceLock<Vec<Signature>> = OnceLock::new();

    PARSED.get_or_init(|| parse(LIBRARY))
}
