use astral_core::app::cloud::account::{authorize_path, code_from};
use astral_core::app::cloud::api::read_response;
use astral_core::app::cloud::device::{core_settings, describe_installed, is_local_key};
use astral_core::app::cloud::sessions::{Sessions, read};
use astral_core::settings::sync_devices_page::session_rows;

use astral_core::app::cloud::merge::{
    Action, Bucket, Document, Install, RemovedAddons, Strategy, hold_settings, keep_unexplained,
    leave_out_unfit_settings, mass_removal, merge, plan, reconcile_base,
};

use serde_json::{Value, json};

fn plugin(id: &str, enabled: bool) -> Install {
    plugin_at(id, enabled, &format!("https://cdn.example/{id}/"))
}

fn plugin_at(id: &str, enabled: bool, url: &str) -> Install {
    Install {
        id: id.into(),
        url: url.into(),
        enabled,
    }
}

fn bucket(value: &Value) -> Bucket {
    value.as_object().cloned().unwrap_or_default()
}

fn doc(plugins: Vec<Install>, theme: Option<&str>, settings: &Value) -> Document {
    let mut document = Document::empty();
    document
        .addons
        .get_mut("plugins")
        .expect("plugins")
        .installs = plugins;
    document.addons.get_mut("themes").expect("themes").applied = theme.map(str::to_owned);

    for (name, values) in settings.as_object().cloned().unwrap_or_default() {
        document.settings.insert(name, bucket(&values));
    }

    document
}

fn empty() -> Document {
    doc(vec![], None, &json!({}))
}

#[test]
fn installs_an_addon_added_remotely() {
    let merged = merge(
        &empty(),
        &empty(),
        &doc(vec![plugin("a", true)], None, &json!({})),
    );
    assert_eq!(
        merged.actions,
        vec![Action::Install {
            kind: "plugins".into(),
            install: plugin("a", true)
        }]
    );
    assert_eq!(
        merged.document.kind("plugins").installs,
        vec![plugin("a", true)]
    );
}

#[test]
fn deletes_an_addon_removed_remotely() {
    let base = doc(vec![plugin("a", true), plugin("b", true)], None, &json!({}));
    let merged = merge(
        &base,
        &base,
        &doc(vec![plugin("b", true)], None, &json!({})),
    );
    assert_eq!(
        merged.actions,
        vec![Action::Delete {
            kind: "plugins".into(),
            id: "a".into()
        }]
    );
    assert_eq!(
        merged.document.kind("plugins").installs,
        vec![plugin("b", true)]
    );
}

#[test]
fn keeps_local_only_changes_and_pushes_them() {
    let base = doc(
        vec![plugin("a", true)],
        None,
        &json!({"astral": {"toasts": true}}),
    );
    let local = doc(
        vec![plugin("a", false), plugin("b", true)],
        Some("dark"),
        &json!({"astral": {"toasts": false}}),
    );
    let merged = merge(&base, &local, &base);
    assert!(merged.actions.is_empty());
    assert_eq!(merged.document, local);
}

#[test]
fn keeps_a_local_delete_instead_of_reinstalling_it() {
    let base = doc(vec![plugin("a", true)], None, &json!({}));
    let merged = merge(&base, &empty(), &base);
    assert!(merged.actions.is_empty());
    assert!(merged.document.kind("plugins").installs.is_empty());
}

#[test]
fn applies_remote_enabled_applied_and_url_changes() {
    let base = doc(vec![plugin("a", true)], None, &json!({}));
    let moved = plugin_at("a", false, "https://example.com/a/");
    let merged = merge(
        &base,
        &base,
        &doc(vec![moved.clone()], Some("dark"), &json!({})),
    );
    assert_eq!(
        merged.actions,
        vec![
            Action::Install {
                kind: "plugins".into(),
                install: moved
            },
            Action::SetEnabled {
                kind: "plugins".into(),
                id: "a".into(),
                enabled: false
            },
            Action::Apply {
                kind: "themes".into(),
                id: Some("dark".into())
            },
        ]
    );
}

