use astral_world::{Lookup, World, ids};
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const CHAT: &str = "1580000000000001002";
const NOW: i64 = 1_797_310_000_000;
const VIDEO: &str = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";
const PAGE: &str = "https://example.com/maze/";
const EMBED_LINKS: u64 = 1 << 14;
const SUPPRESS_EMBEDS: u64 = 1 << 2;

const MARKUP: &str = r##"<!doctype html><html><head><!-- <meta property="og:title" content="Not me"> -->
<title>Ignored</title><script>var a = '<meta property="og:title" content="Nor me">';</script>
<META property='og:title' content='Mazes &amp; more'>
<meta name="twitter:title" content="Later">
<meta property="og:description" content="Step by &quot;step&quot;">
<meta content="Maze Wiki" property="og:site_name" />
<meta property="og:image" content="/maze.png"><meta property="og:image:width" content="1200">
<meta property=og:image:height content=630><meta name="theme-color" content="5865F2">
<meta name="theme-color" content="#5865F2"><meta name="twitter:card" content="summary_large_image">
<meta property="og:pubdate" content="2026-09-15T12:00:00+02:00">
</head><body><p>1 < 2</p></body></html>"##;

fn lounge() -> World {
    let mut world = World::lounge(ME, None, NOW);
    world.take_events();

    world
}

fn send_with(world: &mut World, body: &Value) -> String {
    let path = format!("/channels/{CHAT}/messages");
    let answer = world.request("POST", &path, body);
    assert_eq!(answer.status, 200, "{}", answer.body);

    answer.body["id"].as_str().expect("an id").to_owned()
}

fn send(world: &mut World, content: &str) -> String {
    send_with(world, &json!({ "content": content }))
}

fn wait(world: &mut World, ms: i64) {
    world.now_ms += ms;
    world.keep_promises();
}

fn embeds(world: &World, id: &str) -> Value {
    world.message(CHAT, id).expect("a message")["embeds"].clone()
}

fn page(kind: &str, body: &str) -> Value {
    json!({ "ok": true, "status": 200, "headers": { "Content-Type": kind }, "body": body })
}

fn answer(world: &mut World, expected: &str, response: &Value) {
    let lookups = world.take_lookups();

    let [Lookup { id, url }] = lookups.as_slice() else {
        panic!("{lookups:?}");
    };

    assert_eq!(url, expected);
    world.look_up_answered(*id, response);
}

fn card_of(link: &str, response: &Value) -> Value {
    let mut world = lounge();
    let id = send(&mut world, link);
    answer(&mut world, link, response);
    wait(&mut world, 1000);

    embeds(&world, &id)
}

#[test]
fn a_typed_link_gets_its_card_in_a_later_update() {
    let mut world = lounge();
    let id = send(&mut world, "look: https://youtu.be/dQw4w9WgXcQ?t=4");
    assert_eq!(embeds(&world, &id), json!([]));
    wait(&mut world, 100);
    assert_eq!(embeds(&world, &id), json!([]));
    wait(&mut world, 1000);

    let events = world.take_events();
    let update = events.last().expect("an update");
    assert_eq!(update["t"], "MESSAGE_UPDATE");
    assert_eq!(update["d"]["id"], id.as_str());
    assert_eq!(update["d"]["edited_timestamp"], Value::Null);
    assert_eq!(update["d"]["embeds"][0]["type"], "video");
    assert_eq!(update["d"]["embeds"][0]["url"], VIDEO);
    assert_eq!(update["d"]["embeds"][0]["provider"]["name"], "YouTube");

    wait(&mut world, 60_000);
    assert_eq!(world.take_events().len(), 0);
    assert_eq!(world.take_lookups(), []);
}

