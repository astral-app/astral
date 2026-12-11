use std::fs::File;
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

static NEXT_BOUNDARY: AtomicU64 = AtomicU64::new(1);

pub struct Form {
    pub content_type: String,
    pub length: u64,
    head: Vec<u8>,
    path: PathBuf,
    tail: Vec<u8>,
}

pub struct Part<'a> {
    pub field: &'a str,
    pub filename: &'a str,
    pub content_type: &'a str,
}

fn boundary() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let count = NEXT_BOUNDARY.fetch_add(1, Ordering::Relaxed);

    format!("astral-{nanos:x}-{count:x}")
}

fn quoted(value: &str) -> String {
    value
        .chars()
        .filter(|character| !matches!(character, '\r' | '\n'))
        .map(|character| match character {
            '"' => "%22".to_owned(),
            other => other.to_string(),
        })
        .collect()
}

fn single_line(value: &str) -> String {
    value
        .chars()
        .filter(|character| !matches!(character, '\r' | '\n'))
        .collect()
}

pub fn encode(boundary: &str, fields: &[(String, String)], file: &Part) -> (Vec<u8>, Vec<u8>) {
    let mut head = String::new();

    for (name, value) in fields {
        head.push_str(&format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{}\"\r\n\r\n{value}\r\n",
            quoted(name)
        ));
    }

    head.push_str(&format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"{}\"; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n",
        quoted(file.field),
        quoted(file.filename),
        single_line(file.content_type)
    ));

    (
        head.into_bytes(),
        format!("\r\n--{boundary}--\r\n").into_bytes(),
    )
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or_default()
}

pub fn from_options(form: &Value) -> Result<Form, &'static str> {
    let file = form.get("file").ok_or("form has no file")?;
    let path = PathBuf::from(text(file, "path"));
    let size = std::fs::metadata(&path)
        .map_err(|_| "the picked file is gone")?
        .len();
    let fields: Vec<(String, String)> = form
        .get("fields")
        .and_then(Value::as_object)
        .map(|fields| {
            fields
                .iter()
                .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
                .collect()
        })
        .unwrap_or_default();
    let boundary = boundary();
    let (head, tail) = encode(
        &boundary,
        &fields,
        &Part {
            field: text(file, "field"),
            filename: text(file, "name"),
            content_type: text(file, "type"),
        },
    );

    Ok(Form {
        content_type: format!("multipart/form-data; boundary={boundary}"),
        length: head.len() as u64 + size + tail.len() as u64,
        head,
        path,
        tail,
    })
}

impl Form {
    pub fn reader(self) -> std::io::Result<impl Read + Send + 'static> {
        let file = File::open(&self.path)?;

        Ok(Cursor::new(self.head)
            .chain(file)
            .chain(Cursor::new(self.tail)))
    }
}
