use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use astral_core::lua::platform_constants;
use astral_core::lua::plugins::package;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::pkcs8::DecodePrivateKey;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::flags::{Flags, environment};
use crate::repo;

const SHA256_HEX_LENGTH: usize = 64;
const SIGNATURE_VERSION: &str = "astral-plugin-v2";

#[derive(Deserialize, Default)]
pub struct Manifest {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub main: String,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub min_api_version: String,
}

#[derive(Deserialize, Default)]
pub struct PluginSignature {
    #[serde(default)]
    pub signature: String,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
}

pub fn read_manifest(folder: &Path) -> Result<Manifest, String> {
    let text = repo::read(&folder.join("manifest.toml"))?;
    let mut manifest: Manifest = toml::from_str(&text)
        .map_err(|error| format!("{}/manifest.toml: {error}", name_of(folder)))?;

    if manifest.main.is_empty() {
        manifest.main = "main.lua".into();
    }

    Ok(manifest)
}

pub fn name_of(folder: &Path) -> String {
    folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub fn plugin_modules(folder: &Path) -> Result<Vec<String>, String> {
    fn walk(root: &Path, directory: &Path, modules: &mut Vec<String>) -> Result<(), String> {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(directory)
            .map_err(|error| error.to_string())?
            .flatten()
            .map(|entry| entry.path())
            .collect();
        entries.sort();

        for entry in entries {
            let relative = entry
                .strip_prefix(root)
                .map_err(|error| error.to_string())?
                .to_string_lossy()
                .replace('\\', "/");

            if entry.is_dir() {
                if relative != "tests" {
                    walk(root, &entry, modules)?;
                }
            } else if entry
                .extension()
                .is_some_and(|extension| extension == "lua")
            {
                modules.push(relative);
            }
        }

        Ok(())
    }

    let mut modules = Vec::new();
    walk(folder, folder, &mut modules)?;

    Ok(modules)
}

pub fn bytecode_path(source: &str) -> String {
    format!("{}.luac", source.strip_suffix(".lua").unwrap_or(source))
}

fn platform_bytecode_path(source: &str, platform: &str) -> String {
    format!(
        "{}.{platform}.luac",
        source.strip_suffix(".lua").unwrap_or(source)
    )
}

fn translation_call_starts(code: &str, source: &[u8]) -> Vec<usize> {
    let pattern =
        regex::Regex::new(r"(?:^|[^\w.:])(?:astral\.i18n\.)?t\s*\(").expect("valid pattern");

    pattern
        .find_iter(code)
        .map(|found| {
            let spaces = source[found.end()..]
                .iter()
                .take_while(|byte| byte.is_ascii_whitespace())
                .count();

            found.end() + spaces
        })
        .collect()
}

fn quoted_key(source: &[u8], start: usize) -> Option<(usize, &str)> {
    let quote = *source.get(start)?;

    if quote != b'"' && quote != b'\'' {
        return None;
    }

    let length = source[start + 1..].iter().position(|byte| *byte == quote)?;
    let key = std::str::from_utf8(&source[start + 1..start + 1 + length]).ok()?;

    key.bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'.' || byte == b'-')
        .then_some((start + length + 2, key))
}

fn understands_string_ids(folder: &Path) -> Result<bool, String> {
    let manifest = read_manifest(folder)?;

    Ok(package::ApiVersion::parse(&manifest.min_api_version)
        .is_some_and(|minimum| minimum >= package::STRING_ID_API))
}

pub fn with_string_ids(source: &[u8], ids: &[String]) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(source) else {
        return source.to_vec();
    };

    if ids.is_empty() {
        return source.to_vec();
    }

    let code = astral_lint::mask::code_mask(text);
    let mut output = Vec::with_capacity(source.len());
    let mut copied = 0;

    for start in translation_call_starts(&code, source) {
        let Some((end, key)) = quoted_key(source, start) else {
            continue;
        };

        let Ok(id) = ids.binary_search_by(|known| known.as_str().cmp(key)) else {
            continue;
        };

        output.extend_from_slice(&source[copied..start]);
        output.extend_from_slice(id.to_string().as_bytes());
        copied = end;
    }

    output.extend_from_slice(&source[copied..]);

    output
}

