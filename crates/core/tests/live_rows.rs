use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use astral_core::lua::enums::LiveSource;
use astral_core::lua::host::live_steps::{Change, Rows, read_event, read_stored};
use astral_core::lua::host::{events, times_locked};
use astral_core::support::sqlite_api::{self as sqlite, Database};
use serde_json::{Value, json};

use super::support::{self, developer_settings, eval, start_host, stop_host, write};

const PLUGIN: &str = "astral.follower";
const ME: &str = "100000000000000001";
const OTHER: &str = "100000000000000002";
const ATTEMPTS: usize = 300;
const POLL: Duration = Duration::from_millis(10);
const ROUNDS: u64 = 200;
const PEOPLE: u64 = 12;
const EVENTS: usize = 60;
const FRIEND: u64 = 300_000_000_000_000_001;

static ONE_HOST: Mutex<()> = Mutex::new(());

const MAIN: &str = r#"
told = {}
rows = astral.live({
	from = "relationships",
	remember = "friends",
	where = |row| -> row.type == "friend",
	on_change = fn(change)
		for _, row in ipairs(change.removed) do
			told[#told + 1] = "-" .. row.user.username .. (change.away and " away" or "")
		end
		for _, row in ipairs(change.added) do
			told[#told + 1] = "+" .. row.user.username .. (change.fresh and " fresh" or "")
		end
	end,
})
fn heard()
	local said = table.concat(told, ",")
	told = {}
	return said
end
"#;

fn event(kind: &str, data: &Value) -> String {
    json!({ "op": 0, "s": 1, "t": kind, "d": data }).to_string()
}

fn friend(id: u64, kind: u8) -> Value {
    json!({ "id": id.to_string(), "type": kind, "user": { "id": id.to_string(), "username": format!("user{id}") } })
}

fn ready(account: &str, relationships: &[Value]) -> String {
    event(
        "READY",
        &json!({
            "user": { "id": account, "username": "me" }, "users": [],
            "relationships": relationships, "guilds": [], "private_channels": [],
        }),
    )
}

fn apply(rows: &mut Rows, source: LiveSource, message: &str) -> Vec<Change> {
    let kind: Value = serde_json::from_str(message).expect("an event");
    let kind = kind["t"].as_str().expect("a kind");

    read_event(kind, message.as_bytes(), &|_| None)
        .into_iter()
        .filter(|(of, _)| *of == source)
        .map(|(_, step)| rows.apply(step, &mut |_| true))
        .collect()
}

fn ids(rows: &[Value]) -> Vec<&str> {
    rows.iter().filter_map(|row| row["id"].as_str()).collect()
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;

        self.0 % sides
    }
}

#[test]
fn events_in_any_order_end_in_the_rows_of_a_fresh_list() {
    for seed in 1..=ROUNDS {
        let mut dice = Dice(seed * 7919);
        let mut truth = BTreeMap::new();
        let mut lanes: BTreeMap<u64, Vec<String>> = BTreeMap::new();

        for _ in 0..EVENTS {
            let id = 1 + dice.roll(PEOPLE);
            let lane = lanes.entry(id).or_default();

            if truth.contains_key(&id) && dice.roll(3) == 0 {
                truth.remove(&id);
                lane.push(event("RELATIONSHIP_REMOVE", &friend(id, 1)));
            } else {
                let kind = 1 + u8::try_from(dice.roll(4)).expect("a kind");
                truth.insert(id, friend(id, kind));
                lane.push(event("RELATIONSHIP_ADD", &friend(id, kind)));
            }
        }

        let mut rows = Rows::new(ME, None);
        apply(&mut rows, LiveSource::Relationships, &ready(ME, &[]));

        while !lanes.is_empty() {
            let place = usize::try_from(dice.roll(lanes.len() as u64)).expect("a place");
            let id = *lanes.keys().nth(place).expect("a lane");
            let lane = lanes.get_mut(&id).expect("a lane");
            apply(&mut rows, LiveSource::Relationships, &lane.remove(0));

            if lane.is_empty() {
                lanes.remove(&id);
            }
        }

        let listed: Vec<Value> = truth.into_values().collect();
        let list = ready(ME, &listed);
        let mut fresh = Rows::new(ME, None);
        apply(&mut fresh, LiveSource::Relationships, &list);
        assert_eq!(rows.all(), fresh.all(), "seed {seed}");
        assert!(
            apply(&mut rows, LiveSource::Relationships, &list)
                .iter()
                .all(Change::is_empty),
            "a list of what is known changes nothing, seed {seed}"
        );
    }
}

#[test]
fn a_private_channel_is_only_gone_once_the_list_is_complete() {
    let channel = |id: &str| json!({ "id": id, "type": 3, "name": id, "recipient_ids": ["7"] });

    let list = |channels: Value| {
        event(
            "READY",
            &json!({ "user": { "id": ME }, "private_channels": channels }),
        )
    };

    let rest = |channels: Value| {
        event(
            "READY_SUPPLEMENTAL",
            &json!({ "lazy_private_channels": channels }),
        )
    };

    let mut rows = Rows::new(ME, None);
    let source = LiveSource::PrivateChannels;
    apply(
        &mut rows,
        source,
        &list(json!([channel("1"), channel("2"), channel("3")])),
    );
    apply(&mut rows, source, &rest(json!([])));
    assert_eq!(rows.count(), 3);

    let first = apply(&mut rows, source, &list(json!([channel("1")])));
    assert!(first.iter().all(Change::is_empty), "two may still come");
    apply(&mut rows, source, &event("CHANNEL_CREATE", &channel("4")));
    let last = apply(&mut rows, source, &rest(json!([channel("2")])));
    assert_eq!(ids(&last[0].removed), ["3"]);
    assert!(last[0].away);
    assert_eq!(ids(&rows.all()), ["1", "2", "4"]);

    apply(
        &mut rows,
        source,
        &event(
            "CHANNEL_RECIPIENT_ADD",
            &json!({ "channel_id": "1", "user": { "id": "8" } }),
        ),
    );
    assert_eq!(
        rows.row("1").expect("a row")["recipient_ids"],
        json!(["7", "8"])
    );
    let unlisted = json!({ "id": "5", "type": 3 });
    let joined = json!({ "channel_id": "5", "user": { "id": "8" } });
    apply(&mut rows, source, &event("CHANNEL_UPDATE", &unlisted));
    apply(&mut rows, source, &event("CHANNEL_RECIPIENT_ADD", &joined));
    assert_eq!(rows.row("5").expect("a row")["recipient_ids"], json!(["8"]));
    let left = apply(
        &mut rows,
        source,
        &event(
            "CHANNEL_RECIPIENT_REMOVE",
            &json!({ "channel_id": "1", "user": { "id": ME } }),
        ),
    );
    assert_eq!(ids(&left[0].removed), ["1"]);
    let server = event(
        "CHANNEL_CREATE",
        &json!({ "id": "9", "type": 0, "guild_id": "5" }),
    );
    assert!(
        apply(&mut rows, source, &server).is_empty(),
        "a server's channel is no row"
    );
}

fn from_store(rows: &mut Rows, source: LiveSource, records: &[Value]) -> Change {
    let stored = records
        .iter()
        .filter_map(|record| read_stored(source, record, &|_| None))
        .collect();

    rows.fill(stored, &mut |_| true)
}

#[test]
fn a_list_that_only_writes_what_is_unset_differently_changes_nothing() {
    let id = FRIEND.to_string();
    let mut people = Rows::new(ME, None);
    from_store(
        &mut people,
        LiveSource::Relationships,
        &[json!({ "id": id, "type": 1, "user": { "id": id, "username": "ada" } })],
    );
    let list = ready(
        ME,
        &[
            json!({ "id": id, "type": 1, "nickname": "", "user_ignored": false, "user": { "id": id, "username": "ada", "bot": false, "avatar": null } }),
        ],
    );
    let listed = apply(&mut people, LiveSource::Relationships, &list).remove(0);
    assert_eq!(listed.changed, Vec::<Value>::new());
    assert_eq!(people.all()[0]["user_ignored"], false);

    let mut chats = Rows::new(ME, None);
    let chat = json!({ "id": "7", "type": 1, "recipient_ids": [id] });
    apply(
        &mut chats,
        LiveSource::PrivateChannels,
        &event("CHANNEL_CREATE", &chat),
    );
    let stored = from_store(
        &mut chats,
        LiveSource::PrivateChannels,
        &[json!({ "id": "7", "type": 1, "recipient_ids": [] })],
    );
    assert_eq!(stored.changed, Vec::<Value>::new());
    assert_eq!(chats.all()[0]["recipient_ids"], json!([id]));
}

#[test]
fn a_known_bot_stays_one_and_an_avatar_can_go() {
    let id = FRIEND.to_string();
    let row = |user: Value| json!({ "id": id, "type": 1, "user": user });
    let mut rows = Rows::new(ME, None);
    let first = row(json!({ "id": id, "username": "helper", "bot": true, "avatar": "a" }));
    apply(&mut rows, LiveSource::Relationships, &ready(ME, &[first]));
    from_store(
        &mut rows,
        LiveSource::Relationships,
        &[row(
            json!({ "id": id, "username": "helper", "avatar": null }),
        )],
    );

    assert_eq!(rows.all()[0]["user"]["bot"], true);
    assert_eq!(rows.all()[0]["user"].get("avatar"), None);
}

#[test]
fn a_server_only_the_store_still_has_is_never_reported_as_left() {
    let servers = |ids: &[&str]| {
        let guilds: Vec<Value> = ids
            .iter()
            .map(|id| json!({ "id": id, "properties": { "name": format!("s{id}") } }))
            .collect();
        event(
            "READY",
            &json!({ "user": { "id": ME }, "users": [], "relationships": [], "guilds": guilds, "private_channels": [] }),
        )
    };
    let stored = [
        json!({ "id": "1", "name": "s1" }),
        json!({ "id": "2", "name": "s2" }),
    ];

    let mut first = Rows::new(ME, None).as_news(true);
    let told = from_store(&mut first, LiveSource::Servers, &stored);
    assert!(told.fresh);
    assert_eq!(ids(&told.added), ["1", "2"]);

    let mut next = Rows::new(ME, Some(&first.to_remember())).as_news(true);
    let listed = apply(&mut next, LiveSource::Servers, &servers(&["1"])).remove(0);
    assert_eq!(ids(&next.all()), ["1"]);
    assert!(listed.is_corrected && listed.removed.is_empty() && listed.changed.is_empty());

    let again = from_store(&mut next, LiveSource::Servers, &stored);
    assert!(again.is_corrected && again.added.is_empty());
    assert_eq!(next.count(), 2);

    let mut last = Rows::new(ME, Some(&next.to_remember())).as_news(true);
    assert_eq!(ids(&last.all()), ["1"]);
    let joined = apply(&mut last, LiveSource::Servers, &servers(&["1", "2"])).remove(0);
    assert_eq!(ids(&joined.added), ["2"]);
    let left = apply(&mut last, LiveSource::Servers, &servers(&["2"])).remove(0);
    assert_eq!(ids(&left.removed), ["1"]);
}

#[test]
fn the_server_discord_opens_in_is_not_reported_as_left() {
    const FOLLOWS_SERVERS: &str = r#"
told = {}
astral.live({ from = "servers", remember = "servers", on_change = fn(change)
	for _, row in ipairs(change.removed) do
		told[#told + 1] = "-" .. row.id .. (change.away and " away" or "")
	end
	for _, row in ipairs(change.added) do
		told[#told + 1] = "+" .. row.id
	end
end })
fn heard()
	local said = table.concat(told, ",")
	told = {}
	return said
end
"#;
    let first = |id: &str| event("INITIAL_GUILD", &json!({ "id": id, "members": [] }));
    let list = |ids: &[&str]| {
        let guilds: Vec<Value> = ids.iter().map(|id| json!({ "id": id })).collect();
        event(
            "READY",
            &json!({ "user": { "id": ME }, "users": [], "guilds": guilds }),
        )
    };
    let root = support::work("first-server");
    let turn = start(&root, FOLLOWS_SERVERS, None);
    hear(&first("2"));
    hear(&list(&["1", "3"]));
    told("+1,+3,+2");
    stop_host();
    drop(turn);

    let turn = start(&root, FOLLOWS_SERVERS, None);
    hear(&first("1"));
    hear(&list(&["2", "3", "4"]));
    told("+4");
    hear(&first("3"));
    hear(&list(&["1", "4"]));
    told("-2 away");
    hear(&list(&["1", "4"]));
    told("-3 away");
    stop_host();
    drop(turn);
}

#[test]
fn an_outage_keeps_the_server_and_its_name() {
    let mut rows = Rows::new(ME, None);
    let source = LiveSource::Servers;
    let list = event(
        "READY",
        &json!({ "user": { "id": ME }, "guilds": [
            { "id": "1", "properties": { "name": "One", "icon": "a" }, "channels": [{ "id": "11", "name": "chat" }] },
            { "id": "2", "properties": { "name": "Two", "icon": null } },
        ] }),
    );
    apply(&mut rows, source, &list);
    assert_eq!(
        rows.all(),
        [
            json!({ "id": "1", "name": "One", "icon": "a" }),
            json!({ "id": "2", "name": "Two" })
        ]
    );

    let outage = json!({ "id": "1", "unavailable": true });
    let quiet = apply(&mut rows, source, &event("GUILD_DELETE", &outage));
    assert!(quiet.iter().all(Change::is_empty));
    let again = event(
        "READY",
        &json!({ "user": { "id": ME }, "guilds": [outage, { "id": "2", "properties": null }] }),
    );
    assert!(
        apply(&mut rows, source, &again)
            .iter()
            .all(Change::is_empty)
    );

    let changed = apply(
        &mut rows,
        source,
        &event(
            "GUILD_UPDATE",
            &json!({ "id": "1", "name": "Uno", "icon": null }),
        ),
    );
    assert_eq!(changed[0].changed, [json!({ "id": "1", "name": "Uno" })]);
    let gone = apply(
        &mut rows,
        source,
        &event("GUILD_DELETE", &json!({ "id": "1" })),
    );
    assert_eq!(gone[0].removed, [json!({ "id": "1", "name": "Uno" })]);
}

fn start(root: &Path, main: &str, discord: Option<&Path>) -> MutexGuard<'static, ()> {
    let turn = ONE_HOST.lock().unwrap_or_else(PoisonError::into_inner);
    let folder = root.join("plugins").join(PLUGIN);
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = '{PLUGIN}'\nname = 'Follower'\nversion = '1.0'\nmin_api_version = '0.39.0'\nmain = 'main.lua'\npermissions = ['discord.relationships', 'discord.guilds', 'storage']\n"
        ),
    );
    write(&folder.join("main.lua"), main);
    start_host(root, developer_settings(root), discord);
    assert!(events::needs_gateway_events());

    turn
}

