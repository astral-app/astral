use astral_mirror::{Group, Snapshot, View, compose, opening_channel};
use astral_wire::capture::{CapturedScreen, decode};
use astral_wire::replay::{Replay, prepare, render_batches};
use serde_json::{Value, json};

const HOUR_MS: i64 = 3_600_000;
const NOW_MS: i64 = 1_797_448_800_000;
const CHAT_CUT: usize = 10;
const SEARCH_CUT: usize = 29;
const PROFILE_CUT: usize = 36;
const MENU_CUT: usize = 12;
const HOME_CUT: usize = 14;
const YOU_CUT: usize = 32;
const MEMBERS_CUT: usize = 43;

fn captured() -> CapturedScreen {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/web/screens/flow.bin"
    );
    decode(&std::fs::read(path).expect("the captured flow")).expect("a capture")
}

fn id_at(at: i64) -> String {
    ((at - 1_420_070_400_000) << 22).to_string()
}

fn snapshot() -> Snapshot {
    serde_json::from_value(json!({
        "server": { "name": "astral", "icon": "https://cdn/icon.webp", "members": 1314, "online": 100 },
        "channels": [
            { "id": "1", "name": "rules", "kind": "text" },
            { "id": "2", "name": "Talk", "kind": "category" },
            { "id": "3", "name": "chat", "kind": "text", "parent": "2", "writable": true },
        ],
        "people": {
            "7": { "name": "Ada", "color": "#00ff00", "avatar": "https://cdn/ada.webp" },
            "8": { "name": "Helper", "bot": true },
            "me": { "name": "Nova" },
        },
        "roles": { "9": { "name": "Dev", "color": "#ff0000" } },
        "messages": { "1": [], "3": [
            { "id": id_at(NOW_MS - 30 * HOUR_MS), "author": "7", "content": "hello <@8> <@&9> <#3> <#4>" },
            { "id": id_at(NOW_MS - 2 * HOUR_MS), "author": "7", "content": "**bold** 👩‍💻 ok" },
            { "id": id_at(NOW_MS - 2 * HOUR_MS + 1000), "author": "7", "content": "same minute" },
            { "id": id_at(NOW_MS - HOUR_MS), "author": "8", "content": "",
              "embeds": [{ "title": "Release", "description": "notes" }],
              "reactions": [{ "emoji": "🔥", "count": 3 }] },
            { "id": id_at(NOW_MS), "author": "8", "content": "" },
        ] },
    }))
    .expect("a snapshot")
}

fn view() -> View {
    serde_json::from_value(json!({
        "channel": "3",
        "now_ms": NOW_MS,
        "sent": [
            { "id": id_at(NOW_MS), "channel": "3", "content": "from the phone" },
            { "id": id_at(NOW_MS), "channel": "1", "content": "elsewhere" },
        ],
    }))
    .expect("a view")
}

fn shown(cut: usize) -> Value {
    shown_as(cut, &view())
}

fn shown_as(cut: usize, view: &View) -> Value {
    drawn(cut, &snapshot(), view)
}

fn drawn(cut: usize, held: &Snapshot, view: &View) -> Value {
    let screen = captured();
    let names = screen.properties;
    let before = render_batches(names.clone(), &screen.batches[..cut]);
    let batch = compose(&before["tree"], &names, held, view)
        .expect("a batch")
        .batch;
    let mut replay = Replay::with_names(names);

    for bytes in screen.batches[..cut].iter().chain([&batch]) {
        replay.apply_batch(&prepare(bytes).expect("a readable batch"));
    }

    replay.tree().expect("a tree")
}

fn nodes<'a>(tree: &'a Value, found: &mut Vec<&'a Value>) {
    found.push(tree);

    for child in tree["children"].as_array().into_iter().flatten() {
        nodes(child, found);
    }
}

fn find<'a>(tree: &'a Value, key: &str, value: &str) -> Vec<&'a Value> {
    let mut found = Vec::new();
    nodes(tree, &mut found);
    found.retain(|node| node["props"][key] == value);
    found
}

