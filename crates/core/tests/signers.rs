use astral_core::plugins::repositories::{Repository, fingerprint, parse};
use astral_core::plugins::signers::{Signers, accepted};
use astral_core::settings::pages::repository_removal::spec;
use serde_json::json;

const OFFICIAL: &str = "official";
const FORK: &str = "fork";
const PLUGIN: &str = "astral.translate";

fn state(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("astral-signers-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();

    root
}

#[test]
fn a_new_signer_never_reads_the_secrets_of_the_first_one() {
    let root = state("secrets");
    let mut signers = Signers::open(&root);
    let name = format!("{PLUGIN}/token");
    assert_eq!(signers.secret_name(&name), name);

    signers.record(PLUGIN, OFFICIAL);
    assert_eq!(signers.secret_name(&name), name);

    signers.record(PLUGIN, FORK);
    let separate = format!("{PLUGIN}@{}/token", fingerprint(FORK));
    assert_eq!(signers.secret_name(&name), separate);
    assert_eq!(Signers::open(&root).secret_name(&name), separate);

    signers.record(PLUGIN, OFFICIAL);
    assert_eq!(signers.secret_name(&name), name);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn uninstalling_first_does_not_hand_the_secrets_over() {
    let root = state("uninstall");
    let mut signers = Signers::open(&root);
    signers.record(PLUGIN, OFFICIAL);
    signers.uninstalled(PLUGIN);
    assert_eq!(signers.signer(PLUGIN), None);

    signers.record(PLUGIN, FORK);
    assert_ne!(
        signers.secret_name(&format!("{PLUGIN}/token")),
        format!("{PLUGIN}/token")
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_plugin_only_runs_under_the_signer_it_was_installed_with_or_astral() {
    let trusted = [FORK.to_owned(), "third".to_owned()];
    let by = |signer: &'static str| move |key: &str| key == signer;

    assert_eq!(accepted(None, OFFICIAL, &trusted, by(FORK)), Some(FORK));
    assert_eq!(
        accepted(Some(FORK), OFFICIAL, &trusted, by(FORK)),
        Some(FORK)
    );
    assert_eq!(accepted(Some(FORK), OFFICIAL, &trusted, by("third")), None);
    assert_eq!(accepted(Some(OFFICIAL), OFFICIAL, &trusted, by(FORK)), None);
    assert_eq!(
        accepted(Some(FORK), OFFICIAL, &trusted, by(OFFICIAL)),
        Some(OFFICIAL)
    );
    assert_eq!(accepted(Some(FORK), OFFICIAL, &[], by(FORK)), None);
}

#[test]
fn a_repository_cannot_call_itself_astral() {
    let listed = json!([{
        "url": "https://addons.example/index.toml",
        "key": "sigstore:github:example/addons",
        "name": " Astral ",
    }]);

    assert_eq!(parse(Some(&listed))[0].name, "addons.example");
}

#[test]
fn removing_a_repository_names_the_plugins_that_stop() {
    let repository = Repository {
        url: "https://addons.example/index.toml".into(),
        key: FORK.into(),
        name: "Example".into(),
    };

    let actions = |affected: &[String]| -> Vec<String> {
        spec(&repository, affected, &[])["footer"][0]["buttons"]
            .as_array()
            .unwrap()
            .iter()
            .map(|button| button["action"].as_str().unwrap().to_owned())
            .collect()
    };

    assert_eq!(actions(&[]), ["keep"]);
    assert_eq!(actions(&["Clock".to_owned()]), ["uninstall", "keep"]);
    assert!(
        spec(&repository, &["Clock".to_owned()], &[])
            .to_string()
            .contains("Clock")
    );
}

#[test]
fn the_older_file_still_says_who_owns_the_secrets() {
    let root = state("older");
    let older = root.join("plugin-signers.json");
    let record = json!({PLUGIN: {"signer": FORK, "first": OFFICIAL}});
    std::fs::write(&older, record.to_string()).unwrap();

    let separate = format!("{PLUGIN}@{}/token", fingerprint(FORK));
    let name = format!("{PLUGIN}/token");
    assert_eq!(Signers::open(&root).secret_name(&name), separate);
    assert!(!older.exists());
    assert_eq!(Signers::open(&root).secret_name(&name), separate);
    std::fs::remove_dir_all(root).unwrap();
}