#[test]
fn applies_remote_setting_changes_key_by_key_while_local_ones_stand() {
    let base = doc(
        vec![],
        None,
        &json!({"astral": {"a": 1, "b": 1, "c": 1}, "p": {"x": 1}}),
    );
    let local = doc(
        vec![],
        None,
        &json!({"astral": {"a": 2, "b": 1, "c": 1}, "p": {"x": 1}}),
    );
    let remote = doc(
        vec![],
        None,
        &json!({"astral": {"a": 1, "b": {"nested": true}, "c": 1}}),
    );
    let merged = merge(&base, &local, &remote);
    assert_eq!(
        merged.actions,
        vec![
            Action::SetSetting {
                store: "astral".into(),
                key: "b".into(),
                value: Some(json!({"nested": true}))
            },
            Action::SetSetting {
                store: "p".into(),
                key: "x".into(),
                value: None
            },
        ]
    );
    assert_eq!(
        merged.document.settings,
        doc(
            vec![],
            None,
            &json!({"astral": {"a": 2, "b": {"nested": true}, "c": 1}})
        )
        .settings
    );
}

#[test]
fn a_first_sync_unions_addons_and_adopts_remote_settings() {
    let local = doc(
        vec![plugin("mine", true)],
        None,
        &json!({"astral": {"a": 1}}),
    );
    let remote = doc(
        vec![plugin("theirs", true)],
        None,
        &json!({"astral": {"a": 2}}),
    );
    let merged = merge(&Document::empty(), &local, &remote);
    let ids: Vec<String> = merged
        .document
        .kind("plugins")
        .installs
        .into_iter()
        .map(|install| install.id)
        .collect();
    assert_eq!(ids, ["mine", "theirs"]);
    assert_eq!(merged.document.settings, remote.settings);
    assert_eq!(
        merged.actions.iter().map(Action::order).collect::<Vec<_>>(),
        [0, 5]
    );
}

#[test]
fn merging_its_own_output_again_yields_no_actions() {
    let base = doc(
        vec![plugin("a", true), plugin("b", true)],
        None,
        &json!({"astral": {"a": 1}}),
    );
    let local = doc(
        vec![plugin("a", true), plugin("c", true)],
        None,
        &json!({"astral": {"a": 1}}),
    );
    let remote = doc(
        vec![plugin("a", false), plugin("d", true)],
        Some("dark"),
        &json!({"astral": {"a": 3}}),
    );
    let first = merge(&base, &local, &remote);
    let second = merge(&base, &first.document, &remote);
    assert!(!first.actions.is_empty());
    assert!(second.actions.is_empty());
    assert_eq!(second.document, first.document);
    assert!(
        merge(&first.document, &first.document, &first.document)
            .actions
            .is_empty()
    );
}

#[test]
fn a_failed_install_is_retried_instead_of_read_as_a_delete() {
    let remote = doc(vec![plugin("a", true)], None, &json!({}));
    let merged = merge(&empty(), &empty(), &remote);
    let base = reconcile_base(&merged.document, &empty(), &merged.actions);
    assert_eq!(merge(&base, &empty(), &remote).actions, merged.actions);
}

fn with_theme(mut document: Document, id: &str) -> Document {
    let themes = document.addons.get_mut("themes").expect("themes");
    themes.installs.push(plugin(id, true));
    themes.applied = Some(id.into());
    document
}

fn phone_a_setup() -> Document {
    with_theme(
        doc(
            vec![plugin("a", true)],
            None,
            &json!({"a": {"color": "red"}}),
        ),
        "dark",
    )
}

#[test]
fn a_failed_install_never_removes_settings_or_the_theme_from_the_cloud() {
    let remote = phone_a_setup();
    let phone_b = doc(vec![], Some("own"), &json!({}));
    let first = merge(&empty(), &phone_b, &remote);
    let failed: Vec<Action> = first
        .actions
        .iter()
        .filter(|action| matches!(action, Action::Install { .. } | Action::Apply { .. }))
        .cloned()
        .collect();
    let mut base = reconcile_base(&first.document, &empty(), &failed);
    assert!(!base.settings.contains_key("a"));

    for _ in 0..3 {
        let next = merge(&base, &phone_b, &remote);
        assert_eq!(next.document, remote);
        base = reconcile_base(&next.document, &base, &failed);
    }

    let phone_a = merge(&remote, &remote, &remote);
    assert!(phone_a.actions.is_empty());
}

