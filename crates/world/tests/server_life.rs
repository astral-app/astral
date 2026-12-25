use astral_world::{Act, VoiceState, World, ids};
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const SOL: &str = "1300000000020000103";
const CHAT: &str = "1580000000000001002";
const NOW: i64 = 1_797_310_000_000;
const HOUR: i64 = 3_600_000;
const DOT: &str = "data:image/png;base64,iVBORw0KGgo=";

fn owned() -> (World, String) {
    let mut world = World::lounge(ME, None, NOW);
    let guild = world.guild_of(CHAT).expect("a server");

    if let Some(found) = world.guilds.get_mut(&guild) {
        found.properties["owner_id"] = json!(ME);
    }

    world.take_events();
    (world, guild)
}

fn kinds(world: &mut World) -> Vec<String> {
    world
        .take_events()
        .iter()
        .map(|event| event["t"].as_str().unwrap_or_default().to_owned())
        .collect()
}

fn later(world: &mut World, now_ms: i64) {
    world.now_ms = now_ms;
    world.keep_promises();
}

fn ask(world: &mut World, method: &str, path: &str, body: &Value) -> Value {
    let answer = world.request(method, path, body);
    assert!(answer.status < 300, "{method} {path}: {}", answer.body);
    answer.body
}

#[test]
fn an_event_is_scheduled_joined_started_and_ended() {
    let (mut world, guild) = owned();
    let path = format!("/guilds/{guild}/scheduled-events");
    let mut body = json!({
        "name": "Game night", "entity_type": 3, "privacy_level": 2, "entity_metadata": { "location": "The park" },
        "scheduled_start_time": ids::timestamp(NOW - HOUR), "scheduled_end_time": ids::timestamp(NOW + 2 * HOUR),
    });
    assert_eq!(world.request("POST", &path, &body).status, 400);
    body["scheduled_start_time"] = json!(ids::timestamp(NOW + HOUR));
    let event = ask(&mut world, "POST", &path, &body);
    let id = event["id"].as_str().expect("an id").to_owned();
    assert_eq!(
        (event["user_count"].as_u64(), event["status"].as_u64()),
        (Some(1), Some(1))
    );
    world
        .act(
            SOL,
            &guild,
            CHAT,
            Act::Attend {
                event: id.clone(),
                leaves: false,
            },
        )
        .expect("interest");
    let goers = ask(
        &mut world,
        "GET",
        &format!("{path}/{id}/users"),
        &Value::Null,
    );
    assert_eq!(goers.as_array().map(Vec::len), Some(2));
    let seen = kinds(&mut world);
    assert!(seen.contains(&"GUILD_SCHEDULED_EVENT_CREATE".to_owned()));
    assert!(seen.contains(&"GUILD_AUDIT_LOG_ENTRY_CREATE".to_owned()));
    later(&mut world, NOW + HOUR + 1);
    assert_eq!(world.scheduled_events(&guild)[0]["status"], 2);
    later(&mut world, NOW + 2 * HOUR + 1);
    assert_eq!(world.scheduled_events(&guild), json!([]));
}

#[test]
fn a_webhook_posts_as_whoever_it_likes() {
    let (mut world, _) = owned();
    let webhook = ask(
        &mut world,
        "POST",
        &format!("/channels/{CHAT}/webhooks"),
        &json!({ "name": "News" }),
    );
    let place = format!(
        "/webhooks/{}/{}",
        webhook["id"].as_str().expect("an id"),
        webhook["token"].as_str().expect("a token")
    );
    let quiet = ask(&mut world, "POST", &place, &json!({ "content": "one" }));
    assert!(quiet.is_null());
    let said = ask(
        &mut world,
        "POST",
        &format!("{place}?wait=true"),
        &json!({ "content": "two", "username": "Weather" }),
    );
    assert_eq!(said["author"]["username"], "Weather");
    assert_eq!(said["webhook_id"], webhook["id"]);
    let message = format!("{place}/messages/{}", said["id"].as_str().expect("an id"));
    assert_eq!(
        ask(
            &mut world,
            "PATCH",
            &message,
            &json!({ "content": "three" })
        )["content"],
        "three"
    );
    ask(&mut world, "DELETE", &message, &Value::Null);
    let wrong = place.replace("studio-", "stolen-");
    assert_eq!(
        world
            .request("POST", &wrong, &json!({ "content": "x" }))
            .status,
        401
    );
    ask(&mut world, "DELETE", &place, &Value::Null);
    assert_eq!(world.request("GET", &place, &Value::Null).status, 404);
}

