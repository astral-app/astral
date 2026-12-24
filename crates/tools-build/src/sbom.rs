use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::Write;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::flags::Flags;
use crate::repo;

const USAGE: &str = "usage: astral sbom --version <version> --output <file.cdx.json>";
pub const SHIPPED_CRATES: [&str; 3] = ["astral-ios", "astral-android", "astral-tools"];
const DEPENDENCIES_VARIABLE: &str = "ASTRAL_DEPENDENCIES";
const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";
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

fn graph(metadata: &Value) -> BTreeMap<String, Vec<String>> {
    metadata["resolve"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|node| Some((node["id"].as_str()?.to_owned(), shipped_dependencies(node))))
        .collect()
}

pub fn reachable(metadata: &Value, roots: &[&str]) -> BTreeSet<String> {
    let names = packages(metadata);
    let graph = graph(metadata);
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

fn audit_source(source: &str) -> &'static str {
    match source {
        "" => "local",
        CRATES_IO => "crates.io",
        _ if source.starts_with("git+") => "git",
        _ => "registry",
    }
}

/// The dependency list `cargo audit bin` reads, in cargo-auditable's format.
pub fn audit_data(metadata: &Value, root: &str) -> Value {
    let names = packages(metadata);
    let graph = graph(metadata);
    let mut included: Vec<(String, &Package)> = reachable(metadata, &[root])
        .into_iter()
        .filter_map(|id| names.get(&id).map(|package| (id, package)))
        .collect();
    included.sort_by(|(_, left), (_, right)| {
        (&left.name, &left.version, &left.source).cmp(&(&right.name, &right.version, &right.source))
    });
    let positions: BTreeMap<&str, usize> = included
        .iter()
        .enumerate()
        .map(|(position, (id, _))| (id.as_str(), position))
        .collect();
    let listed: Vec<Value> = included
        .iter()
        .map(|(id, package)| {
            let mut entry = json!({
                "name": package.name,
                "version": package.version,
                "source": audit_source(&package.source),
            });
            let dependencies: BTreeSet<usize> = graph
                .get(id)
                .into_iter()
                .flatten()
                .filter_map(|dependency| positions.get(dependency.as_str()).copied())
                .collect();

            if !dependencies.is_empty() {
                entry["dependencies"] = json!(dependencies);
            }

            if package.name == root && package.source.is_empty() {
                entry["root"] = json!(true);
            }

            entry
        })
        .collect();

    json!({ "packages": listed })
}

/// Writes the dependency list a phone library embeds and names the variable its build script reads.
pub fn embedded(root: &str, triple: &str) -> Result<(String, String), String> {
    let metadata = metadata(&["--filter-platform", triple])?;
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    encoder
        .write_all(audit_data(&metadata, root).to_string().as_bytes())
        .map_err(|error| error.to_string())?;
    let data = encoder.finish().map_err(|error| error.to_string())?;
    let file = repo::path(&["target", "dependencies", &format!("{root}.zlib")]);
    std::fs::create_dir_all(file.with_file_name("")).map_err(|error| error.to_string())?;
    std::fs::write(&file, data).map_err(|error| format!("{}: {error}", file.display()))?;

    Ok((DEPENDENCIES_VARIABLE.to_owned(), repo::text(&file)))
}

fn metadata(extra: &[&str]) -> Result<Value, String> {
    let mut arguments = repo::strings(&["metadata", "--format-version", "1"]);
    arguments.extend(repo::strings(extra));
    let text = repo::output(&repo::path(&[]), "cargo", &arguments)?;

    serde_json::from_str(&text).map_err(|error| format!("cargo metadata: {error}"))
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

    let metadata = metadata(&["--locked"])?;
    let bom = serde_json::to_string_pretty(&document(&metadata, &version))
        .map_err(|error| error.to_string())?;
    std::fs::write(&output, bom).map_err(|error| format!("{output}: {error}"))
}