#[test]
fn a_base_saved_by_an_older_version_after_a_failed_install_removes_nothing() {
    let remote = phone_a_setup();
    let mut base = remote.clone();

    for kind in base.addons.values_mut() {
        kind.installs.clear();
    }

    let planned = merge(&base, &empty(), &remote);
    assert_eq!(planned.document, remote);
}

#[test]
fn a_failed_delete_is_retried_instead_of_read_as_an_add() {
    let previous = doc(vec![plugin("a", true)], None, &json!({}));
    let merged = merge(&previous, &previous, &empty());
    let base = reconcile_base(&merged.document, &previous, &merged.actions);
    assert_eq!(merge(&base, &previous, &empty()).actions, merged.actions);
}

fn plan_sides() -> (Document, Document, Document) {
    (
        doc(
            vec![plugin("shared", true)],
            None,
            &json!({"astral": {"a": 1}}),
        ),
        doc(
            vec![plugin("shared", false), plugin("mine", true)],
            None,
            &json!({"astral": {"a": 2, "b": 1}}),
        ),
        doc(
            vec![plugin("shared", true), plugin("theirs", true)],
            None,
            &json!({"astral": {"a": 3}}),
        ),
    )
}

#[test]
fn pull_makes_this_device_match_the_cloud() {
    let (base, local, remote) = plan_sides();
    let planned = plan(Strategy::Pull, &base, &local, &remote);
    assert_eq!(planned.document, remote);

    for expected in [
        Action::Delete {
            kind: "plugins".into(),
            id: "mine".into(),
        },
        Action::Install {
            kind: "plugins".into(),
            install: plugin("theirs", true),
        },
        Action::SetEnabled {
            kind: "plugins".into(),
            id: "shared".into(),
            enabled: true,
        },
        Action::SetSetting {
            store: "astral".into(),
            key: "b".into(),
            value: None,
        },
    ] {
        assert!(planned.actions.contains(&expected), "missing {expected:?}");
    }

    assert!(
        plan(
            Strategy::Pull,
            &planned.document,
            &planned.document,
            &remote
        )
        .actions
        .is_empty()
    );
}

#[test]
fn push_keeps_this_device_as_it_is() {
    let (base, local, remote) = plan_sides();
    let planned = plan(Strategy::Push, &base, &local, &remote);
    assert_eq!(planned.document, local);
    assert!(planned.actions.is_empty());
}

