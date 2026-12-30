use std::collections::{BTreeMap, BTreeSet};

use astral_mirror::SERVER_ID;
use astral_world::{Description, Misfit, World, body_misfits};
use serde::Deserialize;
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const SOL: &str = "1300000000020000103";
const CHAT: &str = "1580000000000001002";
const NOW: i64 = 1_797_310_000_000;
const ANSWERS: &str = include_str!("../discord/answers.json");
const MESSAGES: &str = "POST /channels/{}/messages";

#[derive(Deserialize)]
struct Script {
    request: Vec<Request>,
    #[serde(default)]
    differs: BTreeMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct Request {
    path: String,
    #[serde(default)]
    body: Option<String>,
}

fn answers() -> Description {
    Description::parse(ANSWERS).expect("Discord's description")
}

fn owned() -> World {
    let mut world = World::lounge(ME, None, NOW);
    world
        .guilds
        .get_mut(SERVER_ID)
        .expect("the server")
        .properties["owner_id"] = json!(ME);
    world.unhurried = true;

    world
}

fn misfits(route: &str, status: u16, body: &Value) -> Vec<Misfit> {
    let description = answers();

    let Some(schema) = description
        .schema(route)
        .and_then(|answers| answers.get(status.to_string()))
    else {
        return vec![Misfit {
            place: String::new(),
            reason: format!("status {status}: {body}"),
        }];
    };

    if schema.is_null() {
        Vec::new()
    } else {
        description.misfits(schema, body)
    }
}

fn without_places(place: &str) -> String {
    let mut inside = false;

    place
        .chars()
        .filter(|character| {
            let shown = !inside || *character == ']';

            inside = match character {
                '[' => true,
                ']' => false,
                _ => inside,
            };

            shown
        })
        .collect()
}

#[test]
fn every_answer_has_the_shape_discord_describes() {
    let script: Script = toml::from_str(include_str!("described.toml")).expect("the requests");
    let description = answers();
    let mut world = owned();
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut covered = BTreeSet::new();
    let message = world.messages[CHAT]
        .values()
        .rfind(|message| message["author"]["id"] != ME && message["type"] == 0)
        .and_then(|message| message["id"].as_str())
        .expect("a message")
        .to_owned();
    let friend = world
        .relationships
        .iter()
        .find(|(_, tie)| tie["type"] == 1)
        .map(|(user, _)| user.clone())
        .expect("a friend");
    let own = world.request(
        "POST",
        &format!("/channels/{CHAT}/messages"),
        &json!({ "content": "mine" }),
    );
    let own = own.body["id"].as_str().expect("an id").to_owned();

    let filled = |text: &str| {
        [
            ("{chat}", CHAT),
            ("{friend}", &friend),
            ("{message}", &message),
            ("{own}", &own),
            ("{server}", SERVER_ID),
            ("{sol}", SOL),
        ]
        .into_iter()
        .fold(text.to_owned(), |text, (name, id)| text.replace(name, id))
    };

    for request in &script.request {
        let path = filled(&request.path);
        let (method, path) = path.split_once(' ').expect("a method");
        let body = request.body.as_deref().map_or(Value::Null, |body| {
            serde_json::from_str(&filled(body)).expect("a body")
        });
        let route = description
            .route(method, path)
            .unwrap_or_else(|| panic!("{path} is not described"));

        assert_eq!(body_misfits(method, path, &body), [], "{path}");

        let answer = world.request(method, path, &body);
        covered.insert(route);

        for misfit in misfits(route, answer.status, &answer.body) {
            found.entry(route.to_owned()).or_default().insert(format!(
                "{} {}",
                without_places(&misfit.place),
                misfit.reason
            ));
        }
    }

    println!(
        "{} of {} described routes covered, {} differ",
        covered.len(),
        description.routes().count(),
        found.len()
    );

    let known: BTreeMap<String, BTreeSet<String>> = script
        .differs
        .into_iter()
        .map(|(route, places)| (route, places.into_iter().collect()))
        .collect();

    assert_eq!(found, known, "{found:#?}");
}

#[test]
fn a_message_without_a_required_field_is_named() {
    let mut world = owned();
    let mut message = world
        .request(
            "POST",
            &format!("/channels/{CHAT}/messages"),
            &json!({ "content": "whole" }),
        )
        .body;

    assert_eq!(misfits(MESSAGES, 200, &message), []);

    message
        .as_object_mut()
        .expect("a message")
        .remove("edited_timestamp");

    assert_eq!(
        misfits(MESSAGES, 200, &message),
        [Misfit {
            place: "edited_timestamp".to_owned(),
            reason: "is missing".to_owned(),
        }]
    );
}

#[test]
fn a_wrong_body_is_named_by_its_place() {
    let named = |body: Value| -> Vec<String> {
        body_misfits("POST", &format!("/channels/{CHAT}/messages"), &body)
            .into_iter()
            .map(|misfit| format!("{} {}", misfit.place, misfit.reason))
            .collect()
    };

    assert_eq!(named(json!({ "content": "fine" })), [""; 0]);
    assert_eq!(
        named(json!({ "content": 5 })),
        ["content must be string or null"]
    );
    assert_eq!(
        named(json!({ "embeds": [{ "title": true }] })),
        ["embeds[0].title must be string or null"]
    );
    assert_eq!(
        named(
            json!({ "components": [{ "type": 1, "components": [{ "type": 2, "label": "Go" }] }] })
        ),
        ["components[0].components[0].style is missing"]
    );
}
