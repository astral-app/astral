use astral_lua::host::http::choices;
use serde_json::json;

#[test]
fn suggestions_become_discord_choices() {
    let returned = json!(["en", 3, { "name": "Japanese", "value": "ja" }, true]);

    assert_eq!(
        choices(&returned),
        json!([
            { "name": "en", "value": "en" },
            { "name": "3", "value": 3 },
            { "name": "Japanese", "value": "ja" },
        ])
    );
}

#[test]
fn at_most_twenty_five_choices_are_sent() {
    let many: Vec<String> = (0..40).map(|index| index.to_string()).collect();

    assert_eq!(choices(&json!(many)).as_array().map(Vec::len), Some(25));
}