fn compiled_variants(
    chunk: &str,
    source: &str,
    bytes: &[u8],
    compile: Compiler,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    if !platform_constants::uses_constants(bytes) {
        return Ok(vec![(bytecode_path(source), compile(chunk, bytes)?)]);
    }

    platform_constants::PLATFORMS
        .iter()
        .map(|platform| {
            let folded = crate::platform_folding::fold(bytes, platform);
            let code = platform_constants::with_defines(&folded, platform);
            Ok((
                platform_bytecode_path(source, platform),
                compile(chunk, &code)?,
            ))
        })
        .collect()
}

fn module_variants(
    folder: &Path,
    chunk: &str,
    module: &str,
    compile: Compiler,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let source = folder.join(module);
    let bytes = std::fs::read(&source).map_err(|error| format!("{module}: {error}"))?;

    let bytes = if understands_string_ids(folder)? {
        with_string_ids(&bytes, &package::string_ids(folder))
    } else {
        bytes
    };

    astral_core::lua::compiler::from_folder(folder, || {
        compiled_variants(chunk, module, &bytes, compile)
    })
    .map_err(|error| format!("{module}: {error}"))
}

pub fn signed_paths(folder: &Path) -> Result<Vec<String>, String> {
    let manifest = read_manifest(folder)?;
    let mut paths: std::collections::BTreeSet<String> = pack_paths(folder)?
        .into_iter()
        .filter(|path| path != "README.md" && path.split('/').next() != Some("tests"))
        .collect();
    paths.insert("manifest.toml".to_owned());
    paths.insert(manifest.main.clone());

    for module in plugin_modules(folder)? {
        let bytes =
            std::fs::read(folder.join(&module)).map_err(|error| format!("{module}: {error}"))?;

        if platform_constants::uses_constants(&bytes) {
            for platform in platform_constants::PLATFORMS {
                paths.insert(platform_bytecode_path(&module, platform));
            }
        } else {
            paths.insert(bytecode_path(&module));
        }

        paths.insert(module);
    }

    Ok(paths.into_iter().collect())
}

const LFS_POINTER: &[u8] = b"version https://git-lfs.github.com/spec/v1\n";

