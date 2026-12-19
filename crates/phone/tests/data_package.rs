use astral_mirror::Snapshot;
use astral_phone::data_package::{Files, snapshot};
use astral_world::World;
use serde_json::json;

const ME: &str = "100000000000000001";
const FRIEND: &str = "100000000000000002";
const BUSY_SERVER: &str = "900000000000000001";
const QUIET_SERVER: &str = "900000000000000002";

fn package() -> Files {
    let mut files = Files::new();
    let mut put = |path: &str, text: String| {
        files.insert(path.to_owned(), text);
    };

    put(
        "account/user.json",
        json!({
            "id": ME, "username": "adrian", "global_name": "Adrian",
            "relationships": [
                { "id": FRIEND, "type": 1, "user": { "id": FRIEND, "username": "pal", "global_name": "Pal" } },
                { "id": "100000000000000003", "type": 2, "user": { "id": "100000000000000003", "username": "blocked" } },
            ],
        })
        .to_string(),
    );
    put(
        "servers/index.json",
        json!({ BUSY_SERVER: "Busy", QUIET_SERVER: "Quiet" }).to_string(),
    );
    put(
        "messages/index.json",
        json!({ "500": "general in Busy", "600": "Direct Message with pal" }).to_string(),
    );
    put(
        "messages/c500/channel.json",
        json!({ "id": "500", "type": "GUILD_TEXT", "name": "general", "guild": { "id": BUSY_SERVER, "name": "Busy" } }).to_string(),
    );
    put(
        "messages/c500/messages.json",
        json!([
            { "ID": 1003, "Timestamp": "2024-01-03", "Contents": "third", "Attachments": "" },
            { "ID": 1001, "Timestamp": "2024-01-01", "Contents": "first", "Attachments": "" },
            { "ID": 1002, "Timestamp": "2024-01-02", "Contents": "", "Attachments": "https://cdn/x.png" },
        ])
        .to_string(),
    );
    put(
        "messages/c501/channel.json",
        json!({ "id": "501", "type": 11, "name": "a thread", "guild": { "id": BUSY_SERVER, "name": "Busy" } }).to_string(),
    );
    put(
        "messages/c501/messages.json",
        json!([{ "ID": 1100, "Contents": "in a thread" }]).to_string(),
    );
    put(
        "messages/c700/channel.json",
        json!({ "id": "700", "type": 0, "name": "lobby", "guild": { "id": QUIET_SERVER, "name": "Quiet" } }).to_string(),
    );
    put(
        "messages/c700/messages.json",
        json!([{ "ID": 2001, "Contents": "hello quiet" }]).to_string(),
    );
    put(
        "messages/c600/channel.json",
        json!({ "id": "600", "type": "DM", "recipients": [ME, FRIEND] }).to_string(),
    );
    put(
        "messages/c600/messages.csv",
        "ID,Timestamp,Contents,Attachments\n3002,2024-01-02,\"said \"\"hi\"\", then\nleft\",\n3001,2024-01-01,first dm,\n".to_owned(),
    );

    files
}

#[test]
fn a_data_package_becomes_the_busiest_server_and_the_dms() {
    let read = snapshot(&package(), None);

    assert_eq!(read["server"], BUSY_SERVER);
    assert_eq!(read["me"]["name"], "Adrian");
    let servers = read["servers"].as_array().unwrap();
    assert_eq!(servers.len(), 2);
    assert!(
        servers
            .iter()
            .any(|server| server["name"] == "Quiet" && server["messages"] == 1)
    );

    let world = &read["snapshot"];
    assert_eq!(world["server"]["name"], "Busy");
    let channels: Vec<&str> = world["channels"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|channel| channel["name"].as_str())
        .collect();
    assert_eq!(channels, ["general"]);
    let general: Vec<&str> = world["messages"]["500"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|message| message["content"].as_str())
        .collect();
    assert_eq!(general, ["first", "third"]);
    assert_eq!(world["messages"]["500"][0]["author"], "me");
    assert_eq!(world["people"]["me"]["name"], "Adrian");
    assert_eq!(world["directs"][0]["people"], json!([FRIEND]));

    let direct = &world["directs"][0];
    assert_eq!(direct["name"], "Pal");
    assert_eq!(direct["kind"], "dm");
    let dms: Vec<&str> = world["messages"]["600"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|message| message["content"].as_str())
        .collect();
    assert_eq!(dms, ["first dm", "said \"hi\", then\nleft"]);
    assert_eq!(world["friends"], json!([{ "id": FRIEND, "since_ms": 0 }]));
    assert_eq!(world["contacts"]["100000000000000003"]["name"], "blocked");

    let parsed: Snapshot =
        serde_json::from_value(world.clone()).expect("a snapshot the phone reads");
    let mirrored = World::mirroring(&parsed, ME, None, 0);
    assert!(mirrored.channels.contains_key("500"));
    assert_eq!(mirrored.channels["600"]["recipient_ids"], json!([FRIEND]));
    assert_eq!(mirrored.messages["500"].len(), 2);
    assert_eq!(mirrored.messages["600"].len(), 2);
    assert_eq!(mirrored.faces[FRIEND].name, "Pal");
    assert_eq!(mirrored.relationships[FRIEND]["type"], 1);
    assert!(
        mirrored.messages["500"]
            .values()
            .all(|message| message["author"]["id"] == ME)
    );
    assert!(!mirrored.users.contains_key("1580000000000001000"));
}

#[test]
fn a_chosen_server_replaces_the_busiest() {
    let read = snapshot(&package(), Some(QUIET_SERVER));
    let world = &read["snapshot"];

    assert_eq!(world["server"]["name"], "Quiet");
    assert_eq!(world["channels"][0]["name"], "lobby");
    assert!(world["messages"].get("500").is_none());
    assert!(world["messages"].get("600").is_some());
}

#[test]
fn an_empty_package_still_reads() {
    let read = snapshot(&Files::new(), None);

    assert_eq!(read["snapshot"]["server"]["name"], "Your data package");
    assert!(serde_json::from_value::<Snapshot>(read["snapshot"].clone()).is_ok());
}
