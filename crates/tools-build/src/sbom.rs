use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::flags::Flags;
use crate::repo;

const USAGE: &str = "usage: astral sbom --version <version> --output <file.cdx.json>";
pub const SHIPPED_CRATES: [&str; 3] = ["astral", "astral-android", "astral-tools"];
const SPEC_VERSION: &str = "1.6";
const UUID_BYTES: usize = 16;
const UUID_CUSTOM_VERSION: u8 = 0x80;
const UUID_VARIANT: u8 = 0x80;

struct Package {
    name: String,
    version: String,
    license: String,
    source: String,
}

fn packages(metadata: &Value) -> BTreeMap<String, Package> {
    metadata["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|package| {
            Some((
                package["id"].as_str()?.to_owned(),
                Package {
                    name: package["name"].as_str()?.to_owned(),
                    version: package["version"].as_str()?.to_owned(),
                    license: package["license"].as_str().unwrap_or_default().to_owned(),
                    source: package["source"].as_str().unwrap_or_default().to_owned(),
                },
            ))
        })
        .collect()
}

fn shipped_dependencies(node: &Value) -> Vec<String> {
    node["deps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|dependency| {
            dependency["dep_kinds"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|kind| kind["kind"].is_null())
        })
        .filter_map(|dependency| dependency["pkg"].as_str().map(str::to_owned))
        .collect()
}

pub fn reachable(metadata: &Value, roots: &[&str]) -> BTreeSet<String> {
    let names = packages(metadata);
    let graph: BTreeMap<String, Vec<String>> = metadata["resolve"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|node| Some((node["id"].as_str()?.to_owned(), shipped_dependencies(node))))
        .collect();
    let mut queue: VecDeque<String> = names
        .iter()
        .filter(|(_, package)| roots.contains(&package.name.as_str()) && package.source.is_empty())
        .map(|(id, _)| id.clone())
        .collect();
    let mut seen = BTreeSet::new();

    while let Some(id) = queue.pop_front() {
        if !seen.insert(id.clone()) {
            continue;
        }

        queue.extend(graph.get(&id).into_iter().flatten().cloned());
    }

    seen
}

fn purl(package: &Package) -> String {
    format!("pkg:cargo/{}@{}", package.name, package.version)
}

fn component(package: &Package) -> Value {
    let mut component = json!({
        "type": "library",
        "bom-ref": purl(package),
        "name": package.name,
        "version": package.version,
        "purl": purl(package),
    });

    if !package.license.is_empty() {
        component["licenses"] = json!([{ "expression": package.license }]);
    }

    component
}

fn serial_number(document: &Value) -> String {
    let digest = Sha256::digest(document.to_string());
    let mut bytes = [0; UUID_BYTES];
    bytes.copy_from_slice(&digest[..UUID_BYTES]);
    bytes[6] = (bytes[6] & 0x0f) | UUID_CUSTOM_VERSION;
    bytes[8] = (bytes[8] & 0x3f) | UUID_VARIANT;
    let hex = format!("{:032x}", u128::from_be_bytes(bytes));

    format!(
        "urn:uuid:{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

pub fn document(metadata: &Value, version: &str) -> Value {
    let names = packages(metadata);
    let components: Vec<Value> = reachable(metadata, &SHIPPED_CRATES)
        .iter()
        .filter_map(|id| names.get(id))
        .filter(|package| !package.source.is_empty())
        .map(component)
        .collect();

    let mut document = json!({
        "bomFormat": "CycloneDX",
        "specVersion": SPEC_VERSION,
        "version": 1,
        "metadata": {
            "component": {
                "type": "application",
                "bom-ref": format!("pkg:github/astral-app/astral@v{version}"),
                "name": "astral",
                "version": version,
            },
        },
        "components": components,
    });
    document["serialNumber"] = json!(serial_number(&document));

    document
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("sbom")
        .string("version", "")
        .string("output", "")
        .parse(arguments)?;
    let (version, output) = (flags.get("version"), flags.get("output"));

    if version.is_empty() || output.is_empty() {
        return Err(USAGE.into());
    }

    let text = repo::output(
        &repo::path(&[]),
        "cargo",
        &repo::strings(&["metadata", "--locked", "--format-version", "1"]),
    )?;
    let metadata: Value =
        serde_json::from_str(&text).map_err(|error| format!("cargo metadata: {error}"))?;
    let bom = serde_json::to_string_pretty(&document(&metadata, &version))
        .map_err(|error| error.to_string())?;
    std::fs::write(&output, bom).map_err(|error| format!("{output}: {error}"))
}
