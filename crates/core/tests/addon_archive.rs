use std::io::Write;

use astral_core::plugins::addon_archive::{install, read};
use astral_core::support::base64::encode_base64;
use astral_core::support::crypto::{hex, sha256};
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};

const MANIFEST: &str = "id = \"astral.zipped\"\nname = \"Zipped\"\ndescription = \"From a zip\"\nversion = \"1.0.0\"\n";
const MAIN: &str = "astral.state.loaded = true\n";

fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();

    for (name, contents) in files {
        writer.start_file(*name, options).unwrap();
        writer.write_all(contents).unwrap();
    }

    writer.finish().unwrap().into_inner()
}

fn signature(pair: &Ed25519KeyPair, files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut sorted: Vec<(String, String)> = files
        .iter()
        .map(|(name, contents)| ((*name).to_owned(), hex(&sha256(contents))))
        .collect();
    sorted.sort();
    let mut message = "astral-plugin-v2\n".to_owned();
    let mut table = String::from("[files]\n");

    for (name, digest) in &sorted {
        message.push_str(&format!("{name} {digest}\n"));
        table.push_str(&format!("\"{name}\" = \"{digest}\"\n"));
    }

    let signed = encode_base64(pair.sign(message.as_bytes()).as_ref());
    format!("signature = \"{signed}\"\n\n{table}").into_bytes()
}

fn key_pair() -> Ed25519KeyPair {
    let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    Ed25519KeyPair::from_pkcs8(document.as_ref()).unwrap()
}

#[test]
fn reads_a_plugin_zip_at_the_root_or_inside_one_folder() {
    let root = read(&zipped(&[
        ("manifest.toml", MANIFEST.as_bytes()),
        ("main.lua", MAIN.as_bytes()),
    ]))
    .unwrap();
    assert_eq!(root.identifier, "astral.zipped");
    assert_eq!(root.name(), "Zipped");
    assert!(root.signature.is_none());

    let nested = read(&zipped(&[
        ("zipped/manifest.toml", MANIFEST.as_bytes()),
        ("zipped/main.lua", MAIN.as_bytes()),
        ("__MACOSX/zipped/._main.lua", b"junk"),
    ]))
    .unwrap();
    assert_eq!(
        nested.files.keys().collect::<Vec<_>>(),
        ["main.lua", "manifest.toml"]
    );
}

#[test]
fn refuses_archives_that_are_not_plugins() {
    assert!(read(b"not a zip").is_err());
    assert!(read(&zipped(&[("main.lua", MAIN.as_bytes())])).is_err());
    assert!(read(&zipped(&[("manifest.toml", MANIFEST.as_bytes())])).is_err());
    assert!(
        read(&zipped(&[
            ("manifest.toml", MANIFEST.as_bytes()),
            ("main.lua", MAIN.as_bytes()),
            ("../escape.lua", MAIN.as_bytes()),
        ]))
        .is_err()
    );
}

#[test]
fn a_signature_counts_only_when_it_covers_every_file() {
    let pair = key_pair();
    let public = encode_base64(pair.public_key().as_ref());
    let files: [(&str, &[u8]); 2] = [
        ("manifest.toml", MANIFEST.as_bytes()),
        ("main.lua", MAIN.as_bytes()),
    ];
    let signed = signature(&pair, &files);

    let archive = read(&zipped(&[files[0], files[1], ("signature", &signed)])).unwrap();
    assert!(archive.signed_by(public.as_bytes()));
    assert!(!archive.signed_by(encode_base64(key_pair().public_key().as_ref()).as_bytes()));

    let extra = read(&zipped(&[
        files[0],
        files[1],
        ("extra.lua", MAIN.as_bytes()),
        ("signature", &signed),
    ]))
    .unwrap();
    assert!(!extra.signed_by(public.as_bytes()));

    let edited = read(&zipped(&[
        files[0],
        ("main.lua", b"astral.state.loaded = false\n"),
        ("signature", &signed),
    ]))
    .unwrap();
    assert!(!edited.signed_by(public.as_bytes()));
}

#[test]
fn installs_the_files_into_the_plugin_folder() {
    let plugins = crate::support::work("addon-archive").join("plugins");
    std::fs::create_dir_all(&plugins).unwrap();
    let archive = read(&zipped(&[
        ("manifest.toml", MANIFEST.as_bytes()),
        ("main.lua", MAIN.as_bytes()),
        ("lib/util.lua", b"return {}\n"),
    ]))
    .unwrap();

    assert_eq!(install(&plugins, &archive, false).unwrap(), "astral.zipped");
    let installed = plugins.join("astral.zipped");
    assert_eq!(
        std::fs::read_to_string(installed.join("main.lua")).unwrap(),
        MAIN
    );
    assert!(installed.join("lib/util.lua").exists());
    assert!(!installed.join("signature").exists());
}
