use std::path::{Path, PathBuf};

use crate::android_stub::LoaderConfig;
use crate::apk_signing::{self, DebugKey};
use crate::axml;
use crate::ipa_archive::{self as archive, Action, Addition, Ipa};
use crate::zip_align;

const MANIFEST: &str = "AndroidManifest.xml";
const LOADER_FACTORY: &str = "app.astral.android.Loader";
const LOADER_MIN_SDK: u32 = 28;
const RESOURCES: &str = "assets/astral/";
pub(crate) const LIBRARY: &str = "libastral.so";
const SIGNING_KEY: &str = "ASTRAL_ANDROID_SIGNING_KEY";
const SIGNING_CERTIFICATE: &str = "ASTRAL_ANDROID_SIGNING_CERTIFICATE";
const REPLACEMENT_PROOF: &str = "ASTRAL_ANDROID_REPLACEMENT_PROOF";
pub const SIDELOAD_ABI: &str = "arm64-v8a";
const FILE_MODE: u32 = 0o644;
pub const DISCORD_PACKAGE: &str = "com.discord";
const PROOF_FILE: &str = "android-replacement-proof.bin";

pub struct Loader {
    pub(crate) library: Vec<u8>,
    pub(crate) resources: Vec<(String, Vec<u8>)>,
    pub(crate) key: DebugKey,
}

/// Where the patched app keeps astral's library and files.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    InsideDiscord,
    SeparatePart,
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
    let loaded = std::fs::write(directory.join(apk_signing::KEY_FILE), key)
        .and_then(|()| std::fs::write(directory.join(apk_signing::CERTIFICATE_FILE), certificate))
        .map_err(|error| error.to_string())
        .and_then(|()| apk_signing::debug_key_in(&directory));
    let _ = std::fs::remove_dir_all(&directory);
    loaded
}

/// Signs an aligned APK for release. Once the release key is a replacement, the proof of that goes along.
pub fn sign(aligned: &[u8], key: &DebugKey) -> Result<Vec<u8>, String> {
    match decoded(REPLACEMENT_PROOF) {
        Some(proof) => apk_signing::sign_v3(aligned, key, &proof?),
        None => apk_signing::sign_v2(aligned, key),
    }
}

/// Makes a spare key in an empty `directory`, with the current release key's proof that it may take over.
pub fn prepare_spare_key(directory: &Path) -> Result<Vec<PathBuf>, String> {
    if decoded(SIGNING_KEY).is_none() || decoded(SIGNING_CERTIFICATE).is_none() {
        return Err(format!(
            "set {SIGNING_KEY} and {SIGNING_CERTIFICATE} to the current release key"
        ));
    }

    let taken = std::fs::read_dir(directory).is_ok_and(|mut found| found.next().is_some());

    if taken {
        return Err(format!("{} is not empty", directory.display()));
    }

    let current = signing_key()?;
    let spare = apk_signing::debug_key_in(directory)?;
    let proof = apk_signing::prove_replacement(&current, spare.certificate())?;
    let path = directory.join(PROOF_FILE);
    std::fs::write(&path, proof).map_err(|error| format!("{}: {error}", path.display()))?;

    Ok(vec![
        directory.join(apk_signing::KEY_FILE),
        directory.join(apk_signing::CERTIFICATE_FILE),
        path,
    ])
}

pub fn loader(library: &Path, resources: &Path, key: DebugKey) -> Result<Loader, String> {
    Ok(Loader {
        library: read(library)?,
        resources: resource_files(resources)?,
        key,
    })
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

/// The name the loader's code gets: the first one Discord left free, because Android stops at a gap and
/// Discord's startup profile names its own files.
pub fn loader_code_name(names: &[String]) -> String {
    std::iter::once("classes.dex".to_owned())
        .chain((2u32..).map(|number| format!("classes{number}.dex")))
        .find(|candidate| !names.contains(candidate))
        .unwrap_or_default()
}

fn addition(name: String, data: Vec<u8>) -> Addition {
    Addition {
        name,
        mode: FILE_MODE,
        data,
    }
}

fn embedded_files(loader: &Loader) -> Vec<Addition> {
    let library = addition(
        format!("lib/{SIDELOAD_ABI}/{LIBRARY}"),
        loader.library.clone(),
    );
    let resources = loader
        .resources
        .iter()
        .map(|(name, data)| addition(name.clone(), data.clone()));

    std::iter::once(library).chain(resources).collect()
}

pub fn embed_loader(apk: &Path, loader: &Loader, placement: Placement) -> Result<(), String> {
    let original = read(apk)?;
    let signature = crate::hex::lower(&apk_signing::signer_certificate(&original)?);
    let mut opened = Ipa::open(apk)?;
    let (manifest, factory) = loader_manifest(&opened.read(MANIFEST)?)?;
    let code_name = loader_code_name(&opened.names());
    let code = addition(
        code_name,
        crate::android_stub::dex(&LoaderConfig {
            factory: factory.as_deref(),
            signature: &signature,
        })?,
    );

    let (manifest, files) = match placement {
        Placement::InsideDiscord => (manifest, embedded_files(loader)),
        Placement::SeparatePart => (
            axml::add_permissions(&manifest, &crate::android_part::PERMISSIONS)?,
            Vec::new(),
        ),
    };

    let additions = std::iter::once(code).chain(files).collect();
    drop(opened);
    archive::rewrite(
        apk,
        "loader",
        |name| {
            if name.starts_with(RESOURCES) {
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
    let signed = sign(&aligned, &loader.key)?;
    std::fs::write(apk, signed)
        .map_err(|error| format!("Failed to write {}: {error}", apk.display()))
}
