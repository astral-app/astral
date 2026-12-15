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
fn auditable_builds_go_through_cargo_auditable() {
    let arguments = astral_tools::repo::strings(&["build", "-p", "astral"]);

    assert_eq!(
        astral_tools::repo::cargo_build(arguments.clone(), true),
        astral_tools::repo::strings(&["auditable", "build", "-p", "astral"])
    );
    assert_eq!(
        astral_tools::repo::cargo_build(arguments.clone(), false),
        arguments
    );
}
