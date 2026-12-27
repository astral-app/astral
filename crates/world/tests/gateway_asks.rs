use astral_world::World;
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const JUNIPER: &str = "1300000000015000101";
const LOUNGE_VOICE: &str = "1580000000000001004";
const START_MS: i64 = 1_797_000_000_000;

fn lounge() -> World {
    let mut world = World::lounge(ME, None, START_MS);
    world.take_events();

    world
}

fn chunks(world: &mut World) -> Vec<Value> {
    world
        .take_events()
        .into_iter()
        .filter(|event| event["t"] == "GUILD_MEMBERS_CHUNK")
        .map(|event| event["d"].clone())
        .collect()
}

fn names(chunk: &Value) -> Vec<&str> {
    chunk["members"]
        .as_array()
        .expect("members")
        .iter()
        .filter_map(|member| member["user"]["id"].as_str())
        .collect()
}

#[test]
fn asked_members_come_in_a_chunk_with_the_same_nonce() {
    let mut world = lounge();
    let guild = world.guild_of(LOUNGE_VOICE).expect("a server");
    world.ask_members(&json!({
        "guild_id": guild, "user_ids": [JUNIPER, "1"], "presences": true, "nonce": "asked-1",
    }));
    let found = chunks(&mut world);
    assert_eq!(found.len(), 1);
    assert_eq!(names(&found[0]), [JUNIPER]);
    assert_eq!(found[0]["not_found"], json!(["1"]));
    assert_eq!(found[0]["nonce"], "asked-1");
    assert_eq!(
        (&found[0]["chunk_index"], &found[0]["chunk_count"]),
        (&json!(0), &json!(1))
    );
    assert!(found[0]["presences"].is_array());

    world.ask_members(&json!({ "guild_id": [guild], "query": "jUnI", "limit": 10 }));
    let found = chunks(&mut world);
    assert_eq!(names(&found[0]), [JUNIPER]);
    assert!(found[0].get("presences").is_none() && found[0].get("nonce").is_none());

    world.ask_members(&json!({ "guild_id": "1", "query": "", "limit": 10 }));
    assert!(chunks(&mut world).is_empty());
}

#[test]
fn only_moderators_may_list_everyone() {
    let mut world = lounge();
    let guild = world.guild_of(LOUNGE_VOICE).expect("a server");
    let everyone = json!({ "guild_id": guild, "query": "", "limit": 0 });
    world.ask_members(&everyone);
    let mine = chunks(&mut world);
    let owned = world.guilds[&guild].properties["owner_id"] == ME;
    assert_eq!(mine.len(), usize::from(owned));

    world.me = JUNIPER.to_owned();
    world.ask_members(&everyone);
    assert!(chunks(&mut world).is_empty());
}

#[test]
fn voice_channels_that_are_unknown_or_full_stay_closed() {
    let mut world = lounge();
    let guild = world.guild_of(LOUNGE_VOICE).expect("a server");
    let sit = json!({ "guild_id": guild, "channel_id": LOUNGE_VOICE, "self_mute": true });
    assert!(!world.ask_voice(&json!({ "guild_id": guild, "channel_id": "1" })));
    assert!(!world.ask_voice(&json!({ "guild_id": "1", "channel_id": LOUNGE_VOICE })));

    assert!(world.ask_voice(&sit));
    assert_eq!(world.voices[ME]["self_mute"], true);
    assert!(world.ask_voice(&json!({ "guild_id": guild, "channel_id": null })));
    assert!(!world.voices.contains_key(ME));

    world.channels.get_mut(LOUNGE_VOICE).expect("a channel")["user_limit"] = json!(1);
    world.me = JUNIPER.to_owned();
    assert!(world.ask_voice(&sit));
    world.me = "1300000000020000103".to_owned();
    assert!(!world.ask_voice(&sit));
}

#[test]
fn leaving_voice_without_being_in_it_says_nothing() {
    let mut world = lounge();
    world.ask_voice(&json!({ "guild_id": null, "channel_id": null, "self_mute": true }));
    assert!(world.take_events().is_empty());
}

#[test]
fn a_new_message_has_no_reactions_field() {
    let mut world = lounge();
    let message = world.compose("1580000000000001002", JUNIPER, "hello");
    world.post(message);
    let events = world.take_events();
    let created = events
        .iter()
        .find(|event| event["t"] == "MESSAGE_CREATE")
        .expect("the message");
    assert!(created["d"].get("reactions").is_none());
}
