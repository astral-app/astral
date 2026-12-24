use astral_tools::sbom::document;
use serde_json::json;

fn metadata() -> serde_json::Value {
    json!({
        "packages": [
            { "id": "a", "name": "astral-tools", "version": "0.1.0", "license": null, "source": null },
            { "id": "b", "name": "serde", "version": "1.0.0", "license": "MIT OR Apache-2.0", "source": "registry+https://github.com/rust-lang/crates.io-index" },
            { "id": "c", "name": "proptest", "version": "1.0.0", "license": "MIT", "source": "registry+https://github.com/rust-lang/crates.io-index" },
        ],
        "resolve": { "nodes": [
            { "id": "a", "deps": [
                { "pkg": "b", "dep_kinds": [{ "kind": null }] },
                { "pkg": "c", "dep_kinds": [{ "kind": "dev" }] },
            ] },
            { "id": "b", "deps": [] },
            { "id": "c", "deps": [] },
        ] },
    })
}

#[test]
fn the_sbom_lists_shipped_third_party_crates_only() {
    let bom = document(&metadata(), "0.16.0");

    assert_eq!(bom["bomFormat"], "CycloneDX");
    assert_eq!(bom["metadata"]["component"]["version"], "0.16.0");
    assert_eq!(
        bom["components"],
        json!([{
            "type": "library",
            "bom-ref": "pkg:cargo/serde@1.0.0",
            "name": "serde",
            "version": "1.0.0",
            "purl": "pkg:cargo/serde@1.0.0",
            "licenses": [{ "expression": "MIT OR Apache-2.0" }],
        }])
    );
}

#[test]
fn the_sbom_serial_number_is_a_uuid_that_follows_the_content() {
    let serial = |version: &str| {
        let bom = document(&metadata(), version);
        bom["serialNumber"]
            .as_str()
            .expect("serial number")
            .to_owned()
    };

    let pattern = regex::Regex::new(
        "^urn:uuid:[0-9a-f]{8}-[0-9a-f]{4}-8[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$",
    )
    .expect("uuid pattern");

    assert!(pattern.is_match(&serial("0.16.0")));
    assert_eq!(serial("0.16.0"), serial("0.16.0"));
    assert_ne!(serial("0.16.0"), serial("0.17.0"));
}

#[test]
fn the_embedded_list_follows_the_cargo_auditable_format() {
    assert_eq!(
        astral_tools::sbom::audit_data(&metadata(), "astral-tools"),
        json!({ "packages": [
            { "name": "astral-tools", "version": "0.1.0", "source": "local", "dependencies": [1], "root": true },
            { "name": "serde", "version": "1.0.0", "source": "crates.io" },
        ] })
    );
}

#[test]
fn an_unchanged_dependency_list_is_not_written_again() {
    let folder = astral_tools::repo::scratch().expect("temporary folder");
    let file = folder.0.join("list.zlib");
    astral_tools::files::write_if_changed(&file, b"one").expect("first write");
    let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1);
    std::fs::File::options()
        .write(true)
        .open(&file)
        .and_then(|list| list.set_modified(old))
        .expect("age the list");

    let modified = || {
        file.metadata()
            .and_then(|list| list.modified())
            .expect("time")
    };

    astral_tools::files::write_if_changed(&file, b"one").expect("same content");
    assert_eq!(modified(), old);

    astral_tools::files::write_if_changed(&file, b"two").expect("new content");
    assert_ne!(modified(), old);
    assert_eq!(std::fs::read(&file).expect("list"), b"two");
}
