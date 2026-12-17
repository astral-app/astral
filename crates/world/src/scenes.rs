use astral_mirror::{Person, SERVER_ID, Snapshot};
use serde_json::{Value, json};

use crate::ids;
use crate::permissions::{
    EVERYTHING, MANAGE_MESSAGES, MEMBER, MODERATE_MEMBERS, SEND_MESSAGES, VIEW_CHANNEL,
};
use crate::state::{BLOCKED, TEXT, World, text};

const MODERATOR_ROLE: &str = "1575508337950000000";
const FIRST_CHANNEL: u64 = 1_580_000_000_000_000_000;
const FIRST_USER: u64 = 1_200_000_000_000_000_000;
const MANY_CHANNELS: u64 = 200;
const MANY_MEMBERS: u64 = 1000;
const MANY_MESSAGES: i64 = 1000;
const MINUTE_MS: i64 = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Usual,
    Empty,
    Huge,
    Moderator,
    Muted,
    Blocked,
    Locked,
}

impl Scene {
    pub const ALL: [(Scene, &'static str); 7] = [
        (Scene::Usual, "usual"),
        (Scene::Empty, "empty"),
        (Scene::Huge, "huge"),
        (Scene::Moderator, "moderator"),
        (Scene::Muted, "muted"),
        (Scene::Blocked, "blocked"),
        (Scene::Locked, "locked"),
    ];

    pub fn parse(name: &str) -> Option<Scene> {
        Scene::ALL
            .iter()
            .find(|(_, known)| *known == name)
            .map(|(scene, _)| *scene)
    }

    pub fn set(self, world: &mut World) {
        match self {
            Scene::Usual => {}
            Scene::Empty => empty(world),
            Scene::Huge => huge(world),
            Scene::Moderator => moderator(world),
            Scene::Muted => {
                let muted = json!({ "muted": true, "mute_config": { "selected_time_window": -1, "end_time": null } });
                world.request(
                    "PATCH",
                    &format!("/users/@me/guilds/{SERVER_ID}/settings"),
                    &muted,
                );
            }
            Scene::Blocked => blocked(world),
            Scene::Locked => locked(world),
        }

        world.take_events();
    }
}

fn empty(world: &mut World) {
    world.guilds.clear();
    world.channels.clear();
    world.order.clear();
    world.messages.clear();
    world.relationships.clear();
    world.presences.clear();
    world.read_states.clear();
    let me = world.me.clone();
    world.users.retain(|id, _| *id == me);
}

fn huge(world: &mut World) {
    for index in 0..MANY_CHANNELS {
        let id = (FIRST_CHANNEL + index).to_string();
        world.order.push(id.clone());
        world.channels.insert(
            id.clone(),
            json!({
                "id": id, "type": TEXT, "guild_id": SERVER_ID, "name": format!("channel-{index}"), "position": 100 + index,
                "parent_id": null, "topic": null, "last_message_id": null, "rate_limit_per_user": 0, "permission_overwrites": [], "flags": 0,
            }),
        );
    }

    for index in 0..MANY_MEMBERS {
        let id = (FIRST_USER + index).to_string();
        world
            .users
            .insert(id.clone(), World::user(&id, &format!("Member {index}")));

        if let Some(guild) = world.guilds.get_mut(SERVER_ID) {
            guild.members.insert(
                id.clone(),
                json!({ "user_id": id, "roles": [], "nick": null, "joined_at": ids::timestamp(0), "flags": 0 }),
            );
            guild.member_count += 1;
        }
    }

    let Some(channel) = writable(world) else {
        return;
    };
    let now = world.now_ms;

    for index in 0..MANY_MESSAGES {
        world.now_ms = now - (MANY_MESSAGES - index) * MINUTE_MS;
        let author = (FIRST_USER + index.unsigned_abs() % 12).to_string();
        let message = world.compose(
            &channel,
            &author,
            &format!("Message {index} of a busy channel"),
        );
        world.insert(message);
    }

    world.now_ms = now;
    world.read_everything();
}

fn writable(world: &World) -> Option<String> {
    let fitting = |id: &&String| {
        world.channels.get(*id).is_some_and(|channel| {
            channel["type"] == TEXT && world.permissions(&world.me, id) & SEND_MESSAGES != 0
        })
    };

    world
        .order
        .iter()
        .filter(fitting)
        .find(|id| {
            world
                .channels
                .get(*id)
                .is_some_and(|channel| channel["name"] == "chat")
        })
        .or_else(|| world.order.iter().find(fitting))
        .cloned()
}

fn moderator(world: &mut World) {
    let me = world.me.clone();
    let Some(guild) = world.guilds.get_mut(SERVER_ID) else {
        return;
    };
    guild.roles.insert(
        MODERATOR_ROLE.to_owned(),
        json!({
            "id": MODERATOR_ROLE, "name": "Moderator", "color": 0x2E_CC71, "hoist": true, "position": 50,
            "permissions": ((EVERYTHING & !(1 << 3)) | MODERATE_MEMBERS | MANAGE_MESSAGES).to_string(),
            "managed": false, "mentionable": true, "icon": null, "unicode_emoji": null, "flags": 0,
        }),
    );

    if let Some(roles) = guild
        .members
        .get_mut(&me)
        .and_then(|member| member["roles"].as_array_mut())
    {
        roles.push(json!(MODERATOR_ROLE));
    }
}

fn blocked(world: &mut World) {
    let me = world.me.clone();
    let busiest = writable(world)
        .and_then(|channel| world.messages.get(&channel))
        .into_iter()
        .flat_map(|messages| messages.values().rev())
        .map(|message| text(&message["author"], "id").to_owned())
        .find(|author| *author != me);

    if let Some(author) = busiest {
        world.set_relationship(&author, Some(BLOCKED));
    }
}

fn locked(world: &mut World) {
    let deny = (MEMBER & !VIEW_CHANNEL).to_string();

    for channel in world
        .channels
        .values_mut()
        .filter(|channel| channel["guild_id"] == SERVER_ID)
    {
        channel["permission_overwrites"] = Value::Array(vec![
            json!({ "id": SERVER_ID, "type": 0, "allow": "0", "deny": deny }),
        ]);
    }
}

impl World {
    pub fn lounge(me: &str, face: Option<&Person>, now_ms: i64) -> World {
        let snapshot: Snapshot =
            serde_json::from_str(include_str!("lounge.json")).unwrap_or_default();

        World::mirroring(&snapshot, me, face, now_ms)
    }
}