fn text(tree: &Value) -> String {
    let mut found = Vec::new();
    nodes(tree, &mut found);

    found
        .iter()
        .flat_map(|node| {
            let spans = node["props"]["spans"].as_array().into_iter().flatten();
            let own = node["props"]["text"].as_str();

            own.into_iter()
                .chain(spans.filter_map(|span| span["text"].as_str()))
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>()
        .join("|")
}

#[test]
fn the_chat_shows_the_channels_messages_and_the_ones_sent_on_the_phone() {
    let tree = shown(CHAT_CUT);
    let rows: Vec<String> = find(&tree, "accessibilityId", "message-row")
        .into_iter()
        .map(text)
        .collect();

    assert_eq!(
        rows,
        [
            "Ada|Yesterday at 13:20|hello |\u{2009}\u{2060}|@Helper|\u{2060}\u{2009}| |\u{2009}\u{2060}|@Dev|\u{2060}\u{2009}| |\u{2009}\u{2060}|#chat|\u{2060}\u{2009}| |\u{2009}\u{2060}|#No Access|\u{2060}\u{2009}",
            "Ada|17:20|bold| |👩\u{200d}💻| ok",
            "same minute",
            "Helper|APP|18:20|Release|notes|🔥|3",
            "Nova|19:20|from the phone",
        ]
    );
    assert_eq!(
        text(find(&tree, "accessibilityId", "dm.header")[0]),
        "chat|100 Online"
    );
    assert_eq!(
        find(&tree, "accessibilityId", "composer")[0]["props"]["placeholder"],
        "Message #chat"
    );
}

#[test]
fn days_are_divided_and_authors_wear_their_color() {
    let tree = shown(CHAT_CUT);

    assert_eq!(
        find(&tree, "accessibilityLabel", "December 15, 2026").len(),
        1
    );
    assert_eq!(
        find(&tree, "accessibilityLabel", "December 16, 2026").len(),
        1
    );
    assert_eq!(find(&tree, "text", "Ada")[0]["props"]["color"], "#00ff00ff");
}

#[test]
fn the_home_screen_lists_the_servers_channels() {
    let tree = shown(HOME_CUT);
    let list = text(find(&tree, "accessibilityId", "channel-list")[0]);
    let servers = find(
        &tree,
        "accessibilityId",
        "navigation.server:1575508337838006282",
    );

    assert!(list.ends_with("rules|Talk|chat"), "{list}");
    assert!(list.starts_with("astral|1,314 Members"), "{list}");
    assert_eq!(servers.len(), 1);
    assert_eq!(servers[0]["props"]["accessibilitySelected"], true);
}

#[test]
fn opens_on_chat() {
    assert_eq!(opening_channel(&snapshot()), Some("3"));
}

#[test]
fn a_signed_in_profile_takes_the_captured_ones_place() {
    let me = json!({
        "name": "Grace", "username": "grace", "color": "#0000ff",
        "avatar": "https://cdn/grace.png", "tag": { "name": "SKY" },
    });

    let view = View {
        me: serde_json::from_value(me).expect("a profile"),
        ..view()
    };

    let chat = shown_as(CHAT_CUT, &view);
    let sent = find(&chat, "accessibilityId", "message-row");

    assert_eq!(
        text(sent.last().expect("a row")),
        "Grace|SKY|19:20|from the phone"
    );

    let home = shown_as(HOME_CUT, &view);
    let bar = find(&home, "accessibilityId", "you_bar_profile_button")[0];

    assert_eq!(text(bar), "Grace|SKY|Idle");
    assert_eq!(bar["props"]["accessibilityLabel"], "Grace, astral, Idle");
    assert!(find(&home, "text", "Nova").is_empty());
    assert!(!find(&home, "uri", "https://cdn/grace.png").is_empty());
}

#[test]
fn a_gif_link_shows_only_the_gif() {
    let link = "https://tenor.com/view/wave-1";
    let mut held = snapshot();
    let message = serde_json::from_value(json!({
        "id": id_at(NOW_MS - HOUR_MS), "author": "7", "content": link,
        "embeds": [{
            "kind": "gifv", "url": link, "provider": "Tenor",
            "thumbnail": { "url": "https://cdn/wave.png", "width": 400, "height": 200 },
            "video": { "url": "https://cdn/wave.mp4", "width": 400, "height": 200 },
        }],
    }))
    .expect("a message");
    held.messages.insert("3".to_owned(), vec![message]);

    let tree = drawn(
        CHAT_CUT,
        &held,
        &View {
            sent: Vec::new(),
            ..view()
        },
    );
    let rows = find(&tree, "accessibilityId", "message-row");

    assert_eq!(text(rows[0]), "Ada|18:20");
    assert_eq!(find(rows[0], "uri", "https://cdn/wave.mp4").len(), 1);
}

#[test]
fn a_reply_is_announced_over_the_composer_and_quoted_once_sent() {
    let answered = snapshot().messages["3"][0].id.clone();

    let replying = View {
        replying: Some(answered.clone()),
        sent: Vec::new(),
        ..view()
    };

    let chat = shown_as(CHAT_CUT, &replying);

    assert_eq!(
        find(&chat, "accessibilityId", "composer.context.cancel").len(),
        1
    );
    assert!(
        find(
            &shown(CHAT_CUT),
            "accessibilityId",
            "composer.context.cancel"
        )
        .is_empty()
    );

    let mut view = view();
    view.sent[0].reply = Some(answered);
    let chat = shown_as(CHAT_CUT, &view);

    assert_eq!(
        find(&chat, "accessibilityTapLabel", "Scroll to message").len(),
        find(
            &shown(CHAT_CUT),
            "accessibilityTapLabel",
            "Scroll to message"
        )
        .len()
            + 1
    );
}

#[test]
fn the_member_sheet_lists_the_servers_people_by_role() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/web/screens/session.bin"
    );
    let screen = decode(&std::fs::read(path).expect("the captured session")).expect("a capture");
    let mut held = snapshot();
    let ada = held.people.get_mut("7").expect("ada");

    ada.group = Some(Group {
        name: "Crew".to_owned(),
        position: 4,
    });
    held.channels[2].topic = Some("about this place".to_owned());

    let names = screen.properties;
    let before = render_batches(names.clone(), &screen.batches[..MEMBERS_CUT]);
    let batch = compose(&before["tree"], &names, &held, &view())
        .expect("a batch")
        .batch;
    let mut batches = screen.batches[..MEMBERS_CUT].to_vec();
    batches.push(batch);
    let drawn = render_batches(names, &batches)["tree"].to_string();

    for text in [
        "about this place",
        "Crew — 1",
        "Online — 2",
        "Invite Members",
    ] {
        assert!(drawn.contains(text), "{text} is missing");
    }

    assert!(!drawn.contains("Manage channel access"));
}

