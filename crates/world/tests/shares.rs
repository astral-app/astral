use std::path::PathBuf;

use astral_mirror::SERVER_ID;
use astral_world::{Act, Crowd, Pace, Part, World};
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const SOL: &str = "1300000000020000103";
const CHAT: &str = "1580000000000001002";
const NOW: i64 = 1_797_310_000_000;
const VOICE_MESSAGE: u64 = 8192;
const TICK_MS: i64 = 500;
const PLAYED_MS: i64 = 20 * 60_000;

fn lounge() -> World {
    let mut world = World::lounge(ME, None, NOW);
    world.standard_stickers = vec![json!({ "id": "7", "name": "Wave", "format_type": 3 })];
    world.take_events();

    world
}

fn share(world: &mut World, part: Part, content: &str) -> Value {
    let act = Act::Share {
        part,
        content: content.to_owned(),
        reply: String::new(),
    };

    world.act(SOL, SERVER_ID, CHAT, act).expect("it was sent")
}

#[test]
fn every_part_reaches_the_chat_as_discord_sends_it() {
    let mut world = lounge();
    share(&mut world, Part::Picture, "look at this");

    for (part, field, expected) in [
        (
            Part::Picture,
            "/attachments/0/content_type",
            json!("image/jpeg"),
        ),
        (
            Part::Video,
            "/attachments/0/content_type",
            json!("video/mp4"),
        ),
        (
            Part::File,
            "/attachments/0/filename",
            json!("studio-notes.zip"),
        ),
        (Part::Voice, "/flags", json!(VOICE_MESSAGE)),
        (Part::Voice, "/attachments/0/duration_secs", json!(3.0)),
        (Part::Sticker, "/sticker_items/0/name", json!("Wave")),
        (Part::Poll, "/poll/answers/2/answer_id", json!(3)),
        (Part::Link, "/content", json!("https://astral.llc/")),
        (Part::Forward, "/message_reference/type", json!(1)),
        (Part::Joined, "/type", json!(7)),
        (Part::Boosted, "/type", json!(8)),
        (Part::Pinned, "/type", json!(6)),
    ] {
        let sent = share(&mut world, part, "");
        assert_eq!(sent.pointer(field), Some(&expected), "{part:?}: {sent}");
        assert_eq!(sent["author"]["id"], SOL, "{part:?}");
    }

    assert_eq!(world.unsimulated, Vec::<String>::new());
}

#[test]
fn a_link_gets_its_preview_a_moment_after_it_is_sent() {
    let mut world = lounge();
    share(&mut world, Part::Link, "read this");
    world.now_ms += 1000;
    world.keep_promises();
    let events = world.take_events();
    let kinds: Vec<&Value> = events.iter().map(|event| &event["t"]).collect();

    assert_eq!(kinds, ["MESSAGE_CREATE", "MESSAGE_UPDATE"]);
    assert_eq!(events[1]["d"]["embeds"][0]["title"], "astral");
    assert_eq!(events[0]["d"]["content"], "read this https://astral.llc/");
    assert_eq!(events[0]["d"]["embeds"], json!([]));
    assert_eq!(events[1]["d"]["edited_timestamp"], Value::Null);
}

#[test]
fn words_come_along_where_discord_allows_them() {
    let mut world = lounge();

    assert_eq!(share(&mut world, Part::Picture, "hey")["content"], "hey");
    assert_eq!(share(&mut world, Part::Voice, "hey")["content"], "");
    let poll = share(&mut world, Part::Poll, "Tea?");
    assert_eq!(poll["poll"]["question"]["text"], "Tea?");
    assert_eq!(poll["content"], "");
}

#[test]
fn the_sample_files_are_as_large_as_the_messages_say() {
    let mut world = lounge();

    for part in [Part::Picture, Part::Video, Part::Voice, Part::File] {
        let sent = share(&mut world, part, "");
        let file = &sent["attachments"][0];
        let name = file["filename"].as_str().expect("a name");
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/web/public/samples")
            .join(name);
        let size = std::fs::metadata(path).expect("a sample").len();

        assert_eq!(file["size"], size, "{name}");
    }
}

#[test]
fn chatting_members_send_more_than_text() {
    let mut world = lounge();
    let mut crowd = Crowd::new(3, Pace::Busy, false);
    let mut shared = Vec::new();

    while world.now_ms < NOW + PLAYED_MS {
        world.now_ms += TICK_MS;

        while let Some(deed) = crowd.due(&world, CHAT) {
            let outcome = world.act(&deed.user, &deed.guild, &deed.channel, deed.act.clone());
            crowd.did(world.now_ms, &deed, &outcome);

            if let Act::Share { part, .. } = deed.act {
                assert!(outcome.is_ok(), "{part:?}: {outcome:?}");

                if !shared.contains(&part) {
                    shared.push(part);
                }
            }
        }

        for event in world.take_events() {
            crowd.heard(&world, &event);
        }
    }

    assert!(shared.len() >= 4, "{shared:?}");
}

#[test]
fn several_pictures_and_a_spoiler_can_be_shared() {
    let mut world = lounge();
    let album = share(&mut world, Part::Album, "");
    let spoiler = share(&mut world, Part::Spoiler, "");

    assert_eq!(album["attachments"].as_array().map(Vec::len), Some(4));
    assert_ne!(album["attachments"][0]["id"], album["attachments"][1]["id"]);
    assert_eq!(album["attachments"][0]["is_spoiler"], Value::Null);
    assert_eq!(spoiler["attachments"][0]["is_spoiler"], json!(true));
}
