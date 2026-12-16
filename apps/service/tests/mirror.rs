use astral_service::mirror::{
    Channel, Guild, Member, Message, User, channel_list, everyone_reads, message, person,
};
use serde_json::{Value, json};

fn read<T: serde::de::DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).expect("fixture")
}

fn guild() -> Guild {
    read(json!({
        "id": "1", "name": "astral",
        "roles": [
            { "id": "1", "name": "@everyone", "permissions": "66560" },
            { "id": "2", "name": "Dev", "color": 0x00ff00, "position": 2, "permissions": "8" },
            { "id": "3", "name": "Member", "color": 0x0000ff, "position": 1, "permissions": "0" },
        ],
    }))
}

fn channels() -> Vec<Channel> {
    read(json!([
        { "id": "10", "type": 4, "name": "Talk", "position": 1 },
        { "id": "11", "type": 0, "name": "staff", "position": 0, "parent_id": "10",
          "permission_overwrites": [{ "id": "1", "type": 0, "allow": "0", "deny": "1024" }] },
        { "id": "12", "type": 2, "name": "Voice", "position": 0, "parent_id": "10" },
        { "id": "13", "type": 0, "name": "chat", "position": 1, "parent_id": "10" },
        { "id": "14", "type": 4, "name": "Staff", "position": 0 },
        { "id": "15", "type": 0, "name": "logs", "parent_id": "14",
          "permission_overwrites": [{ "id": "1", "type": 0, "allow": "0", "deny": "1024" }] },
        { "id": "16", "type": 0, "name": "rules", "position": 5,
          "permission_overwrites": [{ "id": "1", "type": 0, "allow": "0", "deny": "65536" }] },
        { "id": "17", "type": 0, "name": "adult", "position": 6, "nsfw": true },
    ]))
}

#[test]
fn lists_only_what_everyone_sees_in_discords_order() {
    let names: Vec<String> = channel_list(&guild(), &channels())
        .into_iter()
        .map(|channel| channel.name)
        .collect();

    assert_eq!(names, ["rules", "Talk", "chat", "Voice"]);
}

#[test]
fn reads_only_text_channels_whose_history_everyone_reads() {
    let readable: Vec<String> = channels()
        .iter()
        .filter(|channel| everyone_reads(&guild(), channel))
        .map(|channel| channel.id.clone())
        .collect();

    assert_eq!(readable, ["13"]);
}

#[test]
fn a_person_wears_their_highest_colored_role_and_server_name() {
    let user: User = read(json!({ "id": "5", "username": "ada", "global_name": "Ada" }));
    let member: Member = read(json!({ "nick": "Countess", "roles": ["3", "2"] }));
    let shown = person(&guild(), &user, Some(&member));

    assert_eq!(shown.name, "Countess");
    assert_eq!(shown.color.as_deref(), Some("#00ff00"));
    assert_eq!(person(&guild(), &user, None).name, "Ada");
}

#[test]
fn mentions_become_names_and_hide_channels_everyone_cannot_see() {
    let sent: Message = read(json!({
        "id": "9", "type": 19, "author": { "id": "5" },
        "content": "hi <@7> <@&2> see <#13> not <#11> 1 < 2 <:wave:8>",
        "mentions": [{ "id": "7", "username": "bob" }],
        "referenced_message": { "id": "8", "author": { "id": "7" }, "content": "earlier" },
        "attachments": [
            { "url": "https://cdn/a.png", "filename": "a.png", "content_type": "image/png", "width": 4, "height": 3 },
            { "url": "https://cdn/b.zip", "filename": "b.zip", "content_type": "application/zip" },
        ],
    }));
    let shown = message(&sent, &guild(), &channels(), |id| format!("p{id}")).expect("shown");

    assert_eq!(
        shown.content,
        "hi <@bob> <@Dev> see <#chat> not <#No Access> 1 < 2 <:wave:8>"
    );
    assert_eq!(shown.reply.map(|reply| reply.author).as_deref(), Some("p7"));
    assert_eq!(
        (shown.images.len(), shown.files),
        (1, vec!["b.zip".to_owned()])
    );
}

#[test]
fn leaves_out_system_messages_except_joins() {
    let of_kind = |kind: u8| {
        let sent: Message = read(json!({ "id": "9", "type": kind }));

        message(&sent, &guild(), &channels(), str::to_owned)
    };

    assert!(of_kind(6).is_none());
    assert!(of_kind(7).is_some_and(|shown| shown.joined));
}