#[test]
fn a_pinged_reply_names_its_author_with_an_at_and_shows_its_picture() {
    let mut held = snapshot();
    let messages = held.messages.get_mut("3").expect("the chat");

    messages[1].reply = Some(
        serde_json::from_value(json!({
            "author": "7", "content": "look", "pictured": true, "pinged": true,
        }))
        .expect("a reply"),
    );

    let drawn = drawn(CHAT_CUT, &held, &view()).to_string();

    assert!(drawn.contains("@Ada") && drawn.contains("ic_mana_image"));
}

#[test]
fn the_sample_profile_wears_real_badges() {
    let drawn = shown(YOU_CUT).to_string();

    assert!(drawn.contains("https://api.astral.llc/v1/badges/contributor.png?v=3"));
    assert!(drawn.contains("https://cdn/icon.webp"));
    assert!(!drawn.contains("astral-badge-"));
}

#[test]
fn only_my_own_messages_can_be_edited_and_deleted() {
    let menu_of = |pressed: String| {
        let view = View {
            pressed: Some(pressed),
            ..view()
        };

        shown_as(MENU_CUT, &view).to_string()
    };

    let mine = menu_of(view().sent[0].id.clone());
    let theirs = menu_of("1".to_owned());

    assert!(mine.contains("message.actions.edit") && mine.contains("message.actions.delete"));
    assert!(!theirs.contains("message.actions.edit") && !theirs.contains("message.actions.delete"));
    assert!(theirs.contains("message.actions.reply") && !theirs.contains("message.actions.pin"));
}

