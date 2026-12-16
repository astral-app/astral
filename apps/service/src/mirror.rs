use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const VIEW_CHANNEL: u64 = 1 << 10;
const READ_MESSAGE_HISTORY: u64 = 1 << 16;
const ADMINISTRATOR: u64 = 1 << 3;
const ROLE_OVERWRITE: u8 = 0;

const TEXT: u8 = 0;
const VOICE: u8 = 2;
const CATEGORY: u8 = 4;
const ANNOUNCEMENT: u8 = 5;
const STAGE: u8 = 13;
const FORUM: u8 = 15;

const JOINED: u8 = 7;
const REPLY: u8 = 19;
const SHOWN_MESSAGES: [u8; 4] = [0, REPLY, 20, 23];

const CDN: &str = "https://cdn.discordapp.com";
const MAX_EMBEDS: usize = 4;
const MAX_REACTIONS: usize = 8;

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Role {
    pub id: String,
    pub name: String,
    pub color: u32,
    pub position: i64,
    pub permissions: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Guild {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub features: Vec<String>,
    pub roles: Vec<Role>,
    pub approximate_member_count: u64,
    pub approximate_presence_count: u64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Overwrite {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: u8,
    pub allow: String,
    pub deny: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Channel {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: u8,
    pub name: Option<String>,
    pub position: i64,
    pub parent_id: Option<String>,
    pub nsfw: bool,
    pub permission_overwrites: Vec<Overwrite>,
    pub last_message_id: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct User {
    pub id: String,
    pub username: String,
    pub global_name: Option<String>,
    pub avatar: Option<String>,
    pub bot: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Member {
    pub nick: Option<String>,
    pub avatar: Option<String>,
    pub roles: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Attachment {
    pub url: String,
    pub filename: String,
    pub content_type: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct EmbedImage {
    pub proxy_url: Option<String>,
    pub url: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct EmbedName {
    pub name: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Embed {
    pub title: Option<String>,
    pub description: Option<String>,
    pub color: Option<u32>,
    pub provider: Option<EmbedName>,
    pub author: Option<EmbedName>,
    pub image: Option<EmbedImage>,
    pub thumbnail: Option<EmbedImage>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Emoji {
    pub id: Option<String>,
    pub name: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Reaction {
    pub count: u64,
    pub emoji: Emoji,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Message {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: u8,
    pub content: String,
    pub author: User,
    pub timestamp: String,
    pub edited_timestamp: Option<String>,
    pub mentions: Vec<User>,
    pub attachments: Vec<Attachment>,
    pub embeds: Vec<Embed>,
    pub reactions: Vec<Reaction>,
    pub referenced_message: Option<Box<Message>>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Person {
    pub name: String,
    pub avatar: Option<String>,
    pub color: Option<String>,
    pub bot: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct MirroredServer {
    pub name: String,
    pub icon: Option<String>,
    pub members: u64,
    pub online: u64,
    pub community: bool,
}

#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct MirroredChannel {
    pub id: String,
    pub name: String,
    pub kind: &'static str,
    pub parent: Option<String>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct MirroredImage {
    pub url: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Serialize, Debug, PartialEq, Default)]
pub struct MirroredEmbed {
    pub provider: Option<String>,
    pub author: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub color: Option<String>,
    pub image: Option<MirroredImage>,
    pub thumbnail: Option<MirroredImage>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct MirroredReaction {
    pub emoji: String,
    pub image: Option<String>,
    pub count: u64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct MirroredReply {
    pub author: String,
    pub content: String,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct MirroredMessage {
    pub id: String,
    pub author: String,
    pub sent: String,
    pub edited: bool,
    pub joined: bool,
    pub content: String,
    pub reply: Option<MirroredReply>,
    pub images: Vec<MirroredImage>,
    pub files: Vec<String>,
    pub embeds: Vec<MirroredEmbed>,
    pub reactions: Vec<MirroredReaction>,
}

#[derive(Serialize)]
pub struct Mirror {
    pub synced_at: i64,
    pub server: MirroredServer,
    pub channels: Vec<MirroredChannel>,
    pub people: BTreeMap<String, Person>,
    pub messages: BTreeMap<String, Vec<MirroredMessage>>,
}

fn bits(text: &str) -> u64 {
    text.parse().unwrap_or(0)
}

pub fn everyone_permissions(guild: &Guild, channel: &Channel) -> u64 {
    let base = guild
        .roles
        .iter()
        .find(|role| role.id == guild.id)
        .map_or(0, |role| bits(&role.permissions));

    if base & ADMINISTRATOR != 0 {
        return u64::MAX;
    }

    channel
        .permission_overwrites
        .iter()
        .find(|overwrite| overwrite.kind == ROLE_OVERWRITE && overwrite.id == guild.id)
        .map_or(base, |overwrite| {
            base & !bits(&overwrite.deny) | bits(&overwrite.allow)
        })
}

pub fn everyone_sees(guild: &Guild, channel: &Channel) -> bool {
    !channel.nsfw && everyone_permissions(guild, channel) & VIEW_CHANNEL != 0
}

pub fn everyone_reads(guild: &Guild, channel: &Channel) -> bool {
    matches!(channel.kind, TEXT | ANNOUNCEMENT)
        && everyone_sees(guild, channel)
        && everyone_permissions(guild, channel) & READ_MESSAGE_HISTORY != 0
}

fn kind_name(kind: u8) -> Option<&'static str> {
    match kind {
        TEXT => Some("text"),
        ANNOUNCEMENT => Some("announcement"),
        VOICE => Some("voice"),
        STAGE => Some("stage"),
        FORUM => Some("forum"),
        CATEGORY => Some("category"),
        _ => None,
    }
}

fn mirrored(channel: &Channel) -> Option<MirroredChannel> {
    Some(MirroredChannel {
        id: channel.id.clone(),
        name: channel.name.clone().unwrap_or_default(),
        kind: kind_name(channel.kind)?,
        parent: channel.parent_id.clone(),
    })
}

fn in_order<'a>(channels: impl Iterator<Item = &'a Channel>) -> Vec<MirroredChannel> {
    let mut sorted: Vec<&Channel> = channels.collect();
    sorted.sort_by_key(|channel| {
        (
            matches!(channel.kind, VOICE | STAGE),
            channel.position,
            channel.id.len(),
            channel.id.clone(),
        )
    });
    sorted.into_iter().filter_map(mirrored).collect()
}

pub fn channel_list(guild: &Guild, channels: &[Channel]) -> Vec<MirroredChannel> {
    let seen: Vec<&Channel> = channels
        .iter()
        .filter(|channel| channel.kind != CATEGORY && everyone_sees(guild, channel))
        .collect();
    let under = |parent: Option<&str>| {
        in_order(
            seen.iter()
                .copied()
                .filter(|channel| channel.parent_id.as_deref() == parent),
        )
    };
    let mut listed = under(None);

    for category in in_order(channels.iter().filter(|channel| channel.kind == CATEGORY)) {
        let held = under(Some(&category.id));

        if !held.is_empty() {
            listed.push(category);
            listed.extend(held);
        }
    }

    listed
}

fn hex(color: u32) -> String {
    format!("#{color:06x}")
}

pub fn server(guild: &Guild) -> MirroredServer {
    MirroredServer {
        name: guild.name.clone(),
        icon: guild
            .icon
            .as_ref()
            .map(|icon| format!("{CDN}/icons/{}/{icon}.webp?size=128", guild.id)),
        members: guild.approximate_member_count,
        online: guild.approximate_presence_count,
        community: guild.features.iter().any(|feature| feature == "COMMUNITY"),
    }
}

pub fn person(guild: &Guild, user: &User, member: Option<&Member>) -> Person {
    let nick = member.and_then(|member| member.nick.clone());
    let own = user
        .avatar
        .as_ref()
        .map(|hash| format!("{CDN}/avatars/{}/{hash}.webp?size=80", user.id));
    let here = member
        .and_then(|member| member.avatar.as_ref())
        .map(|hash| {
            format!(
                "{CDN}/guilds/{}/users/{}/avatars/{hash}.webp?size=80",
                guild.id, user.id
            )
        });
    let color = member.and_then(|member| {
        guild
            .roles
            .iter()
            .filter(|role| role.color != 0 && member.roles.contains(&role.id))
            .max_by_key(|role| role.position)
            .map(|role| hex(role.color))
    });

    Person {
        name: nick
            .or_else(|| user.global_name.clone())
            .unwrap_or_else(|| user.username.clone()),
        avatar: here.or(own),
        color,
        bot: user.bot,
    }
}

fn name_of(users: &[User], id: &str) -> Option<String> {
    users.iter().find(|user| user.id == id).map(|user| {
        user.global_name
            .clone()
            .unwrap_or_else(|| user.username.clone())
    })
}

fn mention(inside: &str, message: &Message, guild: &Guild, channels: &[Channel]) -> Option<String> {
    if let Some(id) = inside.strip_prefix("@&") {
        return guild
            .roles
            .iter()
            .find(|role| role.id == id)
            .map(|role| format!("@{}", role.name));
    }

    if let Some(id) = inside.strip_prefix('@') {
        let id = id.trim_start_matches('!');
        let name = name_of(&message.mentions, id).unwrap_or_else(|| "unknown-user".to_owned());

        return Some(format!("@{name}"));
    }

    let id = inside.strip_prefix('#')?;
    let name = channels
        .iter()
        .find(|channel| channel.id == id && everyone_sees(guild, channel))
        .and_then(|channel| channel.name.clone())
        .unwrap_or_else(|| "No Access".to_owned());

    Some(format!("#{name}"))
}

pub fn readable(text: &str, message: &Message, guild: &Guild, channels: &[Channel]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];

        let resolved = rest
            .find('>')
            .and_then(|end| Some((end, mention(&rest[1..end], message, guild, channels)?)));

        if let Some((end, name)) = resolved {
            out.push_str(&format!("<{name}>"));
            rest = &rest[end + 1..];
        } else {
            out.push('<');
            rest = &rest[1..];
        }
    }

    out.push_str(rest);
    out
}

fn picture(url: &str, width: Option<u32>, height: Option<u32>) -> Option<MirroredImage> {
    Some(MirroredImage {
        url: url.to_owned(),
        width: width.filter(|width| *width > 0)?,
        height: height.filter(|height| *height > 0)?,
    })
}

fn embed_picture(image: Option<&EmbedImage>) -> Option<MirroredImage> {
    let image = image?;

    picture(
        image.proxy_url.as_deref().unwrap_or(&image.url),
        image.width,
        image.height,
    )
}

fn embed(embed: &Embed) -> MirroredEmbed {
    let named = |name: &Option<EmbedName>| name.as_ref().map(|name| name.name.clone());

    MirroredEmbed {
        provider: named(&embed.provider),
        author: named(&embed.author),
        title: embed.title.clone(),
        description: embed.description.clone(),
        color: embed.color.map(hex),
        image: embed_picture(embed.image.as_ref()),
        thumbnail: embed_picture(embed.thumbnail.as_ref()),
    }
}

fn reaction(reaction: &Reaction) -> Option<MirroredReaction> {
    let name = reaction.emoji.name.clone()?;

    Some(MirroredReaction {
        emoji: name,
        image: reaction
            .emoji
            .id
            .as_ref()
            .map(|id| format!("{CDN}/emojis/{id}.webp?size=48")),
        count: reaction.count,
    })
}

pub fn message(
    message: &Message,
    guild: &Guild,
    channels: &[Channel],
    person_key: impl Fn(&str) -> String,
) -> Option<MirroredMessage> {
    let joined = message.kind == JOINED;

    if !joined && !SHOWN_MESSAGES.contains(&message.kind) {
        return None;
    }

    let is_picture = |attachment: &&Attachment| {
        attachment
            .content_type
            .as_deref()
            .is_some_and(|kind| kind.starts_with("image/"))
    };
    let reply = (message.kind == REPLY).then_some(message.referenced_message.as_deref());

    Some(MirroredMessage {
        id: message.id.clone(),
        author: person_key(&message.author.id),
        sent: message.timestamp.clone(),
        edited: message.edited_timestamp.is_some(),
        joined,
        content: readable(&message.content, message, guild, channels),
        reply: reply.flatten().map(|replied| MirroredReply {
            author: person_key(&replied.author.id),
            content: readable(&replied.content, replied, guild, channels),
        }),
        images: message
            .attachments
            .iter()
            .filter(is_picture)
            .filter_map(|image| picture(&image.url, image.width, image.height))
            .collect(),
        files: message
            .attachments
            .iter()
            .filter(|attachment| !is_picture(attachment))
            .map(|attachment| attachment.filename.clone())
            .collect(),
        embeds: message.embeds.iter().take(MAX_EMBEDS).map(embed).collect(),
        reactions: message
            .reactions
            .iter()
            .take(MAX_REACTIONS)
            .filter_map(reaction)
            .collect(),
    })
}
