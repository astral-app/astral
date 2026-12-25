use std::collections::BTreeMap;

use astral_core::app;
use serde_json::Value;

const RESOURCE: &str = "res://";
const FILE: &str = "file://";
pub const SCHEME: &str = "phone:";

#[derive(Default)]
pub struct Pictures {
    known: BTreeMap<String, Option<String>>,
    uploads: BTreeMap<String, String>,
}

/// The id of an emoji or sticker in its address on Discord's file servers.
fn uploaded(address: &str) -> Option<&str> {
    let path = [
        "https://cdn.discordapp.com/",
        "https://media.discordapp.net/",
    ]
    .iter()
    .find_map(|host| address.strip_prefix(host))?;
    let name = path
        .strip_prefix("emojis/")
        .or_else(|| path.strip_prefix("stickers/"))?;

    name.split(['.', '?']).next()
}

impl Pictures {
    fn find(address: &str) -> Option<String> {
        let path = match address.strip_prefix(RESOURCE) {
            Some(name) => app::icon_path(name.split_once('#').map_or(name, |(name, _)| name)),
            None => address.strip_prefix(FILE)?.to_owned(),
        };

        (!path.is_empty()).then(|| format!("{SCHEME}{path}"))
    }

    fn replacement(&mut self, address: &str) -> Option<String> {
        if let Some(file) = uploaded(address).and_then(|id| self.uploads.get(id)) {
            return Some(file.clone());
        }

        if !address.starts_with(RESOURCE) && !address.starts_with(FILE) {
            return None;
        }

        if !self.known.contains_key(address) {
            self.known.insert(address.to_owned(), Self::find(address));
        }

        self.known.get(address).cloned().flatten()
    }

    /// Lends the files people added to the simulated server.
    pub fn lend(&mut self, uploads: &BTreeMap<String, String>) {
        if self.uploads.len() != uploads.len() || self.uploads.keys().ne(uploads.keys()) {
            self.uploads.clone_from(uploads);
        }
    }

    pub fn forget(&mut self) {
        self.known.clear();
    }

    pub fn resolve(&mut self, value: &mut Value) {
        match value {
            Value::String(address) => {
                if let Some(path) = self.replacement(address) {
                    *address = path;
                }
            }
            Value::Array(entries) => entries.iter_mut().for_each(|entry| self.resolve(entry)),
            Value::Object(fields) => fields.values_mut().for_each(|field| self.resolve(field)),
            _ => {}
        }
    }
}
