use crate::support;

use astral_tools::deb_reader;
use astral_tools::deb_writer::{self, Entry};
use astral_tools::ipa_archive as archive;
use astral_tools::ipa_inject;
use astral_tools::macho;
use plist::{Dictionary, Value};

use support::{
    bundle_binary, extension_info, machine_header, plist, read_zip, temporary, write_zip,
};

const APP: &str = "Payload/Discord.app/";
const ENCRYPTION_INFO_64: u32 = 0x2c;
const DYLIB_PATH: &str = "Library/MobileSubstrate/DynamicLibraries/astral.dylib";

fn entry(path: &str) -> String {
    format!("{APP}{path}")
}

fn encrypted_binary() -> Vec<u8> {
    let mut data = machine_header(2, 512);
    data[16..20].copy_from_slice(&1u32.to_le_bytes());
    data[20..24].copy_from_slice(&24u32.to_le_bytes());

    for (index, value) in [ENCRYPTION_INFO_64, 24, 0x4000, 0x1000, 1]
        .into_iter()
        .enumerate()
    {
        data[32 + index * 4..36 + index * 4].copy_from_slice(&value.to_le_bytes());
    }

    data
}

fn fat(slices: &[(u32, u32, &[u8])]) -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(&0xcafe_babeu32.to_be_bytes());
    data.extend_from_slice(&u32::try_from(slices.len()).expect("count").to_be_bytes());
    let mut offset = 4096u32;
    let mut bodies = Vec::new();

    for (cpu, subtype, body) in slices {
        let size = u32::try_from(body.len()).expect("size");

        for value in [*cpu, *subtype, offset, size, 12] {
            data.extend_from_slice(&value.to_be_bytes());
        }

        bodies.push((offset, *body));
        offset += size.next_multiple_of(4096);
    }

    for (start, body) in bodies {
        data.resize(start as usize, 0);
        data.extend_from_slice(body);
    }

    data
}

fn identity(data: &[u8], _: Option<&Dictionary>) -> Result<Vec<u8>, String> {
    Ok(data.to_vec())
}

fn package(dylib: &[u8]) -> Vec<u8> {
    let data = deb_writer::with_prefix(
        "",
        vec![
            Entry {
                path: DYLIB_PATH.into(),
                contents: Some(dylib.to_vec()),
                executable: true,
            },
            Entry {
                path: "usr/lib/astral/changelog.md".into(),
                contents: Some(b"notes".to_vec()),
                executable: false,
            },
        ],
    );

    deb_writer::deb(&[], &data, 0).expect("deb")
}

#[test]
fn reads_files_back_from_a_written_package() {
    let files = deb_reader::data_files(&package(b"dylib")).expect("files");
    let dylib = files
        .iter()
        .find(|file| file.path == DYLIB_PATH)
        .expect("dylib");
    assert_eq!(dylib.data, b"dylib");
    assert_eq!(dylib.mode, 0o755);
    assert!(deb_reader::data_files(b"not a package").is_err());
}

#[test]
fn adds_an_rpath_once() {
    let patched = macho::add_rpath(&bundle_binary(), "@executable_path/Frameworks").expect("rpath");
    assert_eq!(
        macho::parse(&patched).expect("parse").rpaths(),
        ["@executable_path/Frameworks"]
    );
    assert_eq!(
        macho::add_rpath(&patched, "@executable_path/Frameworks").expect("again"),
        patched
    );
}

#[test]
fn reads_the_encryption_flag() {
    assert!(macho::is_encrypted(&encrypted_binary()));
    assert!(!macho::is_encrypted(&bundle_binary()));
}

#[test]
fn thins_to_the_plain_arm64_slice() {
    let thin = bundle_binary();
    let arm64e = encrypted_binary();
    let universal = fat(&[(macho::CPU_ARM64, 2, &arm64e), (macho::CPU_ARM64, 0, &thin)]);
    assert_eq!(macho::thin_arm64(&universal).as_ref(), thin.as_slice());
    let only_arm64e = fat(&[(macho::CPU_ARM64, 2, &arm64e)]);
    assert_eq!(
        macho::thin_arm64(&only_arm64e).as_ref(),
        only_arm64e.as_slice()
    );
    assert_eq!(macho::thin_arm64(&thin).as_ref(), thin.as_slice());
}