#[test]
fn links_discord_leaves_alone_get_no_card() {
    for content in [
        format!("<{VIDEO}>"),
        format!("[watch](<{VIDEO}>)"),
        format!("`{VIDEO}`"),
        format!("```\n{VIDEO}\n```"),
        "https://discord.com/channels/1/2/3".to_owned(),
    ] {
        let mut world = lounge();
        let id = send(&mut world, &content);
        assert_eq!(world.take_lookups(), [], "{content}");
        wait(&mut world, 60_000);
        assert_eq!(embeds(&world, &id), json!([]), "{content}");
    }

    let mut world = lounge();
    let id = send(&mut world, &format!("[watch]({VIDEO})"));
    wait(&mut world, 1000);
    assert_eq!(embeds(&world, &id)[0]["type"], "video");
}

#[test]
fn hidden_embeds_come_back_when_they_are_wanted_again() {
    let mut world = lounge();
    let id = send_with(
        &mut world,
        &json!({ "content": VIDEO, "flags": SUPPRESS_EMBEDS }),
    );
    wait(&mut world, 5000);
    assert_eq!(embeds(&world, &id), json!([]));

    let path = format!("/channels/{CHAT}/messages/{id}");
    world.request("PATCH", &path, &json!({ "flags": 0 }));
    wait(&mut world, 1000);
    assert_eq!(embeds(&world, &id)[0]["type"], "video");

    let hidden = world.request("PATCH", &path, &json!({ "flags": SUPPRESS_EMBEDS }));
    assert_eq!(hidden.body["embeds"], json!([]));
    let shown = world.request("PATCH", &path, &json!({ "flags": 0 }));
    assert_eq!(shown.body["embeds"][0]["type"], "video");
}

#[test]
fn someone_who_may_not_embed_links_gets_no_card() {
    let mut world = lounge();
    world.channels.get_mut(CHAT).expect("a channel")["permission_overwrites"] =
        json!([{ "id": ME, "type": 1, "allow": "0", "deny": EMBED_LINKS.to_string() }]);
    let id = send(&mut world, VIDEO);
    wait(&mut world, 5000);

    assert_eq!(embeds(&world, &id), json!([]));
}

#[test]
fn an_edit_changes_which_cards_are_shown() {
    let mut world = lounge();
    let id = send(&mut world, &format!("{VIDEO} https://astral.llc/"));
    wait(&mut world, 1000);
    assert_eq!(embeds(&world, &id).as_array().map(Vec::len), Some(2));

    let path = format!("/channels/{CHAT}/messages/{id}");
    let edited = world.request("PATCH", &path, &json!({ "content": "https://astral.llc/" }));
    let left = edited.body["embeds"].as_array().expect("embeds");
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["title"], "astral");

    world.request("PATCH", &path, &json!({ "content": VIDEO }));
    assert_eq!(embeds(&world, &id), json!([]));
    wait(&mut world, 1000);
    assert_eq!(embeds(&world, &id)[0]["url"], VIDEO);
}

#[test]
fn a_page_is_read_as_discord_documents_it() {
    let cards = card_of(PAGE, &page("text/html; charset=utf-8", MARKUP));

    assert_eq!(
        cards,
        json!([{
            "type": "article",
            "url": PAGE,
            "title": "Mazes & more",
            "description": "Step by \"step\"",
            "color": 0x58_65f2,
            "timestamp": ids::timestamp(ids::moment("2026-09-15T10:00:00")),
            "provider": { "name": "Maze Wiki" },
            "thumbnail": {
                "url": "https://example.com/maze.png",
                "proxy_url": "https://example.com/maze.png",
                "width": 1200,
                "height": 630,
            },
        }])
    );
}

