use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Value, json};

use crate::arsc;
use crate::axml;
use crate::ipa_archive::{self as archive, Action, Ipa};

const MANIFEST: &str = "AndroidManifest.xml";
const RESOURCES: &str = "resources.arsc";
const HOST: &str = "astral.llc";
const ADDONS: &str = "/addons/";
const NAMES_A_LISTING_NEVER_HAS: [&str; 2] = [r"/addons/.*\..*", "/addons/.*-.*"];
const ASSET_LINKS: &str = "assetlinks.json";

/// The addresses of addon pages. The lists beside them, such as `/addons/themes`, are single plain words, so an
/// addon whose ID is one too is written out.
pub fn addon_patterns(catalog: &str) -> Result<Vec<String>, String> {
    let catalog: toml::Table = catalog
        .parse()
        .map_err(|error| format!("the catalog is not TOML: {error}"))?;
    let plain: BTreeSet<&str> = catalog
        .values()
        .filter_map(toml::Value::as_array)
        .flatten()
        .filter_map(|addon| addon.get("id")?.as_str())
        .filter(|identifier| !identifier.contains(['.', '-']))
        .collect();

    Ok(NAMES_A_LISTING_NEVER_HAS
        .into_iter()
        .map(str::to_owned)
        .chain(
            plain
                .into_iter()
                .map(|identifier| format!("{ADDONS}{identifier}")),
        )
        .collect())
}

fn vouch_for_the_site(statements: &str) -> Result<String, String> {
    let mut statements: Vec<Value> = serde_json::from_str(statements)
        .map_err(|error| format!("Discord's asset statements are not JSON: {error}"))?;
    statements.insert(
        0,
        json!({
            "relation": ["delegate_permission/common.handle_all_urls"],
            "target": { "namespace": "web", "site": format!("https://{HOST}") },
        }),
    );

    Ok(Value::Array(statements).to_string())
}

pub struct Patched {
    pub manifest: Vec<u8>,
    pub table: Vec<u8>,
}

/// Lets the app open addon pages, and lets a browser tell the website that it is installed.
pub fn patched(
    manifest: &[u8],
    table: &[u8],
    patterns: &[String],
) -> Result<Option<Patched>, String> {
    let Some(manifest) = axml::add_web_links(manifest, HOST, patterns)? else {
        return Ok(None);
    };

    let stated = arsc::rewrite_text(
        table,
        |text| text.starts_with('[') && text.contains(ASSET_LINKS),
        vouch_for_the_site,
    )?;

    Ok(Some(Patched {
        manifest,
        table: stated.unwrap_or_else(|| table.to_vec()),
    }))
}

pub fn add(apk: &Path, patterns: &[String]) -> Result<bool, String> {
    let mut opened = Ipa::open(apk)?;
    let found = patched(&opened.read(MANIFEST)?, &opened.read(RESOURCES)?, patterns)?;
    drop(opened);

    let Some(Patched { manifest, table }) = found else {
        return Ok(false);
    };

    archive::rewrite(
        apk,
        "web-links",
        |name| {
            let replaced = match name {
                MANIFEST => manifest.clone(),
                RESOURCES => table.clone(),
                _ => return Action::Keep,
            };

            Action::Patch(Box::new(move |_| Ok(replaced)))
        },
        Vec::new(),
    )?;

    Ok(true)
}
