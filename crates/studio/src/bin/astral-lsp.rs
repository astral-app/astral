use std::io::BufReader;

use astral_lua::api::Mode;
use astral_lua::handle::OwnedLua;

const CHUNK_NAME: &str = "=main.lua";

fn compile_error(source: &str) -> Option<String> {
    let mut lua = OwnedLua::new();

    if lua.load(source.as_bytes(), CHUNK_NAME, Mode::Text) {
        return None;
    }

    Some(lua.text(-1).unwrap_or_else(|| "syntax error".to_owned()))
}

fn main() {
    let mut input = BufReader::new(std::io::stdin().lock());
    let mut output = std::io::stdout().lock();
    astral_lsp::serve(
        compile_error,
        env!("CARGO_PKG_VERSION"),
        &mut input,
        &mut output,
    );
}
