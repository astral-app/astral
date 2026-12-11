use std::path::Path;

use serde_json::Value;

use crate::support::crypto::{hex, sha256};
use crate::support::files::read_text;

pub const BUNDLED: &str = "catalog/addons.zdict";
pub const EXTENSION: &str = ".zst";

pub struct Dictionary {
    bytes: Vec<u8>,
    digest: String,
}

pub fn bundled(resources: &Path) -> Option<Dictionary> {
    read_text(&resources.join(BUNDLED))
        .filter(|bytes| !bytes.is_empty())
        .map(|bytes| Dictionary {
            digest: hex(&sha256(&bytes)),
            bytes,
        })
}

impl Dictionary {
    pub fn advertised_by(&self, catalog: &Value) -> bool {
        catalog
            .get("astral")
            .and_then(|astral| astral.get("dictionary"))
            .and_then(Value::as_str)
            == Some(self.digest.as_str())
    }

    pub fn decompress(&self, data: &[u8], maximum: usize) -> Option<Vec<u8>> {
        zstd::bulk::Decompressor::with_dictionary(&self.bytes)
            .ok()?
            .decompress(data, maximum)
            .ok()
    }
}