fn hear(message: &str) {
    events::process_gateway_message(message.as_bytes());
}

fn told(wanted: &str) {
    let mut said = String::new();

    for _ in 0..ATTEMPTS {
        said += &eval(PLUGIN, "return heard()");

        if said == wanted {
            return;
        }

        std::thread::sleep(POLL);
    }

    panic!("heard '{said}' instead of '{wanted}'");
}

#[test]
fn changes_made_while_discord_was_closed_arrive_at_the_next_start() {
    let root = support::work("live-rows");
    let turn = start(&root, MAIN, None);
    hear(&ready(ME, &[friend(1, 1), friend(2, 1), friend(3, 2)]));
    told("+user1 fresh,+user2 fresh");
    hear(&event("RELATIONSHIP_ADD", &friend(4, 3)));
    hear(&event(
        "RELATIONSHIP_UPDATE",
        &json!({ "id": "4", "type": 1 }),
    ));
    told("+user4");
    hear(&event(
        "RELATIONSHIP_REMOVE",
        &json!({ "id": "4", "type": 1 }),
    ));
    told("-user4");
    assert_eq!(
        eval(
            PLUGIN,
            "return tostring(rows:count()) .. rows:get('1').user.username"
        ),
        "2user1"
    );
    stop_host();
    drop(turn);

    let turn = start(&root, MAIN, None);
    hear(&ready(ME, &[friend(2, 1), friend(5, 1)]));
    told("-user1 away,+user5");

    hear(&ready(OTHER, &[friend(8, 1)]));
    told("+user8 fresh");
    hear(&ready(ME, &[friend(5, 1)]));
    told("-user2 away");
    eval(PLUGIN, "rows:remove()");
    hear(&event("RELATIONSHIP_REMOVE", &friend(5, 1)));
    assert_eq!(
        eval(PLUGIN, "return tostring(rows:count()) .. heard()"),
        "0"
    );
    stop_host();
    drop(turn);
}

