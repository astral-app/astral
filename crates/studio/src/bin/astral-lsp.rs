use std::io::BufReader;

use astral_lsp::Server;
use astral_lua::compiler::{editor_warnings, syntax_error};

fn main() {
    astral_data::give_to_tools();
    let mut input = BufReader::new(std::io::stdin().lock());
    let mut output = std::io::stdout().lock();
    let server =
        Server::new(syntax_error, env!("CARGO_PKG_VERSION")).with_warnings(editor_warnings);
    astral_lsp::serve(server, &mut input, &mut output);
}
