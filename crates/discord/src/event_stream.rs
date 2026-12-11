use serde_json::{Value, json};

pub const MAX_LINE_BYTES: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub name: String,
    pub data: String,
    pub id: String,
}

impl Event {
    pub fn to_json(&self) -> Value {
        json!({ "event": self.name, "data": self.data, "id": self.id })
    }
}

#[derive(Debug, Default)]
pub struct Parser {
    pending: Vec<u8>,
    name: String,
    data: Vec<String>,
    last_id: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct LineTooLong;

impl Parser {
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Vec<Event>, LineTooLong> {
        self.pending.extend_from_slice(bytes);
        let mut events = Vec::new();
        let mut start = 0;

        while let Some(offset) = self.pending[start..].iter().position(|byte| *byte == b'\n') {
            let end = start + offset;
            let line = self.pending[start..end]
                .strip_suffix(b"\r")
                .unwrap_or(&self.pending[start..end]);
            let line = String::from_utf8_lossy(line).into_owned();
            start = end + 1;

            if let Some(event) = self.line(&line) {
                events.push(event);
            }
        }

        self.pending.drain(..start);

        if self.pending.len() > MAX_LINE_BYTES {
            return Err(LineTooLong);
        }

        Ok(events)
    }

    fn line(&mut self, line: &str) -> Option<Event> {
        if line.is_empty() {
            return self.dispatch();
        }

        if line.starts_with(':') {
            return None;
        }

        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);

        match field {
            "data" => self.data.push(value.to_owned()),
            "event" => value.clone_into(&mut self.name),
            "id" if !value.contains('\0') => value.clone_into(&mut self.last_id),
            _ => {}
        }

        None
    }

    fn dispatch(&mut self) -> Option<Event> {
        let name = std::mem::take(&mut self.name);

        if self.data.is_empty() {
            return None;
        }

        let data = std::mem::take(&mut self.data).join("\n");

        let name = if name.is_empty() {
            "message".to_owned()
        } else {
            name
        };

        Some(Event {
            name,
            data,
            id: self.last_id.clone(),
        })
    }
}
