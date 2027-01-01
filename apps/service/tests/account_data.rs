use astral_service::account::{StoredSession, session_entry};
use astral_service::account_data::{Stored, export, stored_keys};
use serde_json::json;

#[test]
fn the_copy_holds_what_is_stored_and_nothing_that_signs_in() {
    let hash = "0123456789abcdef".repeat(4);

    let device = StoredSession {
        token_hash: hash.clone(),
        device: Some("iPhone SE".into()),
        created_at: 1.0,
        used_at: 2.0,
    };

    let copy = export(
        Stored {
            account: json!({ "id": "7", "name": "Ada" }),
            devices: vec![session_entry(&device, &hash)],
            sync: json!({ "revision": 3, "document": r#"{"plugins":{}}"#, "updated_at": 5 }),
            sync_copies: vec![
                json!({ "revision": 2, "document": r#"{"themes":{}}"#, "updated_at": 4 }),
            ],
            workspace: json!({ "state": "not json", "updated_at": 6 }),
            reviews: vec![json!({ "addon_id": "astral.a", "rating": 5 })],
            link: json!({
                "github_login": "ada",
                "github_id": 7,
                "github_token": "gho_secret",
                "discord": { "access_token": "discord_secret" }
            }),
            ..Stored::default()
        },
        9,
    );

    assert_eq!(copy["sync"]["document"], json!({ "plugins": {} }));
    assert_eq!(copy["sync_copies"][0]["document"], json!({ "themes": {} }));
    assert_eq!(copy["workspace"]["state"], "not json");
    assert_eq!(copy["github_login"], "ada");
    assert_eq!(copy["github_id"], 7);
    assert_eq!(copy["devices"][0]["device"], "iPhone SE");
    assert_eq!(copy["usage"], json!(null));
    let text = copy.to_string();
    assert!(!text.contains("secret") && !text.contains(&hash));
}

#[test]
fn every_key_of_an_account_is_deleted_with_it() {
    assert_eq!(
        stored_keys("7"),
        ["link:7", "earned:7", "support-user:7"].map(str::to_owned)
    );
}