#[test]
fn a_pressed_author_opens_their_own_profile() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/web/screens/session.bin"
    );
    let screen = decode(&std::fs::read(path).expect("the captured session")).expect("a capture");
    let mut held = snapshot();
    let ada = held.people.get_mut("7").expect("ada");

    ada.username = "countess".to_owned();
    ada.banner = Some("https://cdn/banner.webp".to_owned());

    let view = View {
        pressed: Some(held.messages["3"][0].id.clone()),
        ..view()
    };

    let names = screen.properties;
    let before = render_batches(names.clone(), &screen.batches[..PROFILE_CUT]);
    let batch = compose(&before["tree"], &names, &held, &view)
        .expect("a batch")
        .batch;
    let mut batches = screen.batches[..PROFILE_CUT].to_vec();
    batches.push(batch);
    let drawn = render_batches(names, &batches);
    let sheet = find(&drawn["tree"], "accessibilityId", "profile-scroll")[0].to_string();

    for shown in [
        "\"Ada\"",
        "countess",
        "https://cdn/ada.webp",
        "https://cdn/banner.webp",
        "\"Message\"",
        "\"Call\"",
        "Member Since",
    ] {
        assert!(sheet.contains(shown), "{shown} is missing");
    }

    for hidden in [
        "Nova",
        "Edit Main Profile",
        "Badge Directory",
        "rn_status_",
        "Roles",
        "Connections",
        "they/them",
        "example.com",
    ] {
        assert!(!sheet.contains(hidden), "{hidden} is still there");
    }
}

#[test]
fn the_search_field_names_the_channel_it_looks_in() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/web/screens/tour.bin"
    );
    let screen = decode(&std::fs::read(path).expect("the captured tour")).expect("a capture");
    let names = screen.properties;
    let mut batches = screen.batches[..SEARCH_CUT].to_vec();
    let before = render_batches(names.clone(), &batches);
    batches.push(
        compose(&before["tree"], &names, &snapshot(), &view())
            .expect("a batch")
            .batch,
    );
    let drawn = render_batches(names, &batches)["tree"].to_string();

    assert!(drawn.contains("\"in: chat\""));
    assert!(drawn.contains("in: chat, remove"));
}

#[test]
fn a_message_holding_only_stickers_shows_them() {
    let mut held = snapshot();
    let sent = held.messages.get_mut("3").expect("chat");
    *sent = serde_json::from_value(json!([{
        "id": id_at(NOW_MS - 1000), "author": "7", "content": "",
        "stickers": [
            { "id": "1", "format_type": 1 },
            { "id": "2", "format_type": 2 },
            { "id": "3", "format_type": 3 },
            { "id": "4", "format_type": 4 },
        ],
    }]))
    .expect("stickers");
    let tree = drawn(CHAT_CUT, &held, &view());
    let uris: Vec<String> = (1..=4)
        .map(|id| {
            let shown = find(&tree, "accessibilityId", &format!("sticker:{id}"));
            shown[0]["children"][0]["props"]["uri"]
                .as_str()
                .expect("an address")
                .to_owned()
        })
        .collect();

    assert!(uris[0].ends_with("/1.webp?size=320&quality=lossless"));
    assert!(uris[1].ends_with("/2.png?size=320"));
    assert!(uris[2].ends_with("/3.json"));
    assert!(uris[3].ends_with("/4.gif?size=320"));
}