#[test]
fn documents_round_trip_through_the_server_shape() {
    let document = doc(
        vec![plugin("a", true)],
        Some("dark"),
        &json!({"astral": {"a": 1}}),
    );
    let text = serde_json::to_string(&document).expect("encodes");
    let back: Document = serde_json::from_str(&text).expect("decodes");
    assert_eq!(back, document);
    let partial: Document =
        serde_json::from_str(r#"{"addons":{"plugins":{"installs":[]}}}"#).expect("partial");
    assert!(partial.settings.is_empty());
}

#[test]
fn device_local_settings_never_sync() {
    assert!(is_local_key("astral", "developer-mode"));
    assert!(is_local_key("astral", "theme"));
    assert!(is_local_key("astral::sync", "base"));
    assert!(!is_local_key("astral", "auto-update"));
    assert!(!is_local_key("plugins", "astral.reviewdb.setting.notify"));
    let core = core_settings(
        &json!({"astral": {"auto-update": true, "safe-mode": true, "catalog-refreshed-at": 5}}),
    );
    assert_eq!(Value::Object(core), json!({"auto-update": true}));
}

#[test]
fn authorizes_through_discord_and_reads_the_code_back() {
    let config = json!({"clientId": "1578682798208852009", "redirectUri": "https://api.astral.llc/discord/callback", "scopes": ["identify"]});
    let path = authorize_path(&config, "abc").expect("path");
    assert_eq!(
        path,
        "/oauth2/authorize?client_id=1578682798208852009&response_type=code&scope=identify&redirect_uri=https%3A%2F%2Fapi.astral.llc%2Fdiscord%2Fcallback&state=abc"
    );
    assert!(authorize_path(&json!({"clientId": "1"}), "abc").is_none());
    let location = "https://api.astral.llc/discord/callback?code=xyz&state=abc";
    assert_eq!(code_from(location, "abc").as_deref(), Some("xyz"));
    assert_eq!(code_from(location, "other"), None);
}

#[test]
fn reads_server_errors_by_code() {
    let conflict = read_response(
        &json!({"status": 409, "ok": false, "body": r#"{"code":"sync_conflict","message":"stale"}"#}),
    );
    let error = conflict.expect_err("conflict");
    assert!(error.is_conflict());
    assert_eq!(error.message, "stale");
    let ok = read_response(&json!({"status": 200, "ok": true, "body": r#"{"revision":3}"#}))
        .expect("ok");
    assert_eq!(ok["revision"], 3);
    let offline = read_response(&json!({"status": 0, "ok": false, "body": "", "error": "offline"}))
        .expect_err("offline");
    assert_eq!(offline.message, "offline");
}

fn five_plugins() -> Document {
    doc(
        ["a", "b", "c", "d", "e"]
            .map(|id| plugin(id, true))
            .to_vec(),
        None,
        &json!({"a": {"color": "red"}}),
    )
}

#[test]
fn an_installed_addon_the_catalog_lacks_keeps_its_synced_link() {
    let synced = five_plugins();
    let installed = [
        json!({"id": "a", "enabled": false}),
        json!({"id": "local-only", "enabled": true}),
    ];
    let described = describe_installed("plugins", &installed, None, &json!({}), &[&synced]);
    assert_eq!(described.installs, vec![plugin("a", false)]);
}

#[test]
fn the_catalog_link_wins_over_the_synced_one() {
    let catalog = json!({"plugins": [{"id": "a", "base": "https://moved.example/a/"}]});
    let installed = [json!({"id": "a", "enabled": true})];
    let described = describe_installed("plugins", &installed, None, &catalog, &[&five_plugins()]);
    assert_eq!(
        described.installs,
        vec![plugin_at("a", true, "https://moved.example/a/")]
    );
}

#[test]
fn addons_that_vanished_without_an_uninstall_stay_in_the_cloud() {
    let base = five_plugins();
    let mut remote = five_plugins();
    remote.addons.get_mut("plugins").expect("plugins").installs[1].enabled = false;
    let mut local = empty();
    keep_unexplained(&mut local, &base, &remote, &RemovedAddons::new());

    for strategy in [Strategy::Merge, Strategy::Push] {
        let planned = plan(strategy, &base, &local, &remote);
        assert_eq!(planned.document, remote);
        assert!(planned.actions.is_empty());
    }
}

#[test]
fn an_uninstalled_addon_still_leaves_the_cloud() {
    let base = five_plugins();
    let mut local = five_plugins();
    local
        .addons
        .get_mut("plugins")
        .expect("plugins")
        .installs
        .clear();
    local.settings.clear();
    let removed: RemovedAddons = ["a", "b", "c", "d", "e"]
        .iter()
        .map(|id| ("plugins".to_owned(), (*id).to_owned()))
        .collect();
    keep_unexplained(&mut local, &base, &base, &removed);
    let planned = plan(Strategy::Merge, &base, &local, &base);
    assert!(planned.document.kind("plugins").installs.is_empty());
    assert!(planned.document.settings.is_empty());
}

#[test]
fn an_addon_removed_on_both_sides_is_not_brought_back() {
    let mut local = empty();
    keep_unexplained(&mut local, &five_plugins(), &empty(), &RemovedAddons::new());
    assert_eq!(local, empty());
}

#[test]
fn a_cloud_that_lost_most_addons_is_a_mass_removal() {
    let local = five_plugins();
    let emptied = merge(&local, &local, &empty());
    assert_eq!(mass_removal(&local, &emptied.actions), Some(5));

    let trimmed_cloud = doc(
        vec![plugin("a", true), plugin("b", true), plugin("c", true)],
        None,
        &json!({}),
    );
    let trimmed = merge(&local, &local, &trimmed_cloud);
    assert_eq!(mass_removal(&local, &trimmed.actions), None);
}

#[test]
fn the_applied_sound_pack_is_no_setting_and_stays_as_older_versions_left_it() {
    assert!(is_local_key("astral", "sound-pack"));
    assert!(is_local_key(
        "astral",
        astral_core::app::shown_screen::SETTING
    ));

    let base = doc(
        vec![],
        None,
        &json!({"astral": {"sound-pack": "old", "a": 1}}),
    );
    let local = doc(vec![], None, &json!({"astral": {"a": 2}}));
    let remote = doc(
        vec![],
        None,
        &json!({"astral": {"sound-pack": "new", "a": 1}}),
    );
    let merged = merge(&base, &local, &remote);

    assert!(merged.actions.is_empty());
    assert_eq!(
        merged.document.settings["astral"],
        bucket(&json!({"sound-pack": "new", "a": 2}))
    );
}

#[test]
fn only_other_devices_can_be_signed_out_from_the_list() {
    let answer = json!({ "sessions": [
        { "id": "aa", "device": "iPhone SE", "created_at": 1, "used_at": 2, "current": true },
        { "id": "bb", "device": null, "created_at": 1, "used_at": 2, "current": false },
    ] });

    let Sessions::Listed(listed) = read(Ok(answer)) else {
        panic!("the list reads");
    };

    let rows = session_rows(&listed);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].title, "iPhone SE");
    assert!(rows[0].button.is_none() && rows[1].button.is_some());
    assert_eq!(session_rows(&listed[..1]).len(), 1);
    assert!(matches!(read(Ok(json!({}))), Sessions::Failed(_)));
}

#[test]
fn each_earlier_copy_can_be_put_back() {
    use astral_core::app::cloud::copies::{Copies, read};
    use astral_core::settings::sync_copies_page::rows;

    let answer = json!({ "copies": [
        { "revision": 12, "updatedAt": 1_798_000_000_000_i64, "bytes": 2048 },
        { "revision": 9, "updatedAt": 1_797_000_000_000_i64, "bytes": 10 },
    ] });
    let Copies::Listed(listed) = read(Ok(answer)) else {
        panic!("the list reads");
    };
    let shown = rows(&listed);
    assert_eq!(shown.len(), 2);
    assert_eq!(
        shown[0].button.as_ref().map(|button| button.key.as_str()),
        Some("copy-restore.12")
    );
    assert!(rows(&[])[0].button.is_none());
    assert!(matches!(read(Ok(json!({}))), Copies::Failed(_)));
}

#[test]
fn only_addons_of_a_known_kind_are_asked_about_when_sent_from_the_website() {
    use astral_core::app::cloud::sent_installs::read;

    let sent = read(&json!({ "installs": [
        { "kind": "plugin", "id": "astral.a", "sent_at": 5 },
        { "kind": "url", "id": "https://evil.example", "sent_at": 5 },
        { "kind": "theme" },
    ] }));
    assert_eq!(sent.len(), 1);
    assert_eq!(
        (sent[0].kind.as_str(), sent[0].id.as_str()),
        ("plugin", "astral.a")
    );
    assert!(read(&json!({})).is_empty());
}

#[test]
fn the_stored_data_page_lists_everything_the_service_keeps() {
    use astral_core::app::cloud::stored_data::{StoredData, read};
    use astral_core::settings::stored_data_page::rows;

    let data = json!({
        "account": { "id": "7", "name": "Ada" },
        "devices": [{ "device": "iPhone SE" }],
        "sync": { "updated_at": 1000, "document": { "addons": {
            "plugins": { "installs": [{ "id": "a" }, { "id": "b" }] },
            "themes": { "installs": [{ "id": "c" }] },
        } } },
        "sync_copies": [{}],
        "workspace": null,
        "reviews": [{}],
        "review_reports": [],
        "usage": { "minutes": 125 },
        "github_login": null,
        "badges": { "sponsor": true, "contributor": false },
        "phone_installs": [{ "kind": "plugin", "addon_id": "a" }],
        "support_threads": null,
    });

    let StoredData::Listed(listed) = read(Ok(data)) else {
        panic!("the copy reads");
    };

    let details: Vec<(String, String)> = rows(&listed)
        .iter()
        .map(|row| (row.key.replace("stored.", ""), row.detail.clone()))
        .collect();
    let expected = [
        ("account", "Ada"),
        ("devices", "1"),
        ("sync", "3"),
        ("copies", "1"),
        ("workspace", "0"),
        ("reviews", "1"),
        ("reports", "0"),
        ("usage", "2"),
        ("github", "None"),
        ("badges", "1"),
        ("waiting", "1"),
        ("support", "0"),
    ];
    assert_eq!(
        details,
        expected.map(|(key, detail)| (key.to_owned(), detail.to_owned()))
    );
    assert!(matches!(read(Ok(json!({}))), StoredData::Failed(_)));
}

fn scheduled_phone(shown: Option<&str>, on: bool, day: &str) -> Document {
    doc(
        vec![],
        shown,
        &json!({"astral": {"theme-schedule": on, "theme-day": day, "theme-night": "dark"}}),
    )
}

#[test]
fn a_scheduled_theme_shown_elsewhere_is_never_applied_or_pushed() {
    let phone = scheduled_phone(Some("light"), true, "light");
    let cloud = scheduled_phone(Some("dark"), true, "light");

    for base in [&phone, &cloud] {
        let merged = merge(base, &phone, &cloud);
        assert!(merged.actions.is_empty());
        assert_eq!(merged.document, cloud);
    }
}

#[test]
fn a_theme_picked_on_another_phone_reaches_the_day_slot_alone() {
    let base = scheduled_phone(Some("light"), true, "light");
    let cloud = scheduled_phone(Some("paper"), true, "paper");
    assert_eq!(
        merge(&base, &base, &cloud).actions,
        vec![Action::SetSetting {
            store: "astral".into(),
            key: "theme-day".into(),
            value: Some(json!("paper"))
        }]
    );
}

#[test]
fn turning_the_schedule_off_keeps_the_theme_of_the_phone_that_did() {
    let on = scheduled_phone(Some("light"), true, "light");
    let off = scheduled_phone(Some("dark"), false, "light");

    let here = merge(&on, &off, &on);
    assert!(here.actions.is_empty());
    assert_eq!(here.document, off);

    let other = merge(&on, &on, &off);
    assert!(other.actions.contains(&Action::Apply {
        kind: "themes".into(),
        id: Some("dark".into())
    }));
    assert_eq!(other.document, off);
}

#[test]
fn settings_too_large_to_sync_stay_on_both_sides() {
    let large = "x".repeat(70 * 1024);
    let base = doc(
        vec![],
        None,
        &json!({"plugins": {"a.note": "old", "a.color": 1}}),
    );
    let local = doc(
        vec![],
        None,
        &json!({"plugins": {"a.note": large, "a.color": 1}}),
    );
    let remote = doc(
        vec![],
        None,
        &json!({"plugins": {"a.note": "old", "a.color": 2}}),
    );
    let mut planned = merge(&base, &local, &remote);

    assert_eq!(
        leave_out_unfit_settings(&mut planned, &remote),
        vec!["plugins".to_owned()]
    );
    assert_eq!(
        planned.actions,
        vec![Action::SetSetting {
            store: "plugins".into(),
            key: "a.color".into(),
            value: Some(json!(2))
        }]
    );
    assert_eq!(planned.document.settings, remote.settings);
}

#[test]
fn a_value_nested_too_deep_does_not_hold_back_the_others() {
    let deep = json!([[[[[[[[[[1]]]]]]]]]]);
    let local = doc(
        vec![],
        None,
        &json!({"plugins": {"a.tree": deep, "a.color": 1}}),
    );
    let mut planned = merge(&empty(), &local, &empty());

    assert_eq!(leave_out_unfit_settings(&mut planned, &empty()).len(), 1);
    assert_eq!(
        planned.document.settings["plugins"],
        bucket(&json!({"a.color": 1}))
    );
}

#[test]
fn settings_that_fit_are_synced_as_they_are() {
    let local = doc(vec![], None, &json!({"plugins": {"a.color": 1}}));
    let mut planned = merge(&empty(), &local, &empty());

    assert!(leave_out_unfit_settings(&mut planned, &empty()).is_empty());
    assert_eq!(planned.document, local);
}

#[test]
fn settings_put_back_by_a_rollback_are_not_uploaded() {
    let with = |color: &str| {
        doc(
            vec![plugin("a", true)],
            None,
            &json!({ "a": { "color": color } }),
        )
    };

    let (base, mut device, cloud) = (with("agreed"), with("rolled back"), with("elsewhere"));
    let held = ["a".to_owned()];
    hold_settings(&mut device, &cloud, &held);

    for strategy in [Strategy::Merge, Strategy::Pull, Strategy::Push] {
        let planned = plan(strategy, &base, &device, &cloud);
        assert_eq!(planned.document, cloud);
        assert!(planned.actions.is_empty());
    }

    let mut agreed = reconcile_base(&cloud, &base, &[]);
    hold_settings(&mut agreed, &base, &held);
    assert_eq!(agreed.settings, base.settings);
}
