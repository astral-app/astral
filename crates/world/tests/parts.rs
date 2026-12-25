use astral_world::{Response, Scene, World, ids};
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const SOL: &str = "1300000000020000103";
const CHAT: &str = "1580000000000001002";
const NOW: i64 = 1_797_310_000_000;
const HOUR_MS: i64 = 3_600_000;
const VOICE_MESSAGE: u64 = 8192;

fn lounge() -> World {
    World::lounge(ME, None, NOW)
}

fn ask(world: &mut World, method: &str, path: &str, body: &Value) -> Response {
    world.request(method, &format!("/channels/{CHAT}/{path}"), body)
}

fn send(world: &mut World, body: &Value) -> Response {
    ask(world, "POST", "messages", body)
}

fn delivered(world: &mut World, kind: &str) -> Value {
    world
        .take_events()
        .into_iter()
        .rfind(|event| event["t"] == kind)
        .map(|event| event["d"].clone())
        .unwrap_or_default()
}

fn code(reply: &Response) -> (u16, u64) {
    (
        reply.status,
        reply.body["code"].as_u64().unwrap_or_default(),
    )
}

#[test]
fn a_poll_arrives_with_its_question_answers_and_end() {
    let mut world = lounge();
    let poll = json!({
        "question": { "text": "Lunch?" },
        "answers": [{ "poll_media": { "text": "Soup" } }, { "poll_media": { "text": "Salad" } }],
        "allow_multiselect": true, "duration": 4,
    });
    let sent = send(&mut world, &json!({ "content": "", "poll": poll }));
    let received = delivered(&mut world, "MESSAGE_CREATE");

    assert_eq!(sent.status, 200);
    assert_eq!(sent.body["poll"], received["poll"]);
    assert_eq!(received["poll"]["question"]["text"], "Lunch?");
    assert_eq!(received["poll"]["answers"][1]["answer_id"], 2);
    assert_eq!(
        received["poll"]["answers"][1]["poll_media"]["text"],
        "Salad"
    );
    assert_eq!(received["poll"]["allow_multiselect"], true);
    assert_eq!(
        received["poll"]["expiry"],
        ids::timestamp(NOW + 4 * HOUR_MS)
    );

    let empty = json!({ "poll": { "question": { "text": "Lunch?" }, "answers": [] } });
    assert_eq!(code(&send(&mut world, &empty)), (400, 50035));
}

#[test]
fn only_bots_send_embeds_and_components() {
    let mut world = lounge();
    let card = json!({ "embeds": [{ "title": "Card" }] });
    let row = json!([{ "type": 1, "components": [] }]);
    assert_eq!(code(&send(&mut world, &card)), (400, 50006));

    let both = json!({ "content": "hi", "embeds": [{ "title": "Card" }], "components": row });
    let sent = send(&mut world, &both).body;
    assert_eq!(
        (&sent["embeds"], &sent["components"]),
        (&json!([]), &json!([]))
    );

    world.users.get_mut(ME).expect("me")["bot"] = json!(true);
    assert_eq!(send(&mut world, &card).body["embeds"][0]["title"], "Card");
    assert_eq!(send(&mut world, &both).body["components"], row);
}

#[test]
fn a_voice_message_keeps_its_length_and_waveform() {
    let mut world = lounge();
    let recording = json!({
        "id": "0", "filename": "voice-message.ogg", "uploaded_filename": "studio/0/voice-message.ogg",
        "content_type": "audio/ogg", "duration_secs": 3.5, "waveform": "AAAA",
    });
    let voice = json!({ "flags": VOICE_MESSAGE, "attachments": [recording] });
    let sent = send(&mut world, &voice).body;
    let stored = &delivered(&mut world, "MESSAGE_CREATE")["attachments"][0];

    assert_eq!(stored["duration_secs"], 3.5);
    assert_eq!(stored["waveform"], "AAAA");

    let edit = format!("messages/{}", sent["id"].as_str().expect("an id"));
    let changed = ask(&mut world, "PATCH", &edit, &json!({ "content": "words" }));
    assert_eq!(code(&changed), (400, 50162));
}

#[test]
fn a_voice_message_needs_one_recording_with_its_length_and_no_text() {
    let mut world = lounge();
    let plain = json!({ "id": "0", "filename": "a.ogg" });

    for (body, refused) in [
        (json!({ "content": "hi", "attachments": [plain] }), 50159),
        (json!({ "attachments": [plain, plain] }), 50160),
        (json!({ "attachments": [plain] }), 50161),
    ] {
        let mut body = body;
        body["flags"] = json!(VOICE_MESSAGE);
        assert_eq!(code(&send(&mut world, &body)), (400, refused));
    }
}

#[test]
fn an_edit_mentions_whom_the_new_text_names() {
    let mut world = lounge();
    Scene::Moderator.set(&mut world);
    let sent = send(&mut world, &json!({ "content": "hi" })).body;
    let path = format!("messages/{}", sent["id"].as_str().expect("an id"));
    let named = json!({ "content": format!("hi <@{SOL}> and @everyone") });
    ask(&mut world, "PATCH", &path, &named);
    let edited = delivered(&mut world, "MESSAGE_UPDATE");

    assert_eq!(edited["mentions"][0]["id"], SOL);
    assert_eq!(edited["mention_everyone"], true);

    ask(&mut world, "PATCH", &path, &json!({ "content": "hi" }));
    let edited = delivered(&mut world, "MESSAGE_UPDATE");

    assert_eq!(edited["mentions"], json!([]));
    assert_eq!(edited["mention_everyone"], false);
}

#[test]
fn an_edited_reply_still_mentions_whom_it_answers() {
    let mut world = lounge();
    let theirs = world.compose(CHAT, SOL, "hello");
    let theirs = world.post(theirs);
    let reply = json!({ "content": "hey", "message_reference": { "message_id": theirs["id"] } });
    let sent = send(&mut world, &reply).body;
    let path = format!("messages/{}", sent["id"].as_str().expect("an id"));
    let edited = ask(&mut world, "PATCH", &path, &json!({ "content": "hey you" })).body;

    assert_eq!(edited["mentions"][0]["id"], SOL);
}