#[test]
fn an_invite_resolves_until_it_is_revoked() {
    let (mut world, guild) = owned();
    let invite = ask(
        &mut world,
        "POST",
        &format!("/channels/{CHAT}/invites"),
        &json!({ "max_age": 3600 }),
    );
    let path = format!("/invites/{}", invite["code"].as_str().expect("a code"));
    assert_eq!(
        ask(&mut world, "GET", &path, &Value::Null)["guild"]["id"],
        guild.as_str()
    );
    assert_eq!(
        world.request("GET", "/invites/nobody", &Value::Null).status,
        404
    );
    assert_eq!(
        ask(
            &mut world,
            "GET",
            &format!("/guilds/{guild}/invites"),
            &Value::Null
        )
        .as_array()
        .map(Vec::len),
        Some(1)
    );
    later(&mut world, NOW + HOUR + 1);
    assert_eq!(world.request("GET", &path, &Value::Null).status, 404);
}

#[test]
fn the_audit_log_tells_who_changed_what_and_why() {
    let (mut world, guild) = owned();
    world.reason = Some("tidying".to_owned());
    ask(
        &mut world,
        "PATCH",
        &format!("/channels/{CHAT}"),
        &json!({ "topic": "Only cats" }),
    );
    ask(
        &mut world,
        "PUT",
        &format!("/guilds/{guild}/bans/{SOL}"),
        &json!({}),
    );
    let log = ask(
        &mut world,
        "GET",
        &format!("/guilds/{guild}/audit-logs"),
        &Value::Null,
    );
    let entries = log["audit_log_entries"].as_array().expect("entries");
    assert_eq!(entries[0]["action_type"], 22);
    assert_eq!(entries[1]["action_type"], 11);
    assert_eq!(entries[1]["reason"], "tidying");
    assert!(entries[0]["reason"].is_null());
    assert_eq!(entries[1]["changes"][0]["key"], "topic");
    assert_eq!(entries[1]["changes"][0]["new_value"], "Only cats");
    let bans = ask(
        &mut world,
        "GET",
        &format!("/guilds/{guild}/audit-logs?action_type=22"),
        &Value::Null,
    );
    assert_eq!(bans["audit_log_entries"].as_array().map(Vec::len), Some(1));
}

#[test]
fn emoji_stickers_and_sounds_come_and_go() {
    let (mut world, guild) = owned();
    let path = format!("/guilds/{guild}/emojis");
    let held = world.guilds[&guild].emojis.len();
    assert_eq!(
        world
            .request("POST", &path, &json!({ "name": "no spaces", "image": DOT }))
            .status,
        400
    );
    let emoji = ask(
        &mut world,
        "POST",
        &path,
        &json!({ "name": "blob", "image": DOT }),
    );
    let id = emoji["id"].as_str().expect("an id").to_owned();
    assert_eq!(world.uploads[&id], DOT);
    assert!(kinds(&mut world).contains(&"GUILD_EMOJIS_UPDATE".to_owned()));
    ask(
        &mut world,
        "PATCH",
        &format!("{path}/{id}"),
        &json!({ "name": "blobby" }),
    );
    ask(&mut world, "DELETE", &format!("{path}/{id}"), &Value::Null);
    assert_eq!(world.guilds[&guild].emojis.len(), held);
    let sound = ask(
        &mut world,
        "POST",
        &format!("/guilds/{guild}/soundboard-sounds"),
        &json!({ "name": "honk", "sound": "data:audio/ogg;base64,T2dnUw==" }),
    );
    assert_eq!(sound["name"], "honk");
}

#[test]
fn listeners_ask_to_speak_on_a_stage() {
    let (mut world, guild) = owned();
    let stage = ask(
        &mut world,
        "POST",
        &format!("/guilds/{guild}/channels"),
        &json!({ "name": "talks", "type": 13 }),
    );
    let channel = stage["id"].as_str().expect("an id").to_owned();
    ask(
        &mut world,
        "POST",
        "/stage-instances",
        &json!({ "channel_id": channel, "topic": "Town hall" }),
    );
    let join = Act::Voice(VoiceState {
        voice: channel.clone(),
        ..VoiceState::default()
    });
    world.act(SOL, &guild, CHAT, join).expect("a listener");
    assert_eq!(world.voices[SOL]["suppress"], true);
    world
        .act(SOL, &guild, CHAT, Act::RaiseHand)
        .expect("a hand");
    assert!(world.voices[SOL]["request_to_speak_timestamp"].is_string());
    ask(
        &mut world,
        "PATCH",
        &format!("/guilds/{guild}/voice-states/{SOL}"),
        &json!({ "channel_id": channel, "suppress": false }),
    );
    assert_eq!(world.voices[SOL]["suppress"], false);
    world.take_events();
    world
        .act(
            SOL,
            &guild,
            CHAT,
            Act::Sound {
                sound: "2".to_owned(),
            },
        )
        .expect("an airhorn");
    assert_eq!(kinds(&mut world), ["VOICE_CHANNEL_EFFECT_SEND"]);
    ask(
        &mut world,
        "DELETE",
        &format!("/stage-instances/{channel}"),
        &Value::Null,
    );
}