fn lfs_digest(data: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(data.strip_prefix(LFS_POINTER)?).ok()?;

    text.lines()
        .find_map(|line| line.strip_prefix("oid sha256:"))
        .filter(|oid| {
            oid.len() == SHA256_HEX_LENGTH && oid.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .map(str::to_owned)
}

fn digest(path: &Path) -> Result<String, String> {
    let data = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;

    if let Some(oid) = lfs_digest(&data) {
        return Ok(oid);
    }

    Ok(Sha256::digest(&data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

pub fn signature_message(files: &BTreeMap<String, String>) -> Vec<u8> {
    let mut message = format!("{SIGNATURE_VERSION}\n");

    for (path, sum) in files {
        message.push_str(&format!("{path} {sum}\n"));
    }

    message.into_bytes()
}

pub fn public_key() -> Result<VerifyingKey, String> {
    let text = repo::read(&repo::path(&["keys", "plugin-signing.pub"]))?;
    let bytes = STANDARD
        .decode(text.trim())
        .map_err(|_| "keys/plugin-signing.pub is not a base64 Ed25519 public key")?;
    let bytes: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "keys/plugin-signing.pub is not a base64 Ed25519 public key")?;

    VerifyingKey::from_bytes(&bytes)
        .map_err(|_| "keys/plugin-signing.pub is not a base64 Ed25519 public key".into())
}

pub fn private_key(path: &str) -> Result<SigningKey, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("signing key not found: {error}"))?;

    SigningKey::from_pkcs8_pem(&text)
        .map_err(|error| format!("signing key is not an Ed25519 PKCS#8 PEM: {error}"))
}

pub fn pack_paths(folder: &Path) -> Result<Vec<String>, String> {
    fn walk(root: &Path, directory: &Path, paths: &mut Vec<String>) -> Result<(), String> {
        for entry in std::fs::read_dir(directory)
            .map_err(|error| error.to_string())?
            .flatten()
        {
            let entry = entry.path();

            if name_of(&entry).starts_with('.') {
                continue;
            }

            if entry.is_dir() {
                walk(root, &entry, paths)?;
                continue;
            }

            let relative = entry
                .strip_prefix(root)
                .map_err(|error| error.to_string())?
                .to_string_lossy()
                .replace('\\', "/");

            if relative != "signature" {
                paths.push(relative);
            }
        }

        Ok(())
    }

    let mut paths = Vec::new();
    walk(folder, folder, &mut paths)?;
    paths.sort();

    Ok(paths)
}

fn digests(folder: &Path, paths: Vec<String>) -> Result<BTreeMap<String, String>, String> {
    paths
        .into_iter()
        .map(|path| Ok((path.clone(), digest(&folder.join(&path))?)))
        .collect()
}

fn plugin_files(folder: &Path) -> Result<BTreeMap<String, String>, String> {
    digests(folder, signed_paths(folder)?)
}

fn pack_files(folder: &Path) -> Result<BTreeMap<String, String>, String> {
    digests(folder, pack_paths(folder)?)
}

type Compiler = fn(&str, &[u8]) -> Result<Vec<u8>, String>;

pub fn compile_lua(chunk: &str, source: &[u8]) -> Result<Vec<u8>, String> {
    compile_with(chunk, source, astral_pluto::compile_optimized)
}

fn compile_lua_plain(chunk: &str, source: &[u8]) -> Result<Vec<u8>, String> {
    compile_with(chunk, source, astral_pluto::compile)
}

fn compile_with(
    chunk: &str,
    source: &[u8],
    compile: fn(&[u8], &str) -> astral_pluto::Result<Vec<u8>>,
) -> Result<Vec<u8>, String> {
    let desugared = astral_core::lua::fn_keyword::desugar(source);
    let bytecode = compile(&desugared, chunk)
        .map_err(|error| format!("{}:{error}", chunk.trim_start_matches('=')))?;
    astral_pluto::verify(&bytecode).map_err(|error| {
        format!(
            "{}: compiled bytecode {error}",
            chunk.trim_start_matches('=')
        )
    })?;
    Ok(bytecode)
}

fn module_chunk(identifier: &str, main: &str, module: &str) -> String {
    if module == main {
        return format!("={identifier}");
    }

    format!(
        "={identifier}/{}",
        module
            .strip_suffix(".lua")
            .unwrap_or(module)
            .replace('/', ".")
    )
}

pub fn compile_plugin(folder: &Path) -> Result<(), String> {
    let manifest = read_manifest(folder)?;
    let mut stale = Vec::new();

    for directory in std::iter::once(folder.to_path_buf()).chain(
        std::fs::read_dir(folder)
            .map_err(|error| error.to_string())?
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir()),
    ) {
        for entry in std::fs::read_dir(&directory)
            .map_err(|error| error.to_string())?
            .flatten()
        {
            if entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "luac")
            {
                stale.push(entry.path());
            }
        }
    }

    for path in stale {
        std::fs::remove_file(&path).map_err(|error| error.to_string())?;
    }

    check_requires(folder)?;

    for module in plugin_modules(folder)? {
        for (path, bytecode) in module_variants(
            folder,
            &module_chunk(&manifest.id, &manifest.main, &module),
            &module,
            compile_lua,
        )? {
            std::fs::write(folder.join(&path), bytecode)
                .map_err(|error| format!("{path}: {error}"))?;
        }
    }

    Ok(())
}

fn check_requires(folder: &Path) -> Result<(), String> {
    let modules = plugin_modules(folder)?;
    let shipped = modules.iter().cloned().collect();
    let missing = crate::plugin_requires::missing_modules(folder, &modules, &shipped);

    if missing.is_empty() {
        return Ok(());
    }

    Err(format!("{}: {}", name_of(folder), missing.join("; ")))
}

pub fn verify_bytecode(folder: &Path) -> Result<(), String> {
    let manifest = read_manifest(folder)?;
    check_requires(folder)?;

    for module in plugin_modules(folder)? {
        let chunk = module_chunk(&manifest.id, &manifest.main, &module);
        let optimized = module_variants(folder, &chunk, &module, compile_lua)?;
        let plain = module_variants(folder, &chunk, &module, compile_lua_plain)?;

        for ((path, rebuilt), (_, rebuilt_plain)) in optimized.into_iter().zip(plain) {
            let committed = std::fs::read(folder.join(&path)).unwrap_or_default();

            if committed != rebuilt && committed != rebuilt_plain {
                return Err(format!(
                    "{}/{path}: bytecode differs from its source; run whizzler astral sign",
                    name_of(folder)
                ));
            }
        }
    }

    Ok(())
}

