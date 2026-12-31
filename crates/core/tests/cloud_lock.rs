use astral_core::app::cloud::merge::{Document, Install, merge};
use astral_core::app::cloud::sealing::{
    Key, Refusal, is_locked_with, open, read, seal, synced_link, write,
};
use astral_core::settings::pages::sync_lock::{LINK_PREFIX, turn_on_spec};
use astral_sync_format::State;

use serde_json::json;

const ACCOUNT: &str = "1234567890";
const SECRET_SETTING: &str = "a-setting-nobody-else-may-read";

fn install(id: &str) -> Install {
    Install {
        id: id.into(),
        url: format!("https://cdn.example/{id}/"),
        enabled: true,
    }
}

fn with_plugins(ids: &[&str]) -> Document {
    let mut document = Document::empty();
    document.kind_mut("plugins").installs = ids.iter().map(|id| install(id)).collect();
    document.settings.insert(
        "astral.a".into(),
        json!({ "note": SECRET_SETTING })
            .as_object()
            .cloned()
            .expect("store"),
    );

    document
}

fn key() -> Key {
    Key::random().expect("a random key")
}

fn nothing_stored() -> State {
    serde_json::from_value(json!({ "revision": 0, "updatedAt": null })).expect("a state")
}

#[derive(Default)]
struct Service {
    revision: u64,
    sealed: Option<String>,
}

impl Service {
    fn state(&self) -> State {
        State {
            revision: self.revision,
            sealed: self.sealed.clone(),
            ..nothing_stored()
        }
    }

    fn upload(&mut self, key: &Key, document: &Document) {
        let remote = read(self.state(), ACCOUNT, Some(key)).expect("readable");
        let (put, _) = write(&remote, document, ACCOUNT, key).expect("an upload");
        let body = serde_json::to_string(&put).expect("a body");
        assert!(!body.contains(SECRET_SETTING));
        assert!(!body.contains("astral.a"));
        assert!(!body.contains("document"));
        assert_eq!(put.revision, self.revision);
        self.revision += 1;
        self.sealed = put.sealed;
    }

    fn download(&self, key: &Key) -> Document {
        read(self.state(), ACCOUNT, Some(key))
            .expect("readable")
            .document
    }
}

#[test]
fn two_phones_with_the_key_merge_as_without_a_lock() {
    let first = key();
    let second = Key::parse(&first.code()).expect("the code of the first phone");
    let mut service = Service::default();
    service.upload(&first, &with_plugins(&["astral.a"]));
    let base = service.download(&second);

    service.upload(&first, &with_plugins(&["astral.a", "astral.b"]));
    let theirs = service.download(&second);
    let merged = merge(&base, &with_plugins(&["astral.a", "astral.c"]), &theirs);
    service.upload(&second, &merged.document);

    let mut ids: Vec<String> = service
        .download(&first)
        .kind("plugins")
        .installs
        .into_iter()
        .map(|install| install.id)
        .collect();
    ids.sort();
    assert_eq!(ids, ["astral.a", "astral.b", "astral.c"]);
    assert_eq!(
        service.download(&first).settings["astral.a"]["note"],
        SECRET_SETTING
    );
}

#[test]
fn data_opens_only_with_its_key_account_and_revision() {
    let own = key();
    let document = with_plugins(&["astral.a"]);
    let sealed = seal(&own, ACCOUNT, 3, &document).expect("sealed");

    assert_eq!(open(&own, ACCOUNT, 3, &sealed), Ok(document));
    assert_eq!(open(&key(), ACCOUNT, 3, &sealed), Err(Refusal::WrongKey));
    assert_eq!(open(&own, "99", 3, &sealed), Err(Refusal::WrongKey));
    assert_eq!(open(&own, ACCOUNT, 4, &sealed), Err(Refusal::WrongKey));
    assert_eq!(open(&own, ACCOUNT, 3, "AAAA"), Err(Refusal::WrongKey));
}

#[test]
fn small_changes_do_not_show_in_the_size() {
    let own = key();
    let length = |ids: &[&str]| seal(&own, ACCOUNT, 1, &with_plugins(ids)).map(|text| text.len());

    assert_eq!(length(&["astral.a"]), length(&["astral.a", "astral.b"]));
}

#[test]
fn a_locked_cloud_is_never_read_as_an_empty_one() {
    let own = key();

    let locked = State {
        revision: 2,
        sealed: seal(&own, ACCOUNT, 2, &with_plugins(&["astral.a"])),
        ..nothing_stored()
    };

    let readable = State {
        revision: 2,
        document: with_plugins(&["astral.a"]),
        ..nothing_stored()
    };

    assert_eq!(read(locked, ACCOUNT, None), Err(Refusal::NoKey));
    assert_eq!(read(readable, ACCOUNT, Some(&own)), Err(Refusal::NotSealed));
    assert!(read(nothing_stored(), ACCOUNT, Some(&own)).is_ok());
}

#[test]
fn a_lock_whose_answer_got_lost_keeps_its_key() {
    let own = key();
    let mut service = Service::default();
    assert!(!is_locked_with(service.state(), ACCOUNT, &own));

    service.upload(&own, &with_plugins(&["astral.a"]));

    assert!(is_locked_with(service.state(), ACCOUNT, &own));
    assert!(!is_locked_with(service.state(), ACCOUNT, &key()));
}

#[test]
fn a_recovery_code_survives_how_people_write_it() {
    let own = key();
    let code = own.code();

    assert_eq!(code.replace('-', "").len(), 29);
    assert!(Key::parse(&code.to_lowercase().replace('-', " ")) == Some(own.clone()));
    assert!(Key::parse(&code.replace('0', "O").replace('1', "l")) == Some(own));
}

#[test]
fn a_mistyped_recovery_code_is_refused() {
    let code = key().code();
    let first = if code.starts_with('A') { "B" } else { "A" };

    assert!(Key::parse(&format!("{first}{}", &code[1..])).is_none());
    assert!(Key::parse(&code[1..]).is_none());
    assert!(Key::parse("").is_none());
}

#[test]
fn settings_too_large_to_sync_keep_the_copy_the_cloud_had() {
    let own = key();

    let remote = State {
        revision: 1,
        document: with_plugins(&["astral.a"]),
        ..nothing_stored()
    };

    let mut document = with_plugins(&["astral.a"]);
    document
        .settings
        .get_mut("astral.a")
        .expect("the store")
        .insert("note".into(), json!("x".repeat(70 * 1024)));
    let (_, expected) = write(&remote, &document, ACCOUNT, &own).expect("an upload");

    assert_eq!(expected.skipped, ["astral.a"]);
    assert_eq!(
        expected.document.settings["astral.a"]["note"],
        SECRET_SETTING
    );
}

#[test]
fn install_links_lose_sign_in_details_and_fragments() {
    assert_eq!(
        synced_link("https://me:pass@example.com/a@b/#top").as_deref(),
        Some("https://example.com/a@b/")
    );
    assert_eq!(synced_link("file:///etc/passwd"), None);
    assert_eq!(synced_link("https:///nowhere"), None);
}

#[test]
fn the_sheet_warns_about_losing_the_key_before_it_offers_the_lock() {
    let spec = turn_on_spec("AAAA-BBBB").to_string();
    let warning = spec.find("nobody can open").expect("the warning");
    let button = spec.find("turn-on").expect("the button");

    assert!(warning < button);
    assert!(spec.contains("AAAA-BBBB"));
    assert_eq!(LINK_PREFIX, "astral://sync-key?code=");
}
