use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use astral_core::lua::host as lua_host;
use astral_core::lua::host::arrange;
use serde_json::{Value, json};

use super::support::{
    self, developer_settings, eval, on, recorded, recorder, start_host, start_host_with_languages,
    stop_host, write,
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

fn heard(method: &str) -> std::sync::Arc<Mutex<Vec<Value>>> {
    let calls = recorder();
    let record = calls.clone();
    on(method, move |arguments| {
        record.lock().unwrap().push(arguments[0].clone());
        json!(true)
    });

    calls
}

#[test]
fn stopping_an_addon_undoes_what_it_switched_on() {
    let _serial = serial();
    let root = support::work("switches");
    plugin(&root, "astral.first", "'audio', 'background'", "");
    plugin(&root, "astral.second", "'audio', 'background'", "");
    let awake = heard("keepAwake");
    let rates = heard("setAudioRate");
    let hidden = heard("privacyScreen");
    start_host(&root, developer_settings(&root), None);

    for (plugin, rate) in [("astral.first", 1.5), ("astral.second", 2.0)] {
        eval(
            plugin,
            &format!("astral.ui.keep_awake(true) astral.media.set_audio_rate({rate})"),
        );
    }

    eval("astral.second", "astral.ui.privacy_screen(true)");
    lua_host::set_enabled("astral.second", false);
    assert_eq!(recorded(&awake), [json!(true), json!(true)]);
    assert_eq!(recorded(&rates), [json!(1.5), json!(2.0), json!(1.5)]);
    assert_eq!(recorded(&hidden), [json!(true), json!(false)]);

    lua_host::set_enabled("astral.first", false);
    assert_eq!(recorded(&awake).last(), Some(&json!(false)));
    assert_eq!(recorded(&rates).last(), Some(&json!(1.0)));
    stop_host();
}

#[test]
fn addons_share_a_budget_on_discords_connection() {
    let _serial = serial();
    let root = support::work("gateway-budget");
    plugin(&root, "astral.eager", "'gateway.send'", "");
    let frames = heard("sendGateway");
    start_host(&root, developer_settings(&root), None);

    let send = |op: u8, times: u8| {
        eval(
            "astral.eager",
            &format!(
                "local sent = 0 for step = 1, {times} do if astral.gateway.send({op}, {{ step = step }}) then sent = sent + 1 end end return sent"
            ),
        )
    };

    assert_eq!(send(3, 100), "100");
    assert_eq!(recorded(&frames).len(), 20);
    assert_eq!(send(4, 100), "40");
    assert_eq!(recorded(&frames).len(), 60);
    stop_host();
}

fn command_ids() -> Vec<(String, String)> {
    let mut index = lua_host::http::HttpResponse {
        status: 200,
        headers: vec![("content-type".into(), "application/json".into())],
        body: b"{}".to_vec(),
    };

    let asked = request("GET", "/api/v9/guilds/1/application-command-index", "");
    lua_host::http::intercept_response(&asked, &mut index);
    let listed: Value = serde_json::from_slice(&index.body).expect("commands");

    listed["application_commands"]
        .as_array()
        .expect("commands")
        .iter()
        .filter(|command| command["name"] == "define")
        .map(|command| {
            (
                command["description"].as_str().unwrap().to_owned(),
                command["id"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn request(method: &str, path: &str, body: &str) -> lua_host::http::HttpRequest {
    lua_host::http::HttpRequest {
        method: method.into(),
        url: format!("https://discord.com{path}"),
        path: path.into(),
        headers: vec![("content-type".into(), "application/json".into())],
        body: body.as_bytes().to_vec(),
        ..Default::default()
    }
}

#[test]
fn the_picked_command_runs_when_two_addons_share_its_name() {
    let _serial = serial();
    let root = support::work("same-command");

    for identifier in ["astral.first", "astral.second"] {
        plugin(
            &root,
            identifier,
            "'commands'",
            &format!(
                "runs = 0 typed = 0 astral.commands.register({{ name = 'define', description = '{identifier}', options = {{ {{ name = 'word', type = 'string', autocomplete = fn() typed = typed + 1 return {{}} end }} }}, execute = fn() runs = runs + 1 end }})"
            ),
        );
    }

    start_host(&root, developer_settings(&root), None);
    let listed = command_ids();
    assert_eq!(listed.len(), 2);

    for (identifier, id) in &listed {
        for kind in [2, 4] {
            let payload = json!({
                "type": kind,
                "application_id": "1000000000000000001",
                "channel_id": "100000000000000002",
                "data": {
                    "id": id,
                    "name": "define",
                    "options": [{ "name": "word", "type": 3, "value": "a", "focused": true }],
                },
            });
            let mut request = request("POST", "/api/v9/interactions", &payload.to_string());
            assert!(
                lua_host::http::intercept_request(&mut request)
                    .response
                    .is_some()
            );
        }

        assert_eq!(eval(identifier, "return runs .. ' ' .. typed"), "1 1");
    }

    stop_host();
}

#[test]
fn notifications_carry_their_addon_in_every_name() {
    let _serial = serial();
    let root = support::work("notification-names");
    plugin(&root, "astral.notifier", "'ui.notifications'", "");
    let posted = recorder::<Value>();
    let record = posted.clone();
    on("notify", move |arguments| {
        record.lock().expect("record").push(arguments.clone());
        json!(true)
    });
    let dismissed = recorder::<Value>();
    let record = dismissed.clone();
    on("dismissNotifications", move |arguments| {
        record.lock().expect("record").push(arguments.clone());
        json!(true)
    });
    start_host(&root, developer_settings(&root), None);

    eval(
        "astral.notifier",
        "astral.ui.notify('a', 'b', { id = '7', group = 'chat', image = 'https://example.com/a.png' }) astral.ui.notify('a', 'b')",
    );
    let posted = recorded(&posted);
    assert_eq!(posted[0][0], "astral.notifier/7");
    assert_eq!(posted[0][6], "astral.notifier/chat");
    assert_eq!(posted[0][7], "https://example.com/a.png");
    assert!(
        posted[1][0]
            .as_str()
            .is_some_and(|name| name.starts_with("astral.notifier/"))
    );
    assert_eq!(posted[1][6], "");

    eval(
        "astral.notifier",
        "astral.ui.dismiss_notifications({ group = 'chat' }) astral.ui.dismiss_notifications()",
    );
    assert_eq!(
        recorded(&dismissed),
        [
            json!(["astral.notifier/", "", "astral.notifier/chat"]),
            json!(["astral.notifier/", "", ""]),
        ]
    );
    assert_eq!(
        eval(
            "astral.notifier",
            "return tostring(pcall(astral.ui.notify, 'a', 'b', { image = 'http://example.com/a.png' }))",
        ),
        "false"
    );
    stop_host();
}

#[test]
fn a_damaged_database_is_set_aside_and_the_addon_gets_a_new_one() {
    let _serial = serial();
    let root = support::work("database-damaged");
    plugin(&root, "astral.healthy", "'storage'", "");
    plugin(&root, "astral.damaged", "'storage'", "");
    start_host(&root, developer_settings(&root), None);
    let make = "astral.db.exec('CREATE TABLE IF NOT EXISTS notes (body TEXT)')";
    eval("astral.healthy", make);

    let healthy = walk(&root)
        .into_iter()
        .find(|path| path.ends_with("astral.healthy.sqlite"))
        .expect("the database");
    let damaged = healthy.with_file_name("astral.damaged.sqlite");
    std::fs::write(&damaged, [b'x'; 8192]).unwrap();

    let read = "return tostring(select(2, pcall(astral.db.query, 'SELECT * FROM notes')))";
    assert!(eval("astral.damaged", read).contains("set aside"));
    assert!(eval("astral.damaged", read).contains("no such table"));
    eval("astral.damaged", make);
    assert_eq!(
        eval(
            "astral.damaged",
            "return #astral.db.query('SELECT * FROM notes')"
        ),
        "0"
    );
    assert_eq!(
        std::fs::read(healthy.with_file_name("astral.damaged.sqlite.damaged")).unwrap(),
        [b'x'; 8192]
    );
    stop_host();
}

fn walk(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|entry| {
            let path = entry.path();
            if path.is_dir() {
                walk(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}
