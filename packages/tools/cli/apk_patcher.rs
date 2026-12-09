use std::path::{Path, PathBuf};

use crate::apk_signing::{self, DebugKey};
use crate::axml;
use crate::ipa_archive::{self as archive, Action, Addition, Ipa};
use crate::zip_align;

const MANIFEST: &str = "AndroidManifest.xml";
const LOADER_FACTORY: &str = "app.astral.android.Loader";
const LOADER_MIN_SDK: u32 = 28;
const LOADER_CONFIG: &str = "assets/astral-loader.properties";
const RESOURCES: &str = "assets/astral/";
const LIBRARY: &str = "libastral.so";
const SIGNING_KEY: &str = "ASTRAL_ANDROID_SIGNING_KEY";
const SIGNING_CERTIFICATE: &str = "ASTRAL_ANDROID_SIGNING_CERTIFICATE";
pub const SIDELOAD_ABI: &str = "arm64-v8a";
const FILE_MODE: u32 = 0o644;

pub struct Loader {
    stub: Vec<u8>,
    library: Vec<u8>,
    resources: Vec<(String, Vec<u8>)>,
    key: DebugKey,
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|error| format!("Failed to read {}: {error}", path.display()))
}

fn resource_files(root: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut paths: Vec<PathBuf> = Vec::new();
    crate::files::walk(root, &|_| false, &mut |path| {
        if path.is_file() {
            paths.push(path.to_path_buf());
        }
    });
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let relative = path
                .strip_prefix(root)
                .map_err(|error| error.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            Ok((format!("{RESOURCES}{relative}"), read(path)?))
        })
        .collect()
}

fn decoded(name: &str) -> Option<Result<Vec<u8>, String>> {
    let value = std::env::var(name)
        .ok()
        .filter(|value| !value.trim().is_empty())?;
    Some(
        base64::Engine::decode(&base64::engine::general_purpose::STANDARD, value.trim())
            .map_err(|error| format!("{name} is not base64: {error}")),
    )
}

pub fn signing_key() -> Result<DebugKey, String> {
    let (Some(key), Some(certificate)) = (decoded(SIGNING_KEY), decoded(SIGNING_CERTIFICATE))
    else {
        return apk_signing::debug_key();
    };
    let (key, certificate) = (key?, certificate?);
    let directory = std::env::temp_dir().join(format!("astral-android-key-{}", std::process::id()));
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let loaded = std::fs::write(directory.join("android-debug-key.pk8"), key)
        .and_then(|()| std::fs::write(directory.join("android-debug-certificate.der"), certificate))
        .map_err(|error| error.to_string())
        .and_then(|()| apk_signing::debug_key_in(&directory));
    let _ = std::fs::remove_dir_all(&directory);
    loaded
}

pub fn loader(stub: &Path, library: &Path, resources: &Path) -> Result<Loader, String> {
    Ok(Loader {
        stub: read(stub)?,
        library: read(library)?,
        resources: resource_files(resources)?,
        key: signing_key()?,
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn loader_config(original_factory: Option<&str>, original_signature: &str) -> String {
    let factory = original_factory
        .map(|factory| format!("factory={factory}\n"))
        .unwrap_or_default();
    format!("{factory}signature={original_signature}\n")
}

pub fn loader_manifest(manifest: &[u8]) -> Result<(Vec<u8>, Option<String>), String> {
    let raised = axml::raise_min_sdk(manifest, LOADER_MIN_SDK)?;
    axml::replace_attribute(
        &raised,
        "application",
        "appComponentFactory",
        LOADER_FACTORY,
    )
}

fn code_number(name: &str) -> Option<u32> {
    let number = name.strip_prefix("classes")?.strip_suffix(".dex")?;
    if number.is_empty() {
        return Some(1);
    }
    number.parse().ok().filter(|number| *number > 1)
}

pub fn shifted_code_name(name: &str) -> Option<String> {
    code_number(name).map(|number| format!("classes{}.dex", number + 1))
}

fn addition(name: String, data: Vec<u8>) -> Addition {
    Addition {
        name,
        mode: FILE_MODE,
        data,
    }
}

pub fn embed_loader(apk: &Path, loader: &Loader) -> Result<(), String> {
    let original = read(apk)?;
    let signature = hex(&apk_signing::signer_certificate(&original)?);
    let mut opened = Ipa::open(apk)?;
    let (manifest, factory) = loader_manifest(&opened.read(MANIFEST)?)?;
    let mut additions = vec![
        addition("classes.dex".into(), loader.stub.clone()),
        addition(
            format!("lib/{SIDELOAD_ABI}/{LIBRARY}"),
            loader.library.clone(),
        ),
        addition(
            LOADER_CONFIG.into(),
            loader_config(factory.as_deref(), &signature).into_bytes(),
        ),
    ];
    for name in opened.names() {
        if let Some(shifted) = shifted_code_name(&name) {
            additions.push(addition(shifted, opened.read(&name)?));
        }
    }
    additions.extend(
        loader
            .resources
            .iter()
            .map(|(name, data)| addition(name.clone(), data.clone())),
    );
    drop(opened);
    archive::rewrite(
        apk,
        "loader",
        |name| {
            if code_number(name).is_some() || name.starts_with(RESOURCES) || name == LOADER_CONFIG {
                Action::Drop
            } else if name == MANIFEST {
                let manifest = manifest.clone();
                Action::Patch(Box::new(move |_| Ok(manifest)))
            } else {
                Action::Keep
            }
        },
        additions,
    )
}

pub fn is_jar_signature(name: &str) -> bool {
    name.strip_prefix("META-INF/").is_some_and(|file| {
        !file.contains('/')
            && (file == "MANIFEST.MF"
                || [".SF", ".RSA", ".DSA", ".EC"]
                    .iter()
                    .any(|suffix| file.ends_with(suffix)))
    })
}

fn strip_jar_signature(apk: &Path) -> Result<(), String> {
    if !Ipa::open(apk)?
        .names()
        .iter()
        .any(|name| is_jar_signature(name))
    {
        return Ok(());
    }
    archive::rewrite(
        apk,
        "jar-signature",
        |name| {
            if is_jar_signature(name) {
                Action::Drop
            } else {
                Action::Keep
            }
        },
        Vec::new(),
    )
}

pub fn seal(apk: &Path, loader: &Loader) -> Result<(), String> {
    strip_jar_signature(apk)?;
    let aligned = zip_align::align(&read(apk)?)?;
    let signed = apk_signing::sign_v2(&aligned, &loader.key)?;
    std::fs::write(apk, signed)
        .map_err(|error| format!("Failed to write {}: {error}", apk.display()))
}