#[test]
fn long_words_are_cut_and_pages_without_tags_get_no_card() {
    let long = "ä".repeat(400);
    let markup = format!(
        r#"<meta property="og:title" content="{long}"><meta property="og:description" content="{long}">"#
    );
    let card = &card_of(PAGE, &page("text/html", &markup))[0];
    assert_eq!(card["title"].as_str().map(str::len), Some(70));
    assert_eq!(card["description"].as_str().map(str::len), Some(350));
    assert_eq!(card["type"], "link");

    let only_title = "<title>Only a title</title>";
    let pair = r#"<title>Both</title><meta name="description" content="words">"#;
    assert_eq!(card_of(PAGE, &page("text/html", only_title)), json!([]));
    assert_eq!(card_of(PAGE, &page("text/html", pair))[0]["title"], "Both");
    assert_eq!(card_of(PAGE, &page("application/json", "{}")), json!([]));
    assert_eq!(
        card_of(PAGE, &json!({ "ok": false, "status": 404 })),
        json!([])
    );
}

#[test]
fn an_oembed_document_and_an_unmeasured_picture_are_read_too() {
    let mut world = lounge();
    let id = send(&mut world, PAGE);
    let markup = r#"<meta property="og:title" content="Kept"><meta property="og:image" content="https://example.com/a.gif">
<link type="application/json+oembed" href="/oembed?a=1&amp;b=2">"#;
    answer(&mut world, PAGE, &page("text/html", markup));
    let document = json!({
        "title": "Not this", "author_name": "Ant", "author_url": "https://example.com/ant",
        "provider_name": "Delvers", "provider_url": "https://example.com",
    });
    answer(
        &mut world,
        "https://example.com/oembed?a=1&b=2",
        &page("application/json", &document.to_string()),
    );
    answer(
        &mut world,
        "https://example.com/a.gif",
        &page("image/gif", "GIF89a\u{10}\u{0}\u{8}\u{0}"),
    );
    wait(&mut world, 1000);

    let card = &embeds(&world, &id)[0];
    assert_eq!(card["title"], "Kept");
    assert_eq!(card["author"]["name"], "Ant");
    assert_eq!(card["provider"]["url"], "https://example.com");
    assert_eq!(
        (&card["thumbnail"]["width"], &card["thumbnail"]["height"]),
        (&json!(16), &json!(8))
    );
}

#[test]
fn a_picture_link_shows_only_the_picture() {
    let link = "https://example.com/a.gif";
    let cards = card_of(link, &page("image/gif", "GIF89a\u{10}\u{0}\u{8}\u{0}"));

    assert_eq!(cards[0]["type"], "image");
    assert_eq!(cards[0]["title"], Value::Null);
    assert_eq!(cards[0]["thumbnail"]["width"], 16);
}

#[test]
fn an_unknown_video_takes_its_words_from_youtube() {
    let mut world = lounge();
    let id = send(&mut world, "https://www.youtube.com/shorts/abcdefghijk");
    let document = json!({
        "title": "A short", "author_name": "Someone", "author_url": "https://www.youtube.com/@a",
        "provider_name": "YouTube", "provider_url": "https://www.youtube.com/", "type": "video",
        "thumbnail_url": "https://i.ytimg.com/vi/abcdefghijk/hqdefault.jpg",
        "thumbnail_width": 480, "thumbnail_height": 360,
    });
    answer(
        &mut world,
        "https://www.youtube.com/oembed?format=json&url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3Dabcdefghijk",
        &page("application/json", &document.to_string()),
    );
    wait(&mut world, 1000);

    let card = &embeds(&world, &id)[0];
    assert_eq!(card["title"], "A short");
    assert_eq!(
        card["video"]["url"],
        "https://www.youtube.com/embed/abcdefghijk"
    );
    assert_eq!(card["thumbnail"]["width"], 480);
}

#[test]
fn a_page_that_never_answers_holds_the_other_cards_back_for_ten_seconds() {
    let mut world = lounge();
    let id = send(&mut world, &format!("{PAGE} {VIDEO}"));
    assert_eq!(world.take_lookups().len(), 1);
    wait(&mut world, 9000);
    assert_eq!(embeds(&world, &id), json!([]));
    wait(&mut world, 1000);

    let shown = embeds(&world, &id);
    assert_eq!(shown.as_array().map(Vec::len), Some(1));
    assert_eq!(shown[0]["url"], VIDEO);
}