pub type SignMessage<'a> = &'a dyn Fn(&[u8]) -> Result<String, String>;

pub fn write_plugin_signature(folder: &Path, key: &SigningKey) -> Result<(), String> {
    write_plugin_signature_with(folder, &|message| Ok(ed25519_signature(key, message)))
}

pub fn write_pack_signature(folder: &Path, key: &SigningKey) -> Result<(), String> {
    write_pack_signature_with(folder, &|message| Ok(ed25519_signature(key, message)))
}

pub fn write_plugin_signature_with(folder: &Path, sign: SignMessage) -> Result<(), String> {
    compile_plugin(folder)?;

    write_signature(folder, &plugin_files(folder)?, sign)
}

pub fn write_pack_signature_with(folder: &Path, sign: SignMessage) -> Result<(), String> {
    write_signature(folder, &pack_files(folder)?, sign)
}

fn ed25519_signature(key: &SigningKey, message: &[u8]) -> String {
    STANDARD.encode(key.sign(message).to_bytes())
}

fn write_signature(
    folder: &Path,
    files: &BTreeMap<String, String>,
    sign: SignMessage,
) -> Result<(), String> {
    let signature = sign(&signature_message(files))?;
    let mut document = format!("signature = \"{signature}\"\n\n[files]\n");

    for (path, sum) in files {
        document.push_str(&format!("\"{path}\" = \"{sum}\"\n"));
    }

    std::fs::write(folder.join("signature"), document).map_err(|error| error.to_string())
}

pub fn read_plugin_signature(folder: &Path) -> Result<PluginSignature, String> {
    toml::from_str(&repo::read(&folder.join("signature"))?).map_err(|error| error.to_string())
}

fn verify(key: &VerifyingKey, message: &[u8], encoded: &str) -> bool {
    let Ok(raw) = STANDARD.decode(encoded.trim()) else {
        return false;
    };

    let Ok(signature) = Signature::from_slice(&raw) else {
        return false;
    };

    key.verify(message, &signature).is_ok()
}

pub fn verify_plugin(folder: &Path, key: &VerifyingKey) -> Result<(), String> {
    verify_files(folder, plugin_files(folder), key)
}

pub fn verify_pack(folder: &Path, key: &VerifyingKey) -> Result<(), String> {
    verify_files(folder, pack_files(folder), key)
}

fn verify_files(
    folder: &Path,
    current: Result<BTreeMap<String, String>, String>,
    key: &VerifyingKey,
) -> Result<(), String> {
    let name = name_of(folder);
    let signature = read_plugin_signature(folder).map_err(|error| format!("{name}: {error}"))?;
    let current = current.map_err(|error| format!("{name}: {error}"))?;

    if current.len() != signature.files.len() {
        return Err(format!(
            "{name}: signature lists different files from the folder (run astral sign)"
        ));
    }

    for (path, sum) in &current {
        if signature.files.get(path) != Some(sum) {
            return Err(format!(
                "{name}: {path} changed since it was signed (run astral sign)"
            ));
        }
    }

    if !verify(
        key,
        &signature_message(&signature.files),
        &signature.signature,
    ) {
        return Err(format!("{name}: invalid signature (run astral sign)"));
    }

    Ok(())
}

pub fn verify_catalog(key: &VerifyingKey) -> Result<(), String> {
    let index = std::fs::read(repo::path(&[repo::CATALOG])).map_err(|error| error.to_string())?;
    let signature = repo::read(&repo::path(&["packages", "catalog", "index.toml.sig"]))?;

    if !verify(key, &index, &signature) {
        return Err("stale or invalid catalog signature (run astral sign)".into());
    }

    check_every_plugin_is_listed()?;
    crate::transparency::verify_current()
}

/// Checks every addon, its compiled code and the catalog against the release key.
pub fn verify_all() -> Result<(), String> {
    let key = public_key()?;
    let folders = repo::plugin_folders()?;

    for folder in &folders {
        verify_plugin(folder, &key)?;
        verify_bytecode(folder)?;
    }

    for folder in repo::internal_plugin_folders()? {
        verify_bytecode(&folder)?;
    }

    for folder in repo::pack_folders()? {
        verify_pack(&folder, &key)?;
    }

    verify_catalog(&key)
}

