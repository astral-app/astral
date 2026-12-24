use std::io::BufReader;

use astral_lua::compiler::syntax_error;

fn main() {
    let mut input = BufReader::new(std::io::stdin().lock());
    let mut output = std::io::stdout().lock();
    astral_lsp::serve(
        syntax_error,
        env!("CARGO_PKG_VERSION"),
        &mut input,
        &mut output,
    );
}