fn stored_discord(root: &Path) -> std::path::PathBuf {
    let discord = root.join("discord");
    let account = discord.join("store").join(ME);
    std::fs::create_dir_all(&account).expect("an account folder");
    let database = Database::open(
        &account.join("cache.sqlite").to_string_lossy(),
        sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE,
    )
    .expect("a store");

    for table in ["relationships", "users", "channels", "guilds"] {
        assert!(database.execute(&format!(
            "CREATE TABLE {table} (k TEXT PRIMARY KEY, v BLOB)"
        )));
    }

    let key = format!("{FRIEND:0>20}");
    let record = friend(FRIEND, 1).to_string();
    let mut statement = database.prepare(
        "INSERT INTO relationships (k, v) VALUES (?, ?)",
        &[key.as_bytes(), record.as_bytes()],
    );
    assert_eq!(statement.step(), sqlite::DONE);

    discord
}

#[test]
fn rows_nobody_remembers_come_from_the_store_until_discord_lists_them() {
    let root = support::work("live-rows-store");
    let discord = stored_discord(&root);
    let main = MAIN.replace("\tremember = \"friends\",\n", "");
    let turn = start(&root, &main, Some(&discord));
    told(&format!("+user{FRIEND} fresh"));
    hear(&ready(ME, &[friend(5, 1)]));
    told(&format!("-user{FRIEND} away,+user5"));
    assert_eq!(eval(PLUGIN, "return tostring(rows:count())"), "1");
    stop_host();
    drop(turn);
}

#[test]
fn other_addons_get_a_turn_between_two_live_lists() {
    const TWO: &str = "told = {}\nlocal fn follow(name) return astral.live({ from = 'relationships', on_change = fn() table.insert(told, name) end }) end\nfirst = follow('a')\nsecond = follow('b')\nfn heard() if #told < 2 then return '' end local said = table.concat(told, ',') told = {} return said end\n";
    let root = support::work("live-turns");
    let turn = start(&root, TWO, None);
    hear(&ready(ME, &[friend(1, 1)]));
    told("a,b");
    let before = times_locked();
    hear(&event("RELATIONSHIP_ADD", &friend(2, 1)));
    told("a,b");
    assert!(times_locked() >= before + 4);
    stop_host();
    drop(turn);
}
