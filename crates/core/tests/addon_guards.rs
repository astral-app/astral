use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use astral_core::lua::host as lua_host;
use astral_core::lua::host::arrange;
use serde_json::{Value, json};

use super::support::{
    self, developer_settings, eval, start_host, start_host_with_languages, stop_host, write,
};

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

fn plugin(root: &Path, identifier: &str, permissions: &str, main: &str) {
    let folder = root.join("plugins").join(identifier);
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = '{identifier}'\nname = '{identifier}'\nversion = '1.0'\nmain = 'main.lua'\npermissions = [{permissions}]\n"
        ),
    );
    write(&folder.join("main.lua"), main);
}

fn eventually(plugin: &str, code: &str, wanted: &str) {
    let mut seen = String::new();

    for _ in 0..200 {
        seen = eval(plugin, code);

        if seen == wanted {
            return;
        }

        std::thread::sleep(Duration::from_millis(10));
    }

    assert_eq!(seen, wanted);
}

#[test]
fn a_socket_answers_only_the_addon_that_opened_it() {
    let _serial = serial();
    let root = support::work("socket-owner");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("listener");
    let port = listener.local_addr().expect("address").port();
    plugin(
        &root,
        "astral.owner",
        "'network'",
        &format!("socket = astral.net.socket('ws://127.0.0.1:{port}/', fn() end)"),
    );
    plugin(&root, "astral.guesser", "'network'", "");
    start_host(&root, developer_settings(&root), None);
    let socket = eval("astral.owner", "return socket");
    let send = format!("return tostring(astral.net.send({socket}, 'hi'))");
    let close = format!("return tostring(astral.net.close({socket}))");

    assert_eq!(eval("astral.guesser", &send), "false");
    assert_eq!(eval("astral.guesser", &close), "false");
    assert_eq!(eval("astral.owner", &send), "true");
    assert_eq!(eval("astral.owner", &close), "true");
    stop_host();
}

#[test]
fn messages_between_addons_arrive_in_order() {
    let _serial = serial();
    let root = support::work("bus-order");
    plugin(&root, "astral.sender", "", "");
    plugin(
        &root,
        "astral.receiver",
        "",
        "seen = {} astral.bus.on('step', fn(step) table.insert(seen, step) end)",
    );
    start_host(&root, developer_settings(&root), None);
    eval(
        "astral.sender",
        "for step = 1, 300 do astral.bus.emit('step', step) end",
    );
    eventually("astral.receiver", "return #seen", "300");
    assert_eq!(
        eval(
            "astral.receiver",
            "for index, step in ipairs(seen) do if index != step then return index end end return 'in order'"
        ),
        "in order"
    );
    stop_host();
}

#[test]
fn databases_follow_the_same_rules_on_every_phone() {
    let _serial = serial();
    let root = support::work("database-rules");
    plugin(&root, "astral.database", "'storage'", "");
    start_host(&root, developer_settings(&root), None);
    assert_eq!(
        eval(
            "astral.database",
            "astral.db.exec('CREATE TABLE lists (id INTEGER PRIMARY KEY)') astral.db.exec('CREATE TABLE entries (list INTEGER REFERENCES lists(id) ON DELETE CASCADE)') astral.db.exec('INSERT INTO lists VALUES (1)') astral.db.exec('INSERT INTO entries VALUES (1)') astral.db.exec('DELETE FROM lists') return #astral.db.query('SELECT * FROM entries') .. ' ' .. astral.db.query('SELECT sqrt(16) AS root')[1].root"
        ),
        "0 4.0"
    );
    stop_host();
}

fn menu() -> Vec<Value> {
    arrange::items(arrange::MESSAGE_MENU)
}

fn hidden_labels() -> Vec<String> {
    menu()
        .iter()
        .filter(|item| item["place"] == "hidden")
        .filter_map(|item| item["label"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn a_menu_arrangement_survives_a_new_language() {
    let _serial = serial();
    let root = support::work("menu-language");
    plugin(
        &root,
        "astral.rows",
        "'ui.message_actions'",
        "for _, key in ipairs({ 'COPY', 'SAVE' }) do astral.ui.message_action(astral.i18n.t(key, { name = '' }), fn() end) end",
    );
    let strings = root.join("plugins/astral.rows/i18n");
    write(
        &strings.join("en-US.toml"),
        "COPY = 'Copy it'\nSAVE = 'Save {name}'\n",
    );
    write(
        &strings.join("de.toml"),
        "COPY = 'Kopieren'\nSAVE = '{name}speichern'\n",
    );
    let settings = developer_settings(&root);
    start_host_with_languages(&root, settings, &["en-US"]);
    let mut items = menu();
    items.reverse();
    items[0]["place"] = json!("hidden");
    arrange::set(arrange::MESSAGE_MENU, &items).expect("arranged");
    assert_eq!(hidden_labels(), ["Save "]);
    stop_host();

    start_host_with_languages(&root, settings, &["de"]);
    assert_eq!(hidden_labels(), ["speichern"]);
    let labels: Vec<Value> = menu().iter().map(|item| item["label"].clone()).collect();
    assert_eq!(labels, ["speichern", "Kopieren"]);
    stop_host();
}

#[test]
fn an_arrangement_saved_by_label_is_kept() {
    let _serial = serial();
    let root = support::work("menu-label");
    plugin(
        &root,
        "astral.rows",
        "'ui.message_actions'",
        "astral.ui.message_action(astral.i18n.t('COPY'), fn() end)",
    );
    write(
        &root.join("plugins/astral.rows/i18n/en-US.toml"),
        "COPY = 'Copy it'\n",
    );
    start_host(&root, developer_settings(&root), None);
    lua_host::store(
        "astral.arrange.places.message_menu",
        json!({ "astral.rows/Copy it": "hidden" }),
    );
    lua_host::store(
        "astral.arrange.message_menu",
        json!(["astral.rows/Copy it"]),
    );
    assert_eq!(hidden_labels(), ["Copy it"]);
    assert_eq!(arrange::order(arrange::MESSAGE_MENU), ["astral.rows/COPY"]);
    stop_host();
}

#[test]
fn endless_and_huge_queries_become_errors() {
    let _serial = serial();
    let root = support::work("query-limits");
    plugin(&root, "astral.database", "'storage'", "");
    start_host(&root, developer_settings(&root), None);

    let failure = |call: &str| {
        eval(
            "astral.database",
            &format!("return tostring(select(2, pcall(astral.db.{call})))"),
        )
    };

    let endless =
        "WITH RECURSIVE t(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM t) SELECT count(*) FROM t";

    for call in ["exec", "query"] {
        assert!(
            failure(&format!("{call}, '{endless}'")).contains("took longer than 2 seconds"),
            "{call}"
        );
    }

    assert!(failure("query, 'SELECT randomblob(1000000000)'").contains("too big"));
    assert!(
        failure("query, 'WITH RECURSIVE t(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM t LIMIT 9) SELECT randomblob(1000000) FROM t'")
            .contains("at most 8 MiB")
    );
    assert!(failure("query, 'SELECT ?', { 1, 2 }").contains("takes 1 parameters, not 2"));
    assert_eq!(
        eval(
            "astral.database",
            "return astral.db.query('SELECT ? + 1 AS sum', { 2 })[1].sum"
        ),
        "3"
    );
    stop_host();
}
