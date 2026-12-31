use std::io::Write;

use astral_tools::apk_patcher::{
    Placement, embed_loader, is_jar_signature, loader, loader_code_name, loader_manifest,
};

use crate::support::{read_zip, temporary};
use astral_tools::apk_signing::{DebugKey, sign_v2, signer_certificate, verify};
use astral_tools::axml;
use astral_tools::java_keystore;
use astral_tools::zip_align::{align, align_linked};
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

pub const MANIFEST: &[u8] = include_bytes!("fixtures/loader-manifest.axml");
const KEYSTORE: &[u8] = include_bytes!("fixtures/test.keystore");
const LOCAL_FIXED: usize = 30;

pub fn archive(entries: &[(&str, &[u8], CompressionMethod)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));

    for (name, data, method) in entries {
        writer
            .start_file(
                *name,
                SimpleFileOptions::default().compression_method(*method),
            )
            .expect("entry");
        writer.write_all(data).expect("data");
    }

    writer.finish().expect("finish").into_inner()
}

fn data_offsets(bytes: &[u8]) -> Vec<(String, usize, CompressionMethod)> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("zip");

    (0..zip.len())
        .map(|index| {
            let entry = zip.by_index_raw(index).expect("entry");
            (
                entry.name().expect("name").into_owned(),
                usize::try_from(entry.data_start().expect("start")).expect("offset"),
                entry.compression(),
            )
        })
        .collect()
}

pub fn fixture_key() -> DebugKey {
    let entry = java_keystore::private_key(KEYSTORE, "key0", "123456").expect("key");

    DebugKey::from_rsa(&entry.pkcs8, entry.certificates[0].clone()).expect("rsa")
}

#[test]
fn reads_the_rsa_key_out_of_a_java_keystore() {
    let entry = java_keystore::private_key(KEYSTORE, "key0", "123456").expect("key");
    assert_eq!(entry.alias, "key0");
    assert_eq!(entry.certificates.len(), 1);
    assert!(java_keystore::private_key(KEYSTORE, "key0", "wrong").is_err());
    assert!(java_keystore::private_key(KEYSTORE, "other", "123456").is_err());
    assert!(java_keystore::private_key(b"not a keystore", "key0", "123456").is_err());
}

#[test]
fn signs_with_the_keystore_key_and_reports_its_certificate() {
    let key = fixture_key();
    let unsigned = archive(&[("classes.dex", &[7u8; 4096], CompressionMethod::Deflated)]);
    let signed = sign_v2(&align(&unsigned).expect("align"), &key).expect("sign");
    assert_eq!(verify(&signed).expect("verify").len(), 1);
    assert_eq!(
        signer_certificate(&signed).expect("certificate"),
        key.certificate()
    );
}

#[test]
fn aligns_stored_entries_and_libraries() {
    let unsigned = archive(&[
        ("a", b"x", CompressionMethod::Stored),
        ("resources.arsc", b"table", CompressionMethod::Stored),
        (
            "lib/arm64-v8a/libastral.so",
            b"elf",
            CompressionMethod::Stored,
        ),
        ("classes.dex", b"dex", CompressionMethod::Deflated),
    ]);
    let aligned = align(&unsigned).expect("align");

    for (name, offset, method) in data_offsets(&aligned) {
        if method == CompressionMethod::Stored {
            let alignment = if name.ends_with(".so") { 16384 } else { 4 };
            assert_eq!(offset % alignment, 0, "{name}");
        }
    }

    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&aligned)).expect("zip");
    let mut library = String::new();
    std::io::Read::read_to_string(
        &mut zip.by_name("lib/arm64-v8a/libastral.so").expect("library"),
        &mut library,
    )
    .expect("read");
    assert_eq!(library, "elf");
    assert_eq!(align(&aligned).expect("again"), aligned);
}

