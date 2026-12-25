use std::io::Write;
use std::path::{Path, PathBuf};

use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

use astral_tools_build::android_stub::{LINK_ACTIVITY, LINK_SCHEME, LoaderConfig};
use astral_tools_build::axml_writer::{Element, Value, android, element, plain};
use astral_tools_build::files;
use astral_tools_build::flags::environment;
use astral_tools_build::repo;

const PACKAGE: &str = "app.astral.android";
const DISCORD_PACKAGE: &str = "com.discord";
const MIN_SDK: u32 = 28;
const TARGET_SDK: u32 = 36;
const VERSION_NUMBER_LIMIT: u32 = 1_000;
const NATIVE_LIBRARY: &str = "libastral.so";
const THEME_NO_DISPLAY: u32 = 0x0103_0055;
const MODULE_DESCRIPTION: &str = "astral for Discord";

pub fn tools_cache() -> PathBuf {
    let explicit = environment("ASTRAL_TOOLS_CACHE");

    if !explicit.is_empty() {
        return PathBuf::from(explicit);
    }

    let xdg = environment("XDG_CACHE_HOME");

    let base = if xdg.is_empty() {
        PathBuf::from(environment("HOME")).join(".cache")
    } else {
        PathBuf::from(xdg)
    };

    base.join("astral").join("tools")
}

fn module_directory() -> PathBuf {
    repo::path(&["apps", "android", "module"])
}

pub fn version_code(version: &str) -> Result<u32, String> {
    let refusal = || format!("{version} has no Android version code");
    let numbers: Vec<u32> = version
        .split('.')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .map_err(|_| refusal())?;

    let [major, minor, patch] = numbers[..] else {
        return Err(refusal());
    };

    if minor.max(patch) >= VERSION_NUMBER_LIMIT {
        return Err(refusal());
    }

    Ok((major * VERSION_NUMBER_LIMIT + minor) * VERSION_NUMBER_LIMIT + patch)
}

fn named(tag: &str, name: &str) -> Element {
    element(
        tag,
        vec![android("name", Value::Text(name.to_owned()))],
        Vec::new(),
    )
}

fn link_activity() -> Element {
    element(
        "activity",
        vec![
            android("theme", Value::Reference(THEME_NO_DISPLAY)),
            android("name", Value::Text(LINK_ACTIVITY.to_owned())),
            android("exported", Value::Flag(true)),
            android("excludeFromRecents", Value::Flag(true)),
        ],
        vec![element(
            "intent-filter",
            Vec::new(),
            vec![
                named("action", "android.intent.action.VIEW"),
                named("category", "android.intent.category.DEFAULT"),
                named("category", "android.intent.category.BROWSABLE"),
                element(
                    "data",
                    vec![android("scheme", Value::Text(LINK_SCHEME.to_owned()))],
                    Vec::new(),
                ),
            ],
        )],
    )
}

pub fn manifest(version: &str) -> Result<Vec<u8>, String> {
    astral_tools_build::axml_writer::write(&element(
        "manifest",
        vec![
            android("versionCode", Value::Integer(version_code(version)?)),
            android("versionName", Value::Text(version.to_owned())),
            plain("package", Value::Text(PACKAGE.to_owned())),
        ],
        vec![
            element(
                "uses-sdk",
                vec![
                    android("minSdkVersion", Value::Integer(MIN_SDK)),
                    android("targetSdkVersion", Value::Integer(TARGET_SDK)),
                ],
                Vec::new(),
            ),
            element(
                "uses-permission",
                vec![android(
                    "name",
                    Value::Text("android.permission.INTERNET".into()),
                )],
                Vec::new(),
            ),
            element(
                "queries",
                Vec::new(),
                vec![element(
                    "package",
                    vec![android("name", Value::Text(DISCORD_PACKAGE.into()))],
                    Vec::new(),
                )],
            ),
            element(
                "application",
                vec![
                    android("label", Value::Text("astral".into())),
                    android("hasCode", Value::Flag(true)),
                ],
                vec![
                    link_activity(),
                    element(
                        "meta-data",
                        vec![
                            android("name", Value::Text("xposeddescription".into())),
                            android("value", Value::Text(MODULE_DESCRIPTION.into())),
                        ],
                        Vec::new(),
                    ),
                ],
            ),
        ],
    ))
}

pub fn module_dex() -> Result<Vec<u8>, String> {
    astral_tools_build::android_stub::dex(&LoaderConfig {
        factory: None,
        signature: "",
    })
}

struct Package {
    writer: zip::ZipWriter<std::fs::File>,
}

impl Package {
    fn create(path: &Path) -> Result<Self, String> {
        let file =
            std::fs::File::create(path).map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(Self {
            writer: zip::ZipWriter::new(file),
        })
    }

    fn add(&mut self, name: &str, bytes: &[u8], stored: Option<u16>) -> Result<(), String> {
        let options = match stored {
            Some(alignment) => SimpleFileOptions::default()
                .compression_method(CompressionMethod::Stored)
                .with_alignment(alignment),
            None => SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
        };

        self.writer
            .start_file(name, options)
            .map_err(|error| format!("{name}: {error}"))?;
        self.writer
            .write_all(bytes)
            .map_err(|error| format!("{name}: {error}"))
    }

    fn add_file(&mut self, name: &str, path: &Path, stored: Option<u16>) -> Result<(), String> {
        let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        self.add(name, &bytes, stored)
    }

    fn add_tree(&mut self, prefix: &str, root: &Path) -> Result<(), String> {
        let mut entries = Vec::new();
        files::walk(root, &|_| false, &mut |path| {
            if path.is_file() {
                entries.push(path.to_path_buf());
            }
        });
        entries.sort();

        for path in entries {
            let relative = path
                .strip_prefix(root)
                .map_err(|error| error.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            self.add_file(&format!("{prefix}{relative}"), &path, None)?;
        }

        Ok(())
    }

    fn finish(self) -> Result<(), String> {
        self.writer
            .finish()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}

fn sign(unsigned: &Path, signed: &Path) -> Result<(), String> {
    let bytes = astral_tools_build::zip_align::align(
        &std::fs::read(unsigned).map_err(|error| format!("{}: {error}", unsigned.display()))?,
    )?;
    let key = astral_tools_build::apk_patcher::signing_key()?;
    std::fs::write(
        signed,
        astral_tools_build::apk_signing::sign_v2(&bytes, &key)?,
    )
    .map_err(|error| format!("{}: {error}", signed.display()))
}

pub fn build(natives: &[(String, PathBuf)], output: &Path) -> Result<PathBuf, String> {
    let module = module_directory();
    let work = repo::path(&["apps", "android", "build", "module"]);
    std::fs::create_dir_all(&work).map_err(|error| error.to_string())?;
    let version = repo::read(&repo::path(&["version.txt"]))?.trim().to_owned();
    let assets = work.join("assets/astral");
    crate::stage::stage_resources(&assets)?;
    let unsigned = work.join("unsigned.apk");
    let mut package = Package::create(&unsigned)?;
    package.add("AndroidManifest.xml", &manifest(&version)?, None)?;
    package.add("classes.dex", &module_dex()?, None)?;
    package.add_tree("META-INF/xposed/", &module.join("xposed"))?;

    for (abi, library) in natives {
        package.add_file(&format!("lib/{abi}/{NATIVE_LIBRARY}"), library, None)?;
    }

    package.add_tree("assets/astral/", &assets)?;
    package.finish()?;
    std::fs::create_dir_all(output).map_err(|error| error.to_string())?;
    let signed = output.join("astral-module.apk");
    sign(&unsigned, &signed)?;
    Ok(signed)
}