pub fn default_signing_key() -> String {
    let configured = environment("ASTRAL_SIGNING_KEY_FILE");

    if !configured.is_empty() {
        return configured;
    }

    format!(
        "{}/Library/Mobile Documents/com~apple~CloudDocs/astral-plugin-signing/astral-plugin-signing.pem",
        environment("HOME")
    )
}

fn signed_as_is(folder: &Path, files: &BTreeMap<String, String>, key: &SigningKey) -> bool {
    read_plugin_signature(folder).is_ok_and(|existing| {
        existing.files == *files
            && verify(
                &key.verifying_key(),
                &signature_message(files),
                &existing.signature,
            )
    })
}

fn missing_from(index: &str, folders: &[String]) -> Result<Vec<String>, String> {
    let catalog: toml::Table = index
        .parse()
        .map_err(|error| format!("the catalog is not valid: {error}"))?;
    let listed: std::collections::BTreeSet<&str> = catalog
        .get("plugins")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|plugin| plugin.get("id")?.as_str())
        .collect();

    Ok(folders
        .iter()
        .filter(|folder| !listed.contains(format!("astral.{folder}").as_str()))
        .cloned()
        .collect())
}

fn check_every_plugin_is_listed() -> Result<(), String> {
    let index = repo::read(&repo::path(&[repo::CATALOG]))?;
    let folders: Vec<String> = repo::plugin_folders()?
        .iter()
        .map(|folder| name_of(folder))
        .collect();
    let missing = missing_from(&index, &folders)?;

    if missing.is_empty() {
        return Ok(());
    }

    Err(format!(
        "the catalog does not list {} of {} plugins: {}",
        missing.len(),
        folders.len(),
        missing.join(", ")
    ))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("sign")
        .string("key", &default_signing_key())
        .boolean("changed")
        .parse(arguments)?;
    let key = private_key(&flags.get("key"))?;
    let only_changed = flags.flag("changed");
    let mut skipped = 0;

    for folder in repo::plugin_folders()? {
        if only_changed
            && plugin_files(&folder).is_ok_and(|files| signed_as_is(&folder, &files, &key))
            && verify_bytecode(&folder).is_ok()
        {
            skipped += 1;
            continue;
        }

        write_plugin_signature(&folder, &key)
            .map_err(|error| format!("{}: {error}", name_of(&folder)))?;
    }

    for folder in repo::pack_folders()? {
        if only_changed
            && pack_files(&folder).is_ok_and(|files| signed_as_is(&folder, &files, &key))
        {
            skipped += 1;
            continue;
        }

        write_pack_signature(&folder, &key)
            .map_err(|error| format!("{}: {error}", name_of(&folder)))?;
    }

    if only_changed {
        println!("{skipped} addons were already signed as they are");
    }

    for folder in repo::internal_plugin_folders()? {
        compile_plugin(&folder).map_err(|error| format!("{}: {error}", name_of(&folder)))?;
    }

    check_every_plugin_is_listed()?;
    crate::readme::regenerate()?;
    crate::languages::record(&repo::path(&["packages", "catalog"]))?;
    crate::theme_digests::record(
        &repo::path(&["packages", "catalog"]),
        &repo::path(&["packages", "addons", "themes"]),
    )?;
    crate::transparency::record()?;
    let index = std::fs::read(repo::path(&[repo::CATALOG])).map_err(|error| error.to_string())?;
    let signature = STANDARD.encode(key.sign(&index).to_bytes());

    std::fs::write(
        repo::path(&["packages", "catalog", "index.toml.sig"]),
        signature,
    )
    .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_catalog_without_a_plugin_is_noticed() {
        let index = "[[plugins]]\nid = \"astral.snow\"\n";
        let folders = ["snow".to_owned(), "waves".to_owned()];

        assert_eq!(missing_from(index, &folders).unwrap(), ["waves"]);
        assert_eq!(missing_from("", &folders).unwrap().len(), 2);
    }

    #[test]
    fn an_lfs_pointer_digests_to_the_file_it_stands_for() {
        let folder = std::env::temp_dir().join(format!("astral-lfs-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let real = folder.join("real.png");
        let pointer = folder.join("pointer.png");
        std::fs::write(&real, b"emoji").unwrap();
        let oid = digest(&real).unwrap();
        std::fs::write(
            &pointer,
            format!("version https://git-lfs.github.com/spec/v1\noid sha256:{oid}\nsize 5\n"),
        )
        .unwrap();

        assert_eq!(digest(&pointer).unwrap(), oid);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
