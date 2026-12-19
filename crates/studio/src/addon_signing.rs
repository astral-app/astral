use std::collections::BTreeMap;

use astral_lint::toml_json;
use serde::Deserialize;
use serde_json::{Map, Value, json};

const MESSAGE_HEADER: &str = "astral-plugin-v2\n";
const ENTRY_FIELDS: [&str; 7] = [
    "id",
    "name",
    "version",
    "min_api_version",
    "description",
    "icon",
    "permissions",
];

#[derive(Deserialize)]
struct Digests {
    files: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct Signed {
    files: BTreeMap<String, String>,
    signature: String,
}

#[derive(Deserialize)]
struct CatalogChange {
    index: String,
    section: String,
    manifest: String,
    base: String,
}

fn signed(path: &str) -> bool {
    path != "README.md" && path != "signature" && path.split('/').next() != Some("tests")
}

fn kept(files: BTreeMap<String, String>) -> BTreeMap<String, String> {
    files.into_iter().filter(|(path, _)| signed(path)).collect()
}

pub fn signature_message(input: &str) -> Result<Value, String> {
    let Digests { files } = serde_json::from_str(input).map_err(|error| error.to_string())?;
    let files = kept(files);

    if !files.contains_key("manifest.toml") {
        return Err("the folder has no manifest.toml".to_owned());
    }

    let mut message = MESSAGE_HEADER.to_owned();

    for (path, digest) in &files {
        message.push_str(&format!("{path} {digest}\n"));
    }

    Ok(json!({ "message": message, "files": files }))
}

pub fn signature_document(input: &str) -> Result<Value, String> {
    let Signed { files, signature } =
        serde_json::from_str(input).map_err(|error| error.to_string())?;
    let mut document = format!("signature = \"{signature}\"\n\n[files]\n");

    for (path, digest) in kept(files) {
        document.push_str(&format!("\"{path}\" = \"{digest}\"\n"));
    }

    Ok(Value::String(document))
}

fn entry(manifest: &Value, base: &str) -> Result<Value, String> {
    let fields = manifest
        .as_object()
        .ok_or_else(|| "the manifest is not a table".to_owned())?;
    let mut entry = Map::new();

    for field in ENTRY_FIELDS {
        if let Some(value) = fields.get(field) {
            entry.insert(field.to_owned(), value.clone());
        }
    }

    if !entry.contains_key("id") {
        return Err("the manifest has no id".to_owned());
    }

    entry.insert("base".to_owned(), Value::String(base.to_owned()));

    if let Some(authors) = fields.get("authors") {
        entry.insert("authors".to_owned(), authors.clone());
    }

    Ok(Value::Object(entry))
}

pub fn catalog_with_addon(input: &str) -> Result<Value, String> {
    let change: CatalogChange = serde_json::from_str(input).map_err(|error| error.to_string())?;
    let manifest = toml_json::parse(&change.manifest)?;
    let added = entry(&manifest, &change.base)?;
    let mut index = if change.index.trim().is_empty() {
        Value::Object(Map::new())
    } else {
        toml_json::parse(&change.index)?
    };
    let tables = index
        .as_object_mut()
        .ok_or_else(|| "index.toml is not a table".to_owned())?;
    let section = tables
        .entry(change.section)
        .or_insert_with(|| Value::Array(Vec::new()))
        .as_array_mut()
        .ok_or_else(|| "that index.toml section is not a list".to_owned())?;

    match section
        .iter_mut()
        .find(|existing| existing.get("id") == added.get("id"))
    {
        Some(existing) => *existing = added,
        None => section.push(added),
    }

    Ok(Value::String(toml_json::stringify(&index)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    #[test]
    fn the_message_lists_signed_files_in_order_and_skips_tests_and_readme() {
        let input = json!({ "files": {
            "main.lua": DIGEST,
            "manifest.toml": DIGEST,
            "README.md": DIGEST,
            "tests/main.test.lua": DIGEST,
            "i18n/de.toml": DIGEST,
        }});
        let reply = signature_message(&input.to_string()).unwrap();

        assert_eq!(
            reply["message"],
            format!(
                "astral-plugin-v2\ni18n/de.toml {DIGEST}\nmain.lua {DIGEST}\nmanifest.toml {DIGEST}\n"
            )
        );
        assert_eq!(reply["files"].as_object().unwrap().len(), 3);
        assert!(
            signature_message(&json!({ "files": { "main.lua": DIGEST } }).to_string()).is_err()
        );
    }

    #[test]
    fn the_document_parses_back_to_the_same_files() {
        let input = json!({ "files": { "manifest.toml": DIGEST, "main.lua": DIGEST }, "signature": "c2ln" });
        let document = signature_document(&input.to_string()).unwrap();
        let parsed = toml_json::parse(document.as_str().unwrap()).unwrap();

        assert_eq!(parsed["signature"], "c2ln");
        assert_eq!(parsed["files"]["main.lua"], DIGEST);
    }

    #[test]
    fn an_addon_is_added_to_the_index_and_replaced_on_republish() {
        let manifest = "id = \"me.wave\"\nname = \"Wave\"\nversion = \"0.0.1\"\nmain = \"main.lua\"\npermissions = []\n\n[[authors]]\nname = \"me\"\n";
        let change = |index: &str, version: &str| {
            json!({
                "index": index,
                "section": "plugins",
                "manifest": manifest.replace("0.0.1", version),
                "base": "plugins/me.wave/",
            })
            .to_string()
        };
        let first = catalog_with_addon(&change("", "0.0.1")).unwrap();
        let first = first.as_str().unwrap();
        let second = catalog_with_addon(&change(first, "0.0.2")).unwrap();
        let parsed = toml_json::parse(second.as_str().unwrap()).unwrap();
        let plugins = parsed["plugins"].as_array().unwrap();

        assert_eq!(plugins.len(), 1);
        assert_eq!(plugins[0]["version"], "0.0.2");
        assert_eq!(plugins[0]["base"], "plugins/me.wave/");
        assert_eq!(plugins[0]["authors"][0]["name"], "me");
        assert!(plugins[0].get("main").is_none());
    }
}