#[test]
fn injects_the_package_into_the_app() {
    let directory = temporary("inject");
    let ipa = directory.0.join("Discord.ipa");
    let bundle = directory.0.join("astral.bundle");
    std::fs::create_dir_all(bundle.join("palettes")).expect("bundle");
    std::fs::write(bundle.join("palettes/discord.toml"), "palette").expect("palette");
    std::fs::write(bundle.join(".DS_Store"), "junk").expect("junk");
    let info = plist(&[
        ("CFBundleExecutable", Value::String("Discord".into())),
        (
            "UISupportedDevices",
            Value::Array(vec![Value::String("iPhone17,3".into())]),
        ),
    ]);
    write_zip(
        &ipa,
        &[
            (&entry("Info.plist"), info),
            (&entry("Discord"), bundle_binary()),
            (&entry(".hidden"), b"x".to_vec()),
            (&entry("Watch/Discord.app/Discord"), b"watch".to_vec()),
            (
                &entry("PlugIns/Share.appex/Info.plist"),
                extension_info("share", "Share"),
            ),
            (&entry("PlugIns/Share.appex/Share"), bundle_binary()),
            (
                &entry("PlugIns/Locked.appex/Info.plist"),
                extension_info("locked", "Locked"),
            ),
            (&entry("PlugIns/Locked.appex/Locked"), encrypted_binary()),
        ],
    );
    ipa_inject::inject(&ipa, &package(&bundle_binary()), &bundle, identity).expect("inject");
    let entries = read_zip(&ipa);
    assert!(entries.contains_key(&entry("Frameworks/astral.dylib")));
    assert!(entries.contains_key(&entry("astral.bundle/palettes/discord.toml")));
    assert!(entries.contains_key(&entry("PlugIns/Share.appex/Share")));
    assert!(!entries.contains_key(&entry("astral.bundle/.DS_Store")));
    assert!(!entries.contains_key(&entry(".hidden")));
    assert!(
        !entries
            .keys()
            .any(|name| name.contains("/Watch/") || name.contains("Locked.appex"))
    );
    let main = macho::parse(&entries[&entry("Discord")]).expect("main");
    assert!(main.loads_dylib("@rpath/astral.dylib"));
    assert_eq!(main.rpaths(), ["@executable_path/Frameworks"]);
    let info = archive::read_plist(&entries[&entry("Info.plist")]).expect("info");
    assert!(info.get("UISupportedDevices").is_none());
    assert_eq!(
        info.get("UIFileSharingEnabled"),
        Some(&Value::Boolean(true))
    );
    assert_eq!(
        info.get("UISupportsDocumentBrowser"),
        Some(&Value::Boolean(true))
    );
    let document_types = info
        .get("CFBundleDocumentTypes")
        .and_then(Value::as_array)
        .expect("document types");
    let content_types = document_types[0]
        .as_dictionary()
        .and_then(|kind| kind.get("LSItemContentTypes"))
        .and_then(Value::as_array)
        .expect("content types");
    assert!(content_types.contains(&Value::String("public.item".into())));
    assert!(
        info.get("NSSpeechRecognitionUsageDescription")
            .and_then(Value::as_string)
            .is_some_and(|usage| !usage.is_empty())
    );
    let schemes = info
        .get("LSApplicationQueriesSchemes")
        .and_then(Value::as_array)
        .expect("query schemes");
    assert!(schemes.contains(&Value::String("feather".into())));
    assert!(schemes.contains(&Value::String("ryuksign".into())));
}

#[test]
fn refuses_an_encrypted_app() {
    let directory = temporary("inject-encrypted");
    let ipa = directory.0.join("Discord.ipa");
    write_zip(
        &ipa,
        &[
            (
                &entry("Info.plist"),
                plist(&[("CFBundleExecutable", Value::String("Discord".into()))]),
            ),
            (&entry("Discord"), encrypted_binary()),
        ],
    );
    let error = ipa_inject::inject(&ipa, &package(&bundle_binary()), &directory.0, identity)
        .expect_err("encrypted");
    assert!(error.contains("encrypted"));
}
