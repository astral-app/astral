use std::io::BufRead;

use serde_json::Value;

const LENGTH_HEADER: &str = "content-length:";

pub fn read_message(input: &mut impl BufRead) -> Option<Value> {
    let mut length = None;

    loop {
        let mut line = String::new();

        if input.read_line(&mut line).ok()? == 0 {
            return None;
        }

        let line = line.trim_end();

        if line.is_empty() {
            break;
        }

        if let Some(value) = line.to_ascii_lowercase().strip_prefix(LENGTH_HEADER) {
            length = value.trim().parse::<usize>().ok();
        }
    }

    let mut body = vec![0; length?];
    input.read_exact(&mut body).ok()?;

    serde_json::from_slice(&body).ok()
}

pub fn frame(message: &Value) -> Vec<u8> {
    let body = message.to_string();

    format!("Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}