#[test]
fn links_unchanged_entries_into_the_nested_original() {
    let original = archive(&[
        ("resources.arsc", &[3u8; 65536], CompressionMethod::Stored),
        (
            "AndroidManifest.xml",
            b"original",
            CompressionMethod::Deflated,
        ),
    ]);
    let patched = archive(&[
        ("resources.arsc", &[3u8; 65536], CompressionMethod::Stored),
        (
            "AndroidManifest.xml",
            b"patched",
            CompressionMethod::Deflated,
        ),
        ("assets/original.apk", &original, CompressionMethod::Stored),
    ]);
    let linked = align_linked(&patched, Some("assets/original.apk")).expect("link");
    assert!(linked.len() < patched.len());
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&linked)).expect("zip");

    for (name, expected) in [
        ("resources.arsc", vec![3u8; 65536]),
        ("AndroidManifest.xml", b"patched".to_vec()),
    ] {
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut zip.by_name(name).expect("entry"), &mut data)
            .expect("read");
        assert_eq!(data, expected, "{name}");
    }

    let offsets = data_offsets(&linked);
    let nested = offsets
        .iter()
        .find(|(name, _, _)| name.ends_with("original.apk"))
        .expect("nested")
        .1;
    let table = offsets
        .iter()
        .find(|(name, _, _)| name == "resources.arsc")
        .expect("table")
        .1;
    assert!(table > nested && table < nested + original.len());
    assert_eq!(table % 4, 0);
    assert!(table - nested >= LOCAL_FIXED);
}

#[test]
fn rewrites_the_manifest_for_the_loader() {
    let (patched, factory) = loader_manifest(MANIFEST).expect("patch");
    assert_eq!(
        axml::integer_attribute(&patched, "uses-sdk", "minSdkVersion").expect("sdk"),
        Some(28)
    );
    assert_eq!(
        axml::attribute_values(&patched, "application", "appComponentFactory").expect("factory"),
        ["app.astral.android.Loader"]
    );
    assert_eq!(factory.as_deref(), Some("app.astral.fixture.Factory"));
    assert_eq!(
        axml::attribute_values(&patched, "activity", "name").expect("activity"),
        ["app.astral.fixture.Main"]
    );
}

#[test]
fn puts_the_loader_into_the_first_free_code_file() {
    let named = |names: &[&str]| {
        loader_code_name(
            &names
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>(),
        )
    };

    assert_eq!(named(&["resources.arsc"]), "classes.dex");
    assert_eq!(named(&["classes.dex"]), "classes2.dex");
    assert_eq!(
        named(&["classes2.dex", "classes.dex", "classes3.dex"]),
        "classes4.dex"
    );
    assert_eq!(named(&["classes.dex", "classes3.dex"]), "classes2.dex");
}

#[test]
fn embedding_the_loader_keeps_the_code_files_the_startup_profile_names() {
    let directory = temporary("loader-order");
    let library = directory.0.join("libastral.so");
    let resources = directory.0.join("resources");
    std::fs::create_dir_all(&resources).expect("resources");
    std::fs::write(&library, b"elf").expect("library");
    let unsigned = archive(&[
        ("AndroidManifest.xml", MANIFEST, CompressionMethod::Deflated),
        ("classes.dex", b"first", CompressionMethod::Deflated),
        ("classes2.dex", b"second", CompressionMethod::Deflated),
        (
            "assets/dexopt/baseline.prof",
            b"profile",
            CompressionMethod::Stored,
        ),
    ]);
    let apk = directory.0.join("base.apk");
    std::fs::write(
        &apk,
        sign_v2(&align(&unsigned).expect("align"), &fixture_key()).expect("sign"),
    )
    .expect("apk");
    let loader = loader(&library, &resources, fixture_key()).expect("loader");
    embed_loader(&apk, &loader, Placement::InsideDiscord).expect("embed");
    let entries = read_zip(&apk);

    assert_eq!(entries["classes.dex"], b"first");
    assert_eq!(entries["classes2.dex"], b"second");
    assert_eq!(entries["assets/dexopt/baseline.prof"], b"profile");
    let name = b"Lapp/astral/android/Loader;";
    assert!(
        entries["classes3.dex"]
            .windows(name.len())
            .any(|window| window == name)
    );
    assert!(!entries.contains_key("classes4.dex"));
}

#[test]
fn recognises_jar_signature_files() {
    for name in [
        "META-INF/MANIFEST.MF",
        "META-INF/BNDLTOOL.SF",
        "META-INF/CERT.RSA",
        "META-INF/KEY.EC",
    ] {
        assert!(is_jar_signature(name), "{name}");
    }

    for name in [
        "META-INF/services/x.SF",
        "META-INF/LICENSE.txt",
        "assets/CERT.RSA",
    ] {
        assert!(!is_jar_signature(name), "{name}");
    }
}
