use std::io::{BufReader, Cursor};
use std::sync::Mutex;

use astral_lsp::Server;
use astral_lua::compiler::{editor_warnings, syntax_error};
use serde_json::Value;

static SERVER: Mutex<Option<Server>> = Mutex::new(None);

fn replies(written: Vec<u8>) -> Vec<Value> {
    let mut reader = BufReader::new(Cursor::new(written));
    std::iter::from_fn(|| astral_lsp::framing::read_message(&mut reader)).collect()
}

pub fn answer(message: &Value) -> Result<Vec<Value>, String> {
    let mut held = SERVER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let server = held.get_or_insert_with(|| {
        Server::new(syntax_error, env!("CARGO_PKG_VERSION")).with_warnings(editor_warnings)
    });
    let mut written = Vec::new();

    if !server.handle(message, &mut written) {
        *held = None;
    }

    Ok(replies(written))
}