#[test]
fn an_article_shows_its_picture_large() {
    let mut held = snapshot();
    let sent = held.messages.get_mut("3").expect("chat");
    *sent = serde_json::from_value(json!([{
        "id": id_at(NOW_MS - 1000), "author": "7", "content": "https://site/post",
        "embeds": [{
            "kind": "article", "url": "https://site/post", "title": "Post",
            "thumbnail": { "url": "https://site/post.png", "width": 1200, "height": 630 },
        }],
    }]))
    .expect("an article");
    let tree = drawn(CHAT_CUT, &held, &view());
    let shown = find(&tree, "uri", "https://site/post.png");

    assert!(shown[0]["props"]["width"].as_f64() > Some(200.0));
}

#[test]
fn a_card_shows_its_facts_faces_footer_and_time() {
    let mut held = snapshot();
    let sent = held.messages.get_mut("3").expect("chat");
    let fact = |name: &str, inline: bool| json!({ "name": name, "value": "1", "inline": inline });
    *sent = serde_json::from_value(json!([{
        "id": id_at(NOW_MS - 1000), "author": "7",
        "embeds": [{
            "kind": "rich", "author": "Helper", "author_icon": "https://site/author.png",
            "fields": [fact("One", true), fact("Two", true), fact("Three", true), fact("Four", true), fact("Wide", false), fact("Last", true)],
            "footer": "Weekly", "footer_icon": "https://site/footer.png", "sent_ms": NOW_MS - HOUR_MS,
        }],
    }]))
    .expect("a card");
    let tree = drawn(CHAT_CUT, &held, &view());
    assert_eq!(find(&tree, "uri", "https://site/author.png").len(), 1);
    assert_eq!(find(&tree, "uri", "https://site/footer.png").len(), 1);
    assert_eq!(find(&tree, "text", "Weekly • 18:20").len(), 1);

    let mut all = Vec::new();
    nodes(&tree, &mut all);
    let together = |facts: &str| all.iter().any(|node| text(node) == facts);

    assert!(together("One|1|Two|1|Three|1"));
    assert!(!together("One|1|Two|1|Three|1|Four|1"));
    assert!(!together("Four|1|Wide|1"));
    assert!(!together("Wide|1|Last|1"));
}

fn with_messages(messages: Value) -> Snapshot {
    let mut held = snapshot();
    held.messages.insert(
        "3".to_owned(),
        serde_json::from_value(messages).expect("messages"),
    );

    held
}

fn sizes(tree: &Value) -> Vec<(i64, i64)> {
    let whole = |value: &Value| value.as_f64().unwrap_or_default().round() as i64;

    find(tree, "accessibilityLabel", "Image")
        .iter()
        .map(|node| {
            (
                whole(&node["props"]["width"]),
                whole(&node["props"]["height"]),
            )
        })
        .collect()
}

#[test]
fn several_pictures_form_a_grid() {
    let picture = json!({ "url": "https://cdn/a.png", "width": 400, "height": 300 });

    let grid = |count: usize| {
        let pictures = vec![picture.clone(); count];
        let held =
            with_messages(json!([{ "id": id_at(NOW_MS), "author": "7", "images": pictures }]));

        sizes(&drawn(CHAT_CUT, &held, &view()))
    };

    assert_eq!(grid(1).len(), 1);
    assert_eq!(grid(2)[0], grid(2)[1]);
    assert_eq!(grid(3)[1], grid(3)[2]);
    assert!(grid(3)[0].0 > grid(3)[1].0);
    assert!(grid(4).iter().all(|size| *size == grid(4)[0]));
    assert_eq!(grid(5)[0], grid(5)[1]);
    assert!(grid(5)[0].0 > grid(5)[2].0);
    assert_eq!(grid(10).len(), 10);
}

#[test]
fn a_covered_picture_shows_once_it_is_tapped() {
    let id = id_at(NOW_MS);
    let held = with_messages(json!([{ "id": id, "author": "7", "images": [
        { "url": "https://cdn/a.png", "width": 400, "height": 300, "spoiler": true },
        { "url": "https://cdn/b.png", "width": 400, "height": 300 },
    ] }]));
    let covered = drawn(CHAT_CUT, &held, &view());
    assert_eq!(sizes(&covered).len(), 1);
    assert_eq!(
        find(
            &covered,
            "accessibilityId",
            &format!("media.spoiler:{id}:0")
        )
        .len(),
        1
    );

    let mut tapped = view();
    tapped.revealed.insert(format!("{id}:0"));
    assert_eq!(sizes(&drawn(CHAT_CUT, &held, &tapped)).len(), 2);
}

