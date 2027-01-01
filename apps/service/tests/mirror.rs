use astral_service::mirror::{
    Channel, Guild, Member, Message, Thread, User, channel_list, everyone_reads, has_left,
    mentioned_roles, message, newest_posts, person, profile, public_forums,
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
fn a_message_keeps_its_text_reply_pictures_and_files() {
    let sent: Message = read(json!({
        "id": "9", "type": 19, "author": { "id": "5" }, "content": "hi <@7> <@&2>",
        "referenced_message": { "id": "8", "author": { "id": "7" }, "content": "earlier" },
        "attachments": [
            { "url": "https://cdn/a.png", "filename": "a.png", "content_type": "image/png", "width": 4, "height": 3 },
            { "url": "https://cdn/c.mov", "filename": "c.mov", "content_type": "video/quicktime", "width": 16, "height": 9 },
            { "url": "https://cdn/b.zip", "filename": "b.zip", "content_type": "application/zip" },
        ],
        "sticker_items": [{ "id": "4", "name": "wave", "format_type": 2 }],
    }));
    let shown = message(&sent).expect("shown");
    let roles = mentioned_roles(&guild(), [&sent].into_iter());

    assert_eq!(shown.content, "hi <@7> <@&2>");
    assert_eq!(shown.reply.map(|reply| reply.author).as_deref(), Some("7"));
    assert_eq!(
        (shown.images.len(), shown.files),
        (1, vec!["b.zip".to_owned()])
    );
    assert_eq!(shown.videos.len(), 1);
    assert_eq!(shown.videos[0].url, "https://cdn/c.mov");
    assert_eq!(
        (shown.stickers[0].id.as_str(), shown.stickers[0].format_type),
        ("4", 2)
    );
    assert_eq!(roles.keys().collect::<Vec<_>>(), ["2"]);
}

#[test]
fn leaves_out_system_messages_except_joins() {
    let of_kind = |kind: u8| {
        let sent: Message = read(json!({ "id": "9", "type": kind }));

        message(&sent)
    };

    assert!(of_kind(6).is_none());
    assert!(of_kind(7).is_some_and(|shown| shown.joined));
}

#[test]
fn a_profile_wears_what_the_member_shows() {
    let user: User = read(json!({
        "id": "7",
        "username": "ada",
        "global_name": "Ada",
        "avatar_decoration_data": { "asset": "a_worn" },
        "collectibles": { "nameplate": { "asset": "nameplates/sky/" } },
        "primary_guild": { "identity_guild_id": "5", "identity_enabled": true, "tag": "SKY", "badge": "b1" },
    }));
    let shown = serde_json::to_value(profile(&guild(), &user, None)).expect("a profile");

    assert_eq!(shown["name"], "Ada");
    assert_eq!(shown["username"], "ada");
    assert!(
        shown["decoration"]
            .as_str()
            .is_some_and(|url| url.contains("/a_worn.png"))
    );
    assert_eq!(
        shown["nameplate"],
        "https://media.discordapp.net/assets/collectibles/nameplates/sky/static.png"
    );
    assert_eq!(shown["tag"]["name"], "SKY");

    let plain = User {
        id: "8".to_owned(),
        username: "bo".to_owned(),
        ..User::default()
    };
    let shown = profile(&guild(), &plain, None);

    assert!(
        shown.person.tag.is_none()
            && shown.person.decoration.is_none()
            && shown.person.nameplate.is_none()
    );
}

#[test]
fn only_posts_of_public_forums_are_mirrored_newest_first() {
    let channels: Vec<Channel> = read(json!([
        { "id": "20", "type": 15, "name": "support" },
        { "id": "21", "type": 15, "name": "staff",
          "permission_overwrites": [{ "id": "1", "type": 0, "allow": "0", "deny": "1024" }] },
        { "id": "22", "type": 0, "name": "chat" },
    ]));
    let threads: Vec<Thread> = read(json!([
        { "id": "100", "parent_id": "20", "name": "old", "thread_metadata": { "archived": true } },
        { "id": "101", "parent_id": "20", "name": "quiet", "last_message_id": "110" },
        { "id": "102", "parent_id": "20", "name": "busy", "last_message_id": "200" },
        { "id": "103", "parent_id": "20", "name": "pinned", "flags": 2 },
        { "id": "104", "parent_id": "21", "name": "secret" },
        { "id": "105", "parent_id": "22", "name": "side talk" },
    ]));
    let guild = guild();
    let forums = public_forums(&guild, &channels);
    let names: Vec<String> = newest_posts(threads, &forums, 3)
        .into_iter()
        .map(|post| post.name)
        .collect();

    assert_eq!(names, ["pinned", "busy", "quiet"]);
}

#[test]
fn someone_who_left_is_told_apart_from_a_failed_question() {
    let answered = |status: u16, body: &str| {
        has_left(&format!(
            "https://discord.com/api/v10/guilds/1/members/2 answered {status}: {body}"
        ))
    };

    assert!(answered(
        404,
        r#"{"message": "Unknown Member", "code": 10007}"#
    ));
    assert!(!answered(
        429,
        r#"{"message": "You are being rate limited.", "retry_after": 1.0}"#
    ));
    assert!(!answered(502, "bad gateway"));
}
