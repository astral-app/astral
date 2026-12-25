use astral_lint::toml_update::{ManifestChange, manifest, theme};

const MANIFEST: &str = r#"# The greeter
id = "astral.greeter"
name = "Greeter" # shown in the marketplace
description = "Says hello."
version = "1.4.2"
icon = "HandIcon"
main = "main.lua"
min_api_version = "0.4.0"
network_hosts = ["example.com"]
permissions = ["discord.messages.send"]

[[authors]]
name = "adrian"
id = "1"
"#;

fn change(api: &str, permissions: &[&str]) -> ManifestChange {
    ManifestChange {
        manifest: MANIFEST.to_owned(),
        name: None,
        min_api_version: api.to_owned(),
        permissions: permissions.iter().map(|&name| name.to_owned()).collect(),
    }
}

#[test]
fn a_manifest_the_code_did_not_outgrow_stays_as_it_is() {
    assert_eq!(manifest(&change("0.3.9", &[])).unwrap(), MANIFEST);
}

#[test]
fn a_manifest_gains_what_the_code_now_needs() {
    let updated = manifest(&ManifestChange {
        name: Some("Hello".to_owned()),
        ..change("0.10.0", &["discord.messages.send", "network"])
    });
    let expected = MANIFEST
        .replace("name = \"Greeter\"", "name = \"Hello\"")
        .replace("0.4.0", "0.10.0")
        .replace(
            "[\"discord.messages.send\"]",
            "[\"discord.messages.send\", \"network\"]",
        );

    assert_eq!(updated.unwrap(), expected);
}

#[test]
fn a_manifest_that_does_not_parse_is_refused() {
    let broken = ManifestChange {
        manifest: "id = ".to_owned(),
        ..change("0.1.0", &[])
    };

    assert!(manifest(&broken).is_err());
}

const THEME: &str = r##"id = "astral.midnight"
name = "Midnight"
version = "1.0.0"

[[authors]]
name = "adrian"
id = "1"

# Backgrounds
[colors]
FF1A1A1E = "FF000000" # base
FF202024 = "FF050505"

[radius]
scale = 1.0

[[elements]]
id = "chat-input"
radius = 18
"##;

fn studio_copy(text: &str) -> String {
    text.replace("astral.midnight", "midnight")
        .replace("scale = 1.0", "scale = 1")
        .replace(
            "name = \"adrian\"\nid = \"1\"",
            "name = \"you\"\nid = \"0\"",
        )
        .replace("# Backgrounds\n", "")
        .replace(" # base", "")
}

#[test]
fn an_unchanged_theme_stays_as_it_is() {
    assert_eq!(theme(THEME, &studio_copy(THEME)).unwrap(), THEME);
}

#[test]
fn a_changed_theme_keeps_the_rest_of_its_file() {
    let edited = |text: &str| {
        text.replace("FF000000", "FF111111")
            .replace("FF202024 = \"FF050505\"\n", "")
            .replace("radius = 18", "radius = 20")
    };

    let ours = format!("{}\n[font]\nscale = 1.2\n", edited(&studio_copy(THEME)));
    let updated = theme(THEME, &ours).unwrap();

    assert!(updated.starts_with(edited(THEME).split("[[elements]]").next().unwrap()));
    assert!(updated.contains("[font]\nscale = 1.2"));
    assert_eq!(theme(&updated, &ours).unwrap(), updated);
}