fn nodes_of_kind<'a>(tree: &'a Value, kind: &str) -> Vec<&'a Value> {
    let mut found = Vec::new();
    nodes(tree, &mut found);
    found.retain(|node| node["kind"] == kind);
    found
}

#[test]
fn new_messages_start_below_a_red_line_until_something_is_written() {
    let at = |minutes: i64| id_at(NOW_MS - minutes * 60_000);
    let mut messages = json!([
        { "id": at(30), "author": "7", "content": "old" },
        { "id": at(20), "author": "8", "content": "fresh" },
        { "id": at(10), "author": "7", "content": "fresher" },
    ]);
    let mut opened: View =
        serde_json::from_value(json!({ "channel": "3", "now_ms": NOW_MS, "read_to": at(30) }))
            .expect("a view");
    let tree = drawn(CHAT_CUT, &with_messages(messages.clone()), &opened);
    let list = nodes_of_kind(find(&tree, "accessibilityId", "chat-body")[0], "list");
    let shown = text(list[0]);
    let place = |words: &str| shown.find(words).expect("the words");
    assert!(place("old") < place("NEW|"));
    assert!(place("NEW|") < place("fresh"));
    assert_eq!(find(&tree, "key", "new-messages").len(), 1);
    assert_eq!(find(&tree, "accessibilityId", "message.new.jump").len(), 0);
    assert_eq!(
        find(&tree, "accessibilityLabel", "Jump To Present").len(),
        0
    );

    opened.is_past_new = true;
    opened.is_away = true;
    let tree = drawn(CHAT_CUT, &with_messages(messages.clone()), &opened);
    assert_eq!(find(&tree, "text", "2 new messages since 19:00").len(), 1);
    assert_eq!(
        find(&tree, "accessibilityLabel", "Jump To Present").len(),
        1
    );

    messages
        .as_array_mut()
        .expect("messages")
        .push(json!({ "id": at(5), "author": "me", "content": "answered" }));
    let tree = drawn(CHAT_CUT, &with_messages(messages), &opened);
    assert_eq!(find(&tree, "key", "new-messages").len(), 0);
}

#[test]
fn a_channel_counts_its_mentions() {
    let mut held = snapshot();
    held.channels[0].mentions = 3;
    let tree = drawn(HOME_CUT, &held, &view());
    let list = find(&tree, "accessibilityId", "channel-list")[0];
    assert_eq!(find(list, "accessibilityLabel", "3 mentions").len(), 1);
    assert_eq!(find(list, "text", "3").len(), 1);
}

#[test]
fn a_voice_message_shows_its_wave_and_how_far_it_played() {
    let id = id_at(NOW_MS);
    let held = with_messages(json!([{ "id": id, "author": "7",
        "voice": { "url": "https://cdn/voice.ogg", "seconds": 65.0, "levels": [0, 255, 128] } }]));
    let tree = drawn(CHAT_CUT, &held, &view());
    assert_eq!(find(&tree, "text", "1:05").len(), 1);
    assert_eq!(
        find(&tree, "accessibilityId", "voice-message-play").len(),
        1
    );

    let mut listening = view();
    listening.playing = Some(
        serde_json::from_value(
            json!({ "message": id, "seconds": 13.0, "speed": 2.0, "is_on": true }),
        )
        .expect("a player"),
    );
    let tree = drawn(CHAT_CUT, &held, &listening);
    assert_eq!(find(&tree, "text", "0:13").len(), 1);
    assert_eq!(find(&tree, "text", "2X").len(), 1);
    assert_eq!(find(&tree, "accessibilityLabel", "Pause").len(), 1);
}
