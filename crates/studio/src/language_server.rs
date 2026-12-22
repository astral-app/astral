use std::io::{BufReader, Cursor};
use std::sync::Mutex;

use astral_lint::syntax;
use astral_lsp::Server;
use serde_json::Value;

static SERVER: Mutex<Option<Server>> = Mutex::new(None);

fn syntax_error(source: &str) -> Option<String> {
    syntax::parse(source).err()
}

fn replies(written: Vec<u8>) -> Vec<Value> {
    let mut reader = BufReader::new(Cursor::new(written));
    std::iter::from_fn(|| astral_lsp::framing::read_message(&mut reader)).collect()
}

pub fn answer(input: &str) -> Result<Value, String> {
    let message: Value = serde_json::from_str(input).map_err(|error| error.to_string())?;
    let mut held = SERVER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let server = held.get_or_insert_with(|| Server::new(syntax_error, env!("CARGO_PKG_VERSION")));
    let mut written = Vec::new();

    if !server.handle(&message, &mut written) {
        *held = None;
    }

    Ok(Value::Array(replies(written)))
}
