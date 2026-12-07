use std::io::Write;

use astral_tools::apk_patcher::{config_json, is_jar_signature, loader_manifest};
use astral_tools::apk_signing::{DebugKey, sign_v2, signer_certificate, verify};
use astral_tools::axml;
use astral_tools::java_keystore;
use astral_tools::zip_align::{align, align_linked};
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

const MANIFEST: &[u8] = include_bytes!("fixtures/loader-manifest.axml");
const KEYSTORE: &[u8] = include_bytes!("fixtures/test.keystore");
const LOCAL_FIXED: usize = 30;

fn archive(entries: &[(&str, &[u8], CompressionMethod)]) -> Vec<u8> {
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

fn fixture_key() -> DebugKey {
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
        (
            "assets/lspatch/origin.apk",
            &original,
            CompressionMethod::Stored,
        ),
    ]);
    let linked = align_linked(&patched, Some("assets/lspatch/origin.apk")).expect("link");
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
        .find(|(name, _, _)| name.ends_with("origin.apk"))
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
    let (patched, config) = loader_manifest(MANIFEST, "abcd").expect("patch");
    assert_eq!(
        axml::integer_attribute(&patched, "uses-sdk", "minSdkVersion").expect("sdk"),
        Some(28)
    );
    assert_eq!(
        axml::attribute_values(&patched, "application", "appComponentFactory").expect("factory"),
        ["org.lsposed.lspatch.metaloader.LSPAppComponentFactoryStub"]
    );
    assert_eq!(
        axml::attribute_values(&patched, "meta-data", "name").expect("names"),
        ["existing", "lspatch"]
    );
    let encoded = &axml::attribute_values(&patched, "meta-data", "value").expect("values")[1];
    let decoded = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, encoded)
        .expect("base64");
    assert_eq!(String::from_utf8(decoded).expect("utf8"), config);
    assert!(config.contains(r#""appComponentFactory":"app.astral.fixture.Factory""#));
    assert_eq!(
        axml::attribute_values(&patched, "activity", "name").expect("activity"),
        ["app.astral.fixture.Main"]
    );
}

#[test]
fn writes_lspatch_config_fields_in_order() {
    assert_eq!(
        config_json("ab", None),
        r#"{"useManager":false,"debuggable":false,"sigBypassLevel":2,"originalSignature":"ab","injectDex":false,"addedPermissions":[],"injectDocumentsProvider":false,"lspConfig":{"API_CODE":102,"VERSION_CODE":487,"VERSION_NAME":"1.2","CORE_VERSION_CODE":7306,"CORE_VERSION_NAME":"canary-3106","CORE_VERSION_HASH":"e00c5c5038bbcc14e0b382ab893301d6993e6989"}}"#
    );
    assert!(
        config_json("ab", Some("a.B"))
            .contains(r#""originalSignature":"ab","appComponentFactory":"a.B","injectDex""#)
    );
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
