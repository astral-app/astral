use astral_service::github_account::GitHubAccount;
use serde_json::{from_value, json, to_value};

fn account(login: &str, id: u64) -> GitHubAccount {
    GitHubAccount::from_user(&json!({ "login": login, "id": id })).unwrap()
}

#[test]
fn a_renamed_account_is_still_the_same_one() {
    assert!(account("ada", 7).is_same(&account("ada-lovelace", 7)));
    assert!(!account("ada", 7).is_same(&account("ada", 8)));
}

#[test]
fn a_link_from_before_the_number_was_kept_is_compared_by_name() {
    let older: GitHubAccount = from_value(json!({ "github_login": "ada" })).unwrap();

    assert_eq!(older.id, None);
    assert!(older.is_same(&account("ada", 7)));
    assert!(!older.is_same(&account("grace", 7)));
    assert_ne!(older, account("ada", 7));
}

#[test]
fn the_stored_link_keeps_the_field_the_older_service_reads() {
    assert_eq!(
        to_value(account("ada", 7)).unwrap(),
        json!({ "github_login": "ada", "github_id": 7 })
    );
}
