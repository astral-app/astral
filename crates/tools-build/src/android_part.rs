use std::io::Write;
use std::path::Path;

use serde_json::json;
use sha2::{Digest, Sha256};
use zip::ZipWriter;

use crate::apk_patcher::{self, DISCORD_PACKAGE, Loader, SIDELOAD_ABI};
use crate::axml_writer::{Element, Value, android, element, plain};
use crate::ipa_archive::{Ipa, options};
use crate::{hex, zip_align};

pub const SPLIT: &str = "astral";
pub const BUNDLED_FILE: &str = "astral.apk";
pub const RELEASED_FILE: &str = "astral-android-part.apk";
pub const DESCRIPTION_FILE: &str = "astral-android-part.json";
pub const DESCRIPTION_ENTRY: &str = "assets/astral-part.json";

pub const PERMISSIONS: [&str; 2] = [
    "android.permission.REQUEST_INSTALL_PACKAGES",
    "android.permission.UPDATE_PACKAGES_WITHOUT_USER_ACTION",
];

const FILE_MODE: u32 = 0o644;

/// Everything in the patched app that astral's own part relies on. A part only fits an app with the same one.
#[derive(Default)]
pub struct Foundation {
    apks: Vec<String>,
}

impl Foundation {
    pub fn add(&mut self, name: &str, apk: &Path) -> Result<(), String> {
        let mut archive = Ipa::open(apk)?;
        let mut entries = archive
            .names()
            .into_iter()
            .filter(|entry| !apk_patcher::is_jar_signature(entry))
            .collect::<Vec<_>>();
        entries.sort();
        let mut digest = Sha256::new();
        digest.update(name);

        for entry in entries {
            digest.update(format!(
                "\n{entry} {} {:08x}",
                archive.size(&entry),
                archive.checksum(&entry)
            ));
        }

        self.apks.push(hex::lower(&digest.finalize()));
        Ok(())
    }

    pub fn identifier(mut self) -> String {
        self.apks.sort();

        hex::lower(&Sha256::digest(self.apks.join("\n")))
    }
}

pub struct Part<'a> {
    pub version: &'a str,
    pub discord_version_code: u32,
    pub foundation: &'a str,
}

fn number(name: &str, value: u32) -> crate::axml_writer::Attribute {
    android(name, Value::Integer(value))
}

fn manifest(discord_version_code: u32) -> Element {
    element(
        "manifest",
        vec![
            number("versionCode", discord_version_code),
            plain("package", Value::Text(DISCORD_PACKAGE.to_owned())),
            plain("split", Value::Text(SPLIT.to_owned())),
        ],
        vec![element(
            "application",
            vec![android("hasCode", Value::Flag(false))],
            Vec::new(),
        )],
    )
}

fn packed(entries: &[(String, &[u8])]) -> Result<Vec<u8>, String> {
    let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));

    for (name, bytes) in entries {
        writer
            .start_file(name, options(name, FILE_MODE))
            .map_err(|error| format!("{name}: {error}"))?;
        writer
            .write_all(bytes)
            .map_err(|error| format!("{name}: {error}"))?;
    }

    writer
        .finish()
        .map(std::io::Cursor::into_inner)
        .map_err(|error| error.to_string())
}

impl Part<'_> {
    fn described(&self) -> String {
        json!({"version": self.version, "foundation": self.foundation}).to_string()
    }

    fn signed(&self, loader: &Loader) -> Result<Vec<u8>, String> {
        let manifest = crate::axml_writer::write(&manifest(self.discord_version_code))?;
        let description = self.described();
        let mut entries: Vec<(String, &[u8])> = vec![
            ("AndroidManifest.xml".to_owned(), &manifest),
            (DESCRIPTION_ENTRY.to_owned(), description.as_bytes()),
            (
                format!("lib/{SIDELOAD_ABI}/{}", apk_patcher::LIBRARY),
                &loader.library,
            ),
        ];
        entries.extend(
            loader
                .resources
                .iter()
                .map(|(name, data)| (name.clone(), data.as_slice())),
        );

        apk_patcher::sign(&zip_align::align(&packed(&entries)?)?, &loader.key)
    }

    /// Writes the part beside the patched APKs in `bundle`, and in `release` as its own download with the
    /// description a phone reads first.
    pub fn write(&self, loader: &Loader, bundle: &Path, release: &Path) -> Result<(), String> {
        let apk = self.signed(loader)?;
        let description = json!({
            "version": self.version,
            "foundation": self.foundation,
            "size": apk.len(),
            "sha256": hex::lower(&Sha256::digest(&apk)),
        });

        let write = |path: &Path, bytes: &[u8]| {
            std::fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()))
        };

        write(&bundle.join(BUNDLED_FILE), &apk)?;
        write(&release.join(RELEASED_FILE), &apk)?;
        write(
            &release.join(DESCRIPTION_FILE),
            format!("{description}\n").as_bytes(),
        )
    }
}
