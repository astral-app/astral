use std::path::{Path, PathBuf};

use plist::{Dictionary, Value};
use sha1::Sha1;
use sha2::{Digest, Sha256};

use crate::adhoc_sign::{CmsSigner, Seal, SignOptions};

const SIGNATURE_FOLDER: &str = "_CodeSignature";
const RESOURCES_FILE: &str = "CodeResources";
const NESTED_FOLDERS: [&str; 1] = ["Frameworks"];

struct Bundle {
    root: PathBuf,
    identifier: String,
    executable: String,
}

fn read_bundle(root: &Path) -> Result<Bundle, String> {
    let info = plist::Value::from_file(root.join("Info.plist"))
        .map_err(|error| format!("Failed to read Info.plist in {}: {error}", root.display()))?;
    let values = info
        .as_dictionary()
        .ok_or_else(|| format!("Info.plist in {} is not a dictionary", root.display()))?;
    let text = |key: &str| {
        values
            .get(key)
            .and_then(Value::as_string)
            .map(str::to_owned)
            .ok_or_else(|| format!("Info.plist in {} has no {key}", root.display()))
    };

    Ok(Bundle {
        root: root.to_owned(),
        identifier: text("CFBundleIdentifier")?,
        executable: text("CFBundleExecutable")?,
    })
}

fn rule(weight: Option<i64>, optional: bool, omit: bool) -> Value {
    let mut values = Dictionary::new();

    if optional {
        values.insert("optional".into(), Value::Boolean(true));
    }

    if omit {
        values.insert("omit".into(), Value::Boolean(true));
    }

    if let Some(weight) = weight {
        values.insert("weight".into(), Value::Real(weight as f64));
    }

    Value::Dictionary(values)
}

fn rules() -> Dictionary {
    let mut values = Dictionary::new();
    values.insert("^.*".into(), Value::Boolean(true));
    values.insert("^.*\\.lproj/".into(), rule(Some(1000), true, false));
    values.insert(
        "^.*\\.lproj/locversion.plist$".into(),
        rule(Some(1100), false, true),
    );
    values.insert("^Base\\.lproj/".into(), rule(Some(1010), false, false));
    values.insert("^version.plist$".into(), Value::Boolean(true));
    values
}

fn rules2() -> Dictionary {
    let mut values = Dictionary::new();
    values.insert(".*\\.dSYM($|/)".into(), rule(Some(11), false, false));
    values.insert("^(.*/)?\\.DS_Store$".into(), rule(Some(2000), false, true));
    values.insert("^.*".into(), Value::Boolean(true));
    values.insert("^.*\\.lproj/".into(), rule(Some(1000), true, false));
    values.insert(
        "^.*\\.lproj/locversion.plist$".into(),
        rule(Some(1100), false, true),
    );
    values.insert("^Base\\.lproj/".into(), rule(Some(1010), false, false));
    values.insert("^Info\\.plist$".into(), rule(Some(20), false, true));
    values.insert("^PkgInfo$".into(), rule(Some(20), false, true));
    values.insert(
        "^embedded\\.provisionprofile$".into(),
        rule(Some(20), false, false),
    );
    values.insert("^version\\.plist$".into(), rule(Some(20), false, false));
    values
}

fn is_nested_bundle(relative: &Path) -> bool {
    let mut parts = relative.components();
    let folder = parts.next().map(|part| part.as_os_str().to_string_lossy());
    let name = parts.next().map(|part| part.as_os_str().to_string_lossy());

    parts.next().is_none()
        && folder.is_some_and(|folder| NESTED_FOLDERS.contains(&folder.as_ref()))
        && name.is_some_and(|name| name.ends_with(".framework"))
}

fn is_localized(relative: &str) -> bool {
    relative
        .split('/')
        .any(|part| part.ends_with(".lproj") && !part.starts_with("Base."))
}

fn walk(root: &Path, folder: &Path, found: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = std::fs::read_dir(folder)
        .map_err(|error| format!("Failed to list {}: {error}", folder.display()))?;
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();

    for path in paths {
        let relative = path.strip_prefix(root).unwrap_or(&path).to_owned();
        let is_link = path.symlink_metadata().is_ok_and(|meta| meta.is_symlink());

        if path.is_dir() && !is_link && !is_nested_bundle(&relative) {
            walk(root, &path, found)?;
        } else {
            found.push(relative);
        }
    }

    Ok(())
}

fn file_entry(data: &[u8], optional: bool) -> (Value, Value) {
    let sha1 = Value::Data(Sha1::digest(data).to_vec());
    let mut second = Dictionary::new();
    second.insert("hash".into(), sha1.clone());
    second.insert("hash2".into(), Value::Data(Sha256::digest(data).to_vec()));

    if !optional {
        return (sha1, Value::Dictionary(second));
    }

    second.insert("optional".into(), Value::Boolean(true));
    let mut first = Dictionary::new();
    first.insert("hash".into(), sha1);
    first.insert("optional".into(), Value::Boolean(true));
    (Value::Dictionary(first), Value::Dictionary(second))
}

