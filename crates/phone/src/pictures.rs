use std::collections::BTreeMap;

use astral_core::app;
use serde_json::Value;

const RESOURCE: &str = "res://";
const FILE: &str = "file://";
pub const SCHEME: &str = "phone:";

#[derive(Default)]
pub struct Pictures {
    known: BTreeMap<String, Option<String>>,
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
        if !address.starts_with(RESOURCE) && !address.starts_with(FILE) {
            return None;
        }

        if !self.known.contains_key(address) {
            self.known.insert(address.to_owned(), Self::find(address));
        }

        self.known.get(address).cloned().flatten()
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
