use std::collections::BTreeSet;

use astral_mirror::SERVER_ID;
use astral_world::{FieldChange, ObjectKind, ObjectPlace, World};
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const CHAT: &str = "1580000000000001002";
const SOL: &str = "1300000000020000103";
const NOW: i64 = 1_797_310_000_000;
const RED: u64 = 0xFF_00_00;

fn lounge() -> World {
    World::lounge(ME, None, NOW)
}

fn to(value: Value) -> FieldChange {
    FieldChange::Value { value }
}

fn events(world: &mut World) -> Vec<(String, Value)> {
    world
        .take_events()
        .into_iter()
        .map(|event| {
            (
                event["t"].as_str().unwrap_or_default().to_owned(),
                event["d"].clone(),
            )
        })
        .collect()
}

fn message_place(world: &World) -> ObjectPlace {
    let message = world.messages[CHAT]
        .values()
        .next_back()
        .expect("a message");

    ObjectPlace::new(
        ObjectKind::Message,
        message["id"].as_str().expect("an id"),
        CHAT,
    )
}

fn every_place(world: &World) -> Vec<ObjectPlace> {
    let users = world.users.keys().map(|id| (ObjectKind::User, id, ""));
    let channels = world
        .channels
        .keys()
        .map(|id| (ObjectKind::Channel, id, ""));
    let inside = world.guilds.iter().flat_map(|(guild, found)| {
        let members = found
            .members
            .keys()
            .map(move |id| (ObjectKind::Member, id, guild.as_str()));
        let roles = found
            .roles
            .keys()
            .map(move |id| (ObjectKind::Role, id, guild.as_str()));

        members.chain(roles).chain([(ObjectKind::Guild, guild, "")])
    });
    let messages = world.messages.iter().flat_map(|(channel, messages)| {
        messages.values().map(move |message| {
            ObjectPlace::new(
                ObjectKind::Message,
                message["id"].as_str().unwrap_or_default(),
                channel,
            )
        })
    });

    users
        .chain(channels)
        .chain(inside)
        .map(|(kind, id, within)| ObjectPlace::new(kind, id, within))
        .chain(messages)
        .collect()
}

#[test]
fn every_field_is_described_and_its_own_value_fits() {
    let world = lounge();
    let mut unknown = BTreeSet::new();

    for place in every_place(&world) {
        let object = world.object(&place).expect("an object");

        for field in object.fields {
            let reason = field.locked.clone().unwrap_or_default();

            if reason.starts_with("The simulated Discord") {
                unknown.insert(format!("{:?} {}", place.kind, field.name));
            }

            if !field.present || field.locked.is_some() {
                continue;
            }

            let mut tried = world.clone();
            let edit = tried
                .edit_object(&place, &field.name, to(field.value.clone()))
                .unwrap_or_else(|error| panic!("{place:?} {}: {error}", field.name));
            assert!(edit.is_empty(), "{place:?} {}", field.name);
            assert!(tried.take_events().is_empty());
        }
    }

    assert!(unknown.is_empty(), "objects.toml lacks {unknown:?}");
}

#[test]
fn a_person_without_a_display_name_arrives_as_discord_sends_it_and_comes_back() {
    let mut server = lounge();
    let mut client = server.clone();
    let place = ObjectPlace::new(ObjectKind::User, SOL, "");
    let before = server.users[SOL].clone();
    let name = client.person(SOL).name;
    let mut written = server.guilds[SERVER_ID].members[SOL].clone();
    written["banner"] = written["banner"].take();
    written["guild_id"] = json!(SERVER_ID);
    written["user"] = before.clone();
    written["user"]["global_name"] = Value::Null;

    let edit = server
        .edit_object(&place, "global_name", to(Value::Null))
        .expect("an edit");
    let told = server.take_events();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0]["t"], "GUILD_MEMBER_UPDATE");
    assert_eq!(told[0]["d"], written);

    let rows = client.receive(&told[0]);
    assert!(rows.iter().any(|row| row.table == "users"));
    assert_eq!(client.person(SOL).name, before["username"]);

    assert!(server.undo_edit(&edit));
    assert_eq!(server.users[SOL], before);

    for event in server.take_events() {
        client.receive(&event);
    }

    assert_eq!(client.users, server.users);
    assert_eq!(client.person(SOL).name, name);
}