fn nested_entry(bundle: &Path) -> Result<Value, String> {
    let nested = read_bundle(bundle)?;
    let data = std::fs::read(bundle.join(&nested.executable))
        .map_err(|error| format!("Failed to read {}: {error}", nested.executable))?;
    let code_directory = crate::macho::code_directory(&data)
        .ok_or_else(|| format!("{} has no code directory", bundle.display()))?;
    let hash = crate::adhoc_sign::cdhash(&code_directory);
    let hex: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    let mut values = Dictionary::new();
    values.insert("cdhash".into(), Value::Data(hash.to_vec()));
    values.insert("requirement".into(), format!("cdhash H\"{hex}\"").into());
    Ok(Value::Dictionary(values))
}

fn code_resources(bundle: &Bundle) -> Result<Vec<u8>, String> {
    let mut paths = Vec::new();
    walk(&bundle.root, &bundle.root, &mut paths)?;
    let mut files = Dictionary::new();
    let mut files2 = Dictionary::new();

    for relative in paths {
        let name = relative.to_string_lossy().replace('\\', "/");
        let path = bundle.root.join(&relative);

        if name == bundle.executable
            || name.starts_with(SIGNATURE_FOLDER)
            || name.ends_with(".DS_Store")
        {
            continue;
        }

        if is_nested_bundle(&relative) {
            files2.insert(name, nested_entry(&path)?);
            continue;
        }

        if path.symlink_metadata().is_ok_and(|meta| meta.is_symlink()) {
            let target = std::fs::read_link(&path).map_err(|error| error.to_string())?;
            let mut link = Dictionary::new();
            link.insert(
                "symlink".into(),
                target.to_string_lossy().into_owned().into(),
            );
            files2.insert(name, Value::Dictionary(link));
            continue;
        }

        let data = std::fs::read(&path)
            .map_err(|error| format!("Failed to read {}: {error}", path.display()))?;
        let (first, second) = file_entry(&data, is_localized(&name));
        files.insert(name.clone(), first);

        if name != "Info.plist" && name != "PkgInfo" {
            files2.insert(name, second);
        }
    }

    let mut root = Dictionary::new();
    root.insert("files".into(), Value::Dictionary(files));
    root.insert("files2".into(), Value::Dictionary(files2));
    root.insert("rules".into(), Value::Dictionary(rules()));
    root.insert("rules2".into(), Value::Dictionary(rules2()));
    let mut bytes = Vec::new();
    Value::Dictionary(root)
        .to_writer_xml(&mut bytes)
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

fn sign_file(path: &Path, options: &SignOptions) -> Result<(), String> {
    let data = std::fs::read(path)
        .map_err(|error| format!("Failed to read {}: {error}", path.display()))?;
    let signed = crate::adhoc_sign::sign(&data, options)
        .map_err(|error| format!("Failed to sign {}: {error}", path.display()))?;
    std::fs::write(path, signed)
        .map_err(|error| format!("Failed to write {}: {error}", path.display()))
}

fn sign_nested(root: &Path, signer: &dyn CmsSigner) -> Result<(), String> {
    for folder in NESTED_FOLDERS {
        let Ok(entries) = std::fs::read_dir(root.join(folder)) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        paths.sort();

        for path in paths {
            let name = path.file_name().unwrap_or_default().to_string_lossy();

            if path.is_dir() && name.ends_with(".framework") {
                sign_bundle(&path, signer, None)?;
            } else if name.ends_with(".dylib") {
                let identifier = path.file_stem().unwrap_or_default().to_string_lossy();
                sign_file(
                    &path,
                    &SignOptions {
                        identifier: &identifier,
                        signer: Some(signer),
                        ..Default::default()
                    },
                )?;
            }
        }
    }

    Ok(())
}

pub fn sign_bundle(
    root: &Path,
    signer: &dyn CmsSigner,
    entitlements: Option<&Dictionary>,
) -> Result<(), String> {
    sign_nested(root, signer)?;
    let bundle = read_bundle(root)?;
    let resources = code_resources(&bundle)?;
    let folder = root.join(SIGNATURE_FOLDER);
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    std::fs::write(folder.join(RESOURCES_FILE), &resources).map_err(|error| error.to_string())?;
    let info = std::fs::read(root.join("Info.plist")).map_err(|error| error.to_string())?;
    let seal = Seal {
        info: Sha256::digest(&info).into(),
        resources: Sha256::digest(&resources).into(),
    };

    sign_file(
        &root.join(&bundle.executable),
        &SignOptions {
            identifier: &bundle.identifier,
            entitlements,
            seal: Some(seal),
            signer: Some(signer),
            ..Default::default()
        },
    )
}
