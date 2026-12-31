use std::sync::OnceLock;

pub use astral_lint::signatures::{Param, Signature, parse};

pub fn library() -> &'static [Signature] {
    static PARSED: OnceLock<Vec<Signature>> = OnceLock::new();

    PARSED.get_or_init(|| parse(&astral_supply::api()))
}
