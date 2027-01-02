use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use astral_core::app;
use astral_core::support::sqlite_api::{self as sqlite, Database};
use serde_json::{Value, json};

use crate::support::batch::{Batch, FIRST_AVATAR};

use crate::support::{
    AskingBridge, developer_settings, eval, on, start_host, stop_host, work, write,
};

const ACCOUNT: &str = "200000000000000001";
const ADDON: &str = "astral.names";
const ROWS: i64 = 40;
const MISSING: i64 = 17;
const PATIENCE: Duration = Duration::from_secs(20);

fn store_users(directory: &Path) {
    let account = directory.join("store").join(ACCOUNT);
    std::fs::create_dir_all(&account).expect("account");
    let database = Database::open(
        &account.join("cache.sqlite").to_string_lossy(),
        sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE,
    )
    .expect("store");
    assert!(database.execute("CREATE TABLE users (k TEXT PRIMARY KEY, v BLOB)"));

    for row in (0..ROWS).filter(|row| *row != MISSING) {
        let key = format!("{:0>20}", FIRST_AVATAR + row);
        let user = json!({ "username": format!("someone{row}"), "bot": row == 0 }).to_string();
        let mut statement = database.prepare(
            "INSERT INTO users (k, v) VALUES (?, ?)",
            &[key.as_bytes(), user.as_bytes()],
        );
        assert_eq!(statement.step(), sqlite::DONE);
    }
}

fn write_addon(root: &Path) {
    let folder = root.join("plugins").join("names");
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = '{ADDON}'\nname = 'Names'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['ui.patch', 'discord.users']\n"
        ),
    );
    write(
        &folder.join("main.lua"),
        "astral.state.drawn = {}\nastral.ui.patch({ source = 'https://cdn.discordapp.com/avatars/' }, fn(node)\n\tlocal id = tostring(node.key):match('%d+')\n\ttable.insert(astral.state.drawn, id)\n\treturn { opacity = astral.discord.user(id) and 1 or 0.5 }\nend)\n",
    );
}

fn take_drawn() -> Vec<String> {
    let drawn = eval(
        ADDON,
        "local drawn = table.concat(astral.state.drawn, ' ') astral.state.drawn = {} return drawn",
    );

    drawn.split_whitespace().map(str::to_owned).collect()
}

fn drawn_by_the_next_retry() -> Vec<String> {
    let begun = Instant::now();

    while begun.elapsed() < PATIENCE {
        app::pending_updates();
        let drawn = take_drawn();

        if !drawn.is_empty() {
            return drawn;
        }

        std::thread::sleep(Duration::from_millis(20));
    }

    Vec::new()
}

/// On a busy machine rows whose turn was skipped are drawn again in between, all at once.
fn a_retry_draws_only(row: &str) -> bool {
    loop {
        let drawn = drawn_by_the_next_retry();

        if drawn.is_empty() {
            return false;
        }

        if drawn == [row] {
            return true;
        }
    }
}

#[test]
fn a_missing_name_draws_only_its_own_rows_again() {
    let root = work("missing-names");
    let discord = root.join("discord");
    store_users(&discord);
    write_addon(&root);
    on("refreshDecorations", |_| {
        app::refresh_decorations();
        Value::Null
    });
    on("refreshParts", |_| {
        app::refresh_parts();
        Value::Null
    });
    app::host::set_bridge(Arc::new(AskingBridge::default()));
    start_host(&root, developer_settings(&root), Some(&discord));
    astral_core::discord::cache::set_current_user(ACCOUNT);
    app::install_decorators();
    app::pending_updates();
    take_drawn();

    app::rewrite(&Batch::chat(i32::try_from(ROWS).expect("rows")).0);
    let begun = Instant::now();
    let mut shown: BTreeSet<String> = take_drawn().into_iter().collect();

    while shown.len() < usize::try_from(ROWS).expect("rows") && begun.elapsed() < PATIENCE {
        shown.extend(drawn_by_the_next_retry());
    }

    assert_eq!(shown.len(), usize::try_from(ROWS).expect("rows"));

    let missing = (FIRST_AVATAR + MISSING).to_string();
    assert!(
        a_retry_draws_only(&missing),
        "every retry drew other rows too"
    );

    for (row, is_bot) in [(0, "true"), (1, "nil")] {
        let id = FIRST_AVATAR + row;
        assert_eq!(
            eval(
                ADDON,
                &format!("return tostring(astral.discord.user('{id}').bot)")
            ),
            is_bot
        );
    }

    stop_host();
}