#[test]
fn a_role_changes_colour_for_everyone_who_wears_it() {
    let mut server = lounge();
    let mut client = server.clone();
    let (role, wearer) = server.guilds[SERVER_ID]
        .members
        .iter()
        .find_map(|(user, member)| Some((member["roles"][0].as_str()?, user)))
        .map(|(role, user)| (role.to_owned(), user.clone()))
        .expect("someone with a role");
    let place = ObjectPlace::new(ObjectKind::Role, &role, SERVER_ID);
    let before = client.person(&wearer).color;

    let edit = server
        .edit_object(&place, "color", to(json!(RED)))
        .expect("an edit");
    let told = events(&mut server);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].0, "GUILD_ROLE_UPDATE");
    assert_eq!(told[0].1["guild_id"], SERVER_ID);
    assert_eq!(told[0].1["role"]["color"], RED);
    assert_eq!(told[0].1["role"]["colors"]["primary_color"], RED);

    client.receive(&json!({ "op": 0, "t": told[0].0, "d": told[0].1 }));
    assert_eq!(client.person(&wearer).color.as_deref(), Some("#ff0000"));

    server.undo_edit(&edit);

    for event in server.take_events() {
        client.receive(&event);
    }

    assert_eq!(client.person(&wearer).color, before);
}

#[test]
fn a_message_can_lack_a_field_and_have_odd_flags() {
    let mut server = lounge();
    let mut client = server.clone();
    let place = message_place(&server);

    server
        .edit_object(&place, "flags", to(json!(1 << 12)))
        .expect("an edit");
    let told = server.take_events();
    assert_eq!(told[0]["t"], "MESSAGE_UPDATE");
    assert_eq!(told[0]["d"]["flags"], 1 << 12);
    assert!(told[0]["d"]["member"].is_object());
    client.receive(&told[0]);

    let edit = server
        .edit_object(&place, "flags", FieldChange::Absent)
        .expect("an edit");
    let told = server.take_events();
    assert!(told[0]["d"].get("flags").is_none());
    client.receive(&told[0]);
    let row = client.forget_missing(&place, &server).expect("a row");
    let kept: Value = serde_json::from_str(&row.value.expect("a message")).expect("JSON");
    assert!(kept.get("flags").is_none());

    server.undo_edit(&edit);
    client.receive(&server.take_events()[0]);
    assert_eq!(
        client.message(CHAT, &place.id).expect("a message")["flags"],
        1 << 12
    );
}

#[test]
fn what_discord_never_sends_is_refused() {
    let mut world = lounge();
    let message = message_place(&world);
    let sol = ObjectPlace::new(ObjectKind::User, SOL, "");
    let member = ObjectPlace::new(ObjectKind::Member, SOL, SERVER_ID);
    let chat = ObjectPlace::new(ObjectKind::Channel, CHAT, "");
    let refused = [
        (&message, "id", to(json!("1")), "id is locked"),
        (&message, "content", to(Value::Null), "never sends null"),
        (&message, "content", FieldChange::Absent, "always sends"),
        (&message, "embeds", to(json!([{ "title": 5 }])), "embeds"),
        (&sol, "bot", to(json!(true)), "locked"),
        (&sol, "accent_color", to(json!(0x1_00_00_00)), "a colour"),
        (
            &member,
            "roles",
            to(json!(["1580000000000009999"])),
            "doesn't have",
        ),
        (&member, "nick", to(json!("a".repeat(33))), "at most 32"),
        (&member, "premium_since", to(json!("soon")), "date and time"),
        (
            &chat,
            "thread_metadata",
            to(json!({})),
            "no thread_metadata",
        ),
    ];

    for (place, field, change, reason) in refused {
        let error = world
            .edit_object(place, field, change)
            .expect_err("a refusal");
        assert!(error.contains(reason), "{field}: {error}");
    }

    assert!(world.take_events().is_empty());
}

#[test]
fn pinning_and_renaming_send_what_discord_sends() {
    let mut world = lounge();
    let message = message_place(&world);
    world
        .edit_object(&message, "pinned", to(json!(true)))
        .expect("an edit");
    world
        .edit_object(
            &ObjectPlace::new(ObjectKind::Channel, CHAT, ""),
            "name",
            to(json!("renamed")),
        )
        .expect("an edit");
    world
        .edit_object(
            &ObjectPlace::new(ObjectKind::Guild, SERVER_ID, ""),
            "name",
            to(json!("Another place")),
        )
        .expect("an edit");
    world
        .edit_object(
            &ObjectPlace::new(ObjectKind::User, ME, ""),
            "global_name",
            to(json!("Me again")),
        )
        .expect("an edit");
    let kinds: Vec<String> = events(&mut world)
        .into_iter()
        .map(|(kind, _)| kind)
        .collect();

    assert_eq!(
        kinds,
        [
            "MESSAGE_UPDATE",
            "CHANNEL_PINS_UPDATE",
            "CHANNEL_UPDATE",
            "GUILD_UPDATE",
            "USER_UPDATE",
            "GUILD_MEMBER_UPDATE",
        ]
    );
}

#[test]
fn marking_an_object_leaves_no_trace() {
    let mut world = lounge();

    for place in every_place(&world) {
        let before = world.object(&place);
        let replaced = world.mark_object(&place);
        world.unmark(replaced);
        assert_eq!(world.object(&place), before);
    }
}
