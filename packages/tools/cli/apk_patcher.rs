use std::path::Path;

use sha2::{Digest, Sha256};

use crate::apk_signing::{self, DebugKey};
use crate::axml;
use crate::ipa_archive::{self as archive, Action, Addition, Ipa};
use crate::java_keystore;
use crate::zip_align;

const MANIFEST: &str = "AndroidManifest.xml";
const LOADER_FACTORY: &str = "org.lsposed.lspatch.metaloader.LSPAppComponentFactoryStub";
const LOADER_MIN_SDK: u32 = 28;
const CONFIG_META_DATA: &str = "lspatch";
const ASSETS: &str = "assets/lspatch/";
const SIGNATURE_BYPASS_LEVEL: u8 = 2;
const KEYSTORE: &str = "assets/keystore";
const KEY_ALIAS: &str = "key0";
const KEY_PASSWORD: &str = "123456";
const SUPPORTED_LOADER_SHA256: &str =
    "16f544f449bb75e3147886314a5c3f66b0ef7da53e1e07715efbcbd77bbb70ac";
const LOADER_CONFIG: &str = r#"{"API_CODE":102,"VERSION_CODE":487,"VERSION_NAME":"1.2","CORE_VERSION_CODE":7306,"CORE_VERSION_NAME":"canary-3106","CORE_VERSION_HASH":"e00c5c5038bbcc14e0b382ab893301d6993e6989"}"#;
const ABIS: [&str; 4] = ["arm64-v8a", "armeabi-v7a", "x86", "x86_64"];
const FILE_MODE: u32 = 0o644;

pub struct Runtime {
    metaloader: Vec<u8>,
    loader: Vec<u8>,
    libraries: Vec<(String, Vec<u8>)>,
    key: DebugKey,
}

pub fn runtime(jar: &Path) -> Result<Runtime, String> {
    let mut archive = Ipa::open(jar)?;
    let loader = archive.read(&format!("{ASSETS}loader.dex"))?;
    let digest = format!("{:x}", Sha256::digest(&loader));
    if digest != SUPPORTED_LOADER_SHA256 {
        return Err(format!(
            "{} is not LSPatch 1.2 (487); its loader.dex hashes to {digest}",
            jar.display()
        ));
    }
    let libraries = ABIS
        .iter()
        .map(|abi| {
            let name = format!("{ASSETS}so/{abi}/liblspatch.so");
            archive.read(&name).map(|data| (name, data))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let entry = java_keystore::private_key(&archive.read(KEYSTORE)?, KEY_ALIAS, KEY_PASSWORD)?;
    let certificate = entry
        .certificates
        .into_iter()
        .next()
        .ok_or("the LSPatch key has no certificate")?;
    Ok(Runtime {
        metaloader: archive.read(&format!("{ASSETS}metaloader.dex"))?,
        loader,
        libraries,
        key: DebugKey::from_rsa(&entry.pkcs8, certificate)?,
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn config_json(original_signature: &str, original_factory: Option<&str>) -> String {
    let factory = original_factory
        .map(|factory| {
            format!(
                r#""appComponentFactory":{},"#,
                serde_json::Value::from(factory)
            )
        })
        .unwrap_or_default();
    format!(
        r#"{{"useManager":false,"debuggable":false,"sigBypassLevel":{SIGNATURE_BYPASS_LEVEL},"originalSignature":"{original_signature}",{factory}"injectDex":false,"addedPermissions":[],"injectDocumentsProvider":false,"lspConfig":{LOADER_CONFIG}}}"#
    )
}

pub fn loader_manifest(
    manifest: &[u8],
    original_signature: &str,
) -> Result<(Vec<u8>, String), String> {
    let raised = axml::raise_min_sdk(manifest, LOADER_MIN_SDK)?;
    let (replaced, previous) = axml::replace_attribute(
        &raised,
        "application",
        "appComponentFactory",
        LOADER_FACTORY,
    )?;
    let config = config_json(original_signature, previous.as_deref());
    let encoded = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &config);
    Ok((
        axml::add_meta_data(&replaced, CONFIG_META_DATA, &encoded)?,
        config,
    ))
}

fn is_code(name: &str) -> bool {
    name.strip_prefix("classes")
        .and_then(|rest| rest.strip_suffix(".dex"))
        .is_some_and(|number| number.bytes().all(|byte| byte.is_ascii_digit()))
}

fn addition(name: String, data: Vec<u8>) -> Addition {
    Addition {
        name,
        mode: FILE_MODE,
        data,
    }
}

pub fn embed_loader(
    apk: &Path,
    module: &Path,
    module_package: &str,
    runtime: &Runtime,
) -> Result<(), String> {
    let original =
        std::fs::read(apk).map_err(|error| format!("Failed to read {}: {error}", apk.display()))?;
    let signature = hex(&apk_signing::signer_certificate(&original)?);
    let manifest = Ipa::open(apk)?.read(MANIFEST)?;
    let (manifest, config) = loader_manifest(&manifest, &signature)?;
    let mut additions = vec![
        addition("classes.dex".into(), runtime.metaloader.clone()),
        addition(format!("{ASSETS}config.json"), config.into_bytes()),
        addition(format!("{ASSETS}loader.dex"), runtime.loader.clone()),
        addition(
            format!("{ASSETS}modules/{module_package}.apk"),
            std::fs::read(module)
                .map_err(|error| format!("Failed to read {}: {error}", module.display()))?,
        ),
        addition(format!("{ASSETS}origin.apk"), original),
    ];
    additions.extend(
        runtime
            .libraries
            .iter()
            .map(|(name, data)| addition(name.clone(), data.clone())),
    );
    archive::rewrite(
        apk,
        "loader",
        |name| {
            if is_code(name) || name.starts_with(ASSETS) {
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

pub fn seal(apk: &Path, runtime: &Runtime) -> Result<(), String> {
    strip_jar_signature(apk)?;
    let unsigned =
        std::fs::read(apk).map_err(|error| format!("Failed to read {}: {error}", apk.display()))?;
    let nested = format!("{ASSETS}origin.apk");
    let has_origin = Ipa::open(apk)?.has(&nested);
    let aligned = zip_align::align_linked(&unsigned, has_origin.then_some(nested.as_str()))?;
    let signed = apk_signing::sign_v2(&aligned, &runtime.key)?;
    std::fs::write(apk, signed)
        .map_err(|error| format!("Failed to write {}: {error}", apk.display()))
}
