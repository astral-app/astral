use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const UNKNOWN_MEMBER: &str = "\"code\": 10007";
const VIEW_CHANNEL: u64 = 1 << 10;
const SEND_MESSAGES: u64 = 1 << 11;
const READ_MESSAGE_HISTORY: u64 = 1 << 16;
const ADMINISTRATOR: u64 = 1 << 3;
const ROLE_OVERWRITE: u8 = 0;

const TEXT: u8 = 0;
const VOICE: u8 = 2;
const CATEGORY: u8 = 4;
const ANNOUNCEMENT: u8 = 5;
const STAGE: u8 = 13;
const PINNED_POST: u64 = 1 << 1;
const FORUM: u8 = 15;

const JOINED: u8 = 7;
const REPLY: u8 = 19;
const SHOWN_MESSAGES: [u8; 4] = [0, REPLY, 20, 23];

const CDN: &str = "https://cdn.discordapp.com";
const MEDIA: &str = "https://media.discordapp.net";
const VERIFIED_BOT: u64 = 1 << 16;
const DEFAULT_NAME_FONT: u32 = 11;
const MAX_EMBEDS: usize = 4;
const MAX_REACTIONS: usize = 8;

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Role {
    pub id: String,
    pub name: String,
    pub color: u32,
    pub hoist: bool,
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
    pub premium_tier: u8,
    pub description: Option<String>,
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
pub struct Tag {
    pub id: String,
    pub name: String,
    pub emoji_id: Option<String>,
    pub emoji_name: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Channel {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: u8,
    pub name: Option<String>,
    pub topic: Option<String>,
    pub position: i64,
    pub parent_id: Option<String>,
    pub nsfw: bool,
    pub permission_overwrites: Vec<Overwrite>,
    pub last_message_id: Option<String>,
    pub available_tags: Vec<Tag>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Thread {
    pub id: String,
    pub parent_id: Option<String>,
    pub owner_id: Option<String>,
    pub name: String,
    pub message_count: u64,
    pub flags: u64,
    pub last_message_id: Option<String>,
    pub thread_metadata: ThreadState,
    pub applied_tags: Vec<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct ThreadState {
    pub archived: bool,
    pub locked: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ThreadList {
    pub threads: Vec<Thread>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct User {
    pub id: String,
    pub username: String,
    pub global_name: Option<String>,
    pub avatar: Option<String>,
    pub bot: bool,
    pub public_flags: u64,
    pub banner: Option<String>,
    pub accent_color: Option<u32>,
    pub avatar_decoration_data: Option<Asset>,
    pub collectibles: Option<Collectibles>,
    pub primary_guild: Option<PrimaryGuild>,
    pub display_name_styles: Option<NameStyle>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct NameStyle {
    pub font_id: Option<u32>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Asset {
    pub asset: String,
    pub sku_id: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Collectibles {
    pub nameplate: Option<Asset>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct PrimaryGuild {
    pub identity_guild_id: Option<String>,
    pub identity_enabled: Option<bool>,
    pub tag: Option<String>,
    pub badge: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Member {
    pub nick: Option<String>,
    pub avatar: Option<String>,
    pub roles: Vec<String>,
    pub user: Option<User>,
    pub avatar_decoration_data: Option<Asset>,
    pub display_name_styles: Option<NameStyle>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Attachment {
    pub url: String,
    pub filename: String,
    pub content_type: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub description: Option<String>,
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
    #[serde(rename = "type")]
    pub kind: String,
    pub url: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub color: Option<u32>,
    pub provider: Option<EmbedName>,
    pub author: Option<EmbedName>,
    pub image: Option<EmbedImage>,
    pub thumbnail: Option<EmbedImage>,
    pub video: Option<EmbedImage>,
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

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Sticker {
    pub id: String,
    pub format_type: u8,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Message {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: u8,
    pub content: String,
    pub author: User,
    pub edited_timestamp: Option<String>,
    pub mentions: Vec<User>,
    pub attachments: Vec<Attachment>,
    pub embeds: Vec<Embed>,
    pub sticker_items: Vec<Sticker>,
    pub reactions: Vec<Reaction>,
    pub referenced_message: Option<Box<Message>>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Person {
    pub name: String,
    pub avatar: Option<String>,
    pub color: Option<String>,
    pub bot: bool,
    pub tag: Option<ServerTag>,
    #[serde(default)]
    pub decoration: Option<String>,
    #[serde(default)]
    pub styled: bool,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub nameplate: Option<String>,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub accent: Option<String>,
    #[serde(default)]
    pub group: Option<Group>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Group {
    pub name: String,
    pub position: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ServerTag {
    pub name: String,
    pub badge: Option<String>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Profile {
    #[serde(flatten)]
    pub person: Person,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct MirroredServer {
    pub name: String,
    pub icon: Option<String>,
    pub members: u64,
    pub online: u64,
    pub community: bool,
    pub boost_tier: Option<u8>,
    pub about: Option<String>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct MirroredRole {
    pub name: String,
    pub color: Option<String>,
}

#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct MirroredTag {
    pub id: String,
    pub name: String,
    pub emoji: Option<String>,
    pub image: Option<String>,
}

#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct MirroredChannel {
    pub id: String,
    pub name: String,
    pub kind: &'static str,
    pub parent: Option<String>,
    pub topic: Option<String>,
    pub writable: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<MirroredTag>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct MirroredImage {
    pub url: String,
    pub width: u32,
    pub height: u32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub described: bool,
}

#[derive(Serialize, Debug, PartialEq, Default)]
pub struct MirroredEmbed {
    pub kind: String,
    pub url: Option<String>,
    pub provider: Option<String>,
    pub author: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub color: Option<String>,
    pub image: Option<MirroredImage>,
    pub thumbnail: Option<MirroredImage>,
    pub video: Option<MirroredImage>,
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
    pub media: bool,
    pub pictured: bool,
    pub pinged: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct MirroredMessage {
    pub id: String,
    pub author: String,
    pub edited: bool,
    pub joined: bool,
    pub content: String,
    pub reply: Option<MirroredReply>,
    pub images: Vec<MirroredImage>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub videos: Vec<MirroredImage>,
    pub files: Vec<String>,
    pub embeds: Vec<MirroredEmbed>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stickers: Vec<Sticker>,
    pub reactions: Vec<MirroredReaction>,
}

#[derive(Serialize)]
pub struct MirroredThread {
    pub id: String,
    pub name: String,
    pub parent: String,
    pub owner: String,
    pub count: u64,
    pub pinned: bool,
    pub locked: bool,
    pub archived: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub applied: Vec<String>,
}

#[derive(Serialize)]
pub struct Mirror {
    pub synced_at: i64,
    pub server: MirroredServer,
    pub channels: Vec<MirroredChannel>,
    pub people: BTreeMap<String, Person>,
    pub roles: BTreeMap<String, MirroredRole>,
    pub messages: BTreeMap<String, Vec<MirroredMessage>>,
    pub complete: Vec<String>,
    pub threads: Vec<MirroredThread>,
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

pub fn public_forums<'a>(guild: &Guild, channels: &'a [Channel]) -> Vec<&'a Channel> {
    channels
        .iter()
        .filter(|channel| {
            channel.kind == FORUM
                && everyone_sees(guild, channel)
                && everyone_permissions(guild, channel) & READ_MESSAGE_HISTORY != 0
        })
        .collect()
}

pub fn newest_posts(threads: Vec<Thread>, forums: &[&Channel], limit: usize) -> Vec<Thread> {
    let mut posts: Vec<Thread> = threads
        .into_iter()
        .filter(|thread| {
            forums
                .iter()
                .any(|forum| thread.parent_id.as_deref() == Some(forum.id.as_str()))
        })
        .collect();
    posts.sort_by_key(|thread| {
        let newest: u64 = thread
            .last_message_id
            .as_ref()
            .unwrap_or(&thread.id)
            .parse()
            .unwrap_or_default();

        (
            thread.flags & PINNED_POST == 0,
            thread.thread_metadata.archived,
            std::cmp::Reverse(newest),
        )
    });
    posts.dedup_by(|left, right| left.id == right.id);
    posts.truncate(limit);

    posts
}

pub fn mirrored_post(thread: &Thread) -> MirroredThread {
    MirroredThread {
        id: thread.id.clone(),
        name: thread.name.clone(),
        parent: thread.parent_id.clone().unwrap_or_default(),
        owner: thread.owner_id.clone().unwrap_or_default(),
        count: thread.message_count,
        pinned: thread.flags & PINNED_POST != 0,
        locked: thread.thread_metadata.locked,
        archived: thread.thread_metadata.archived,
        applied: thread.applied_tags.clone(),
    }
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

fn mirrored_tag(tag: &Tag) -> MirroredTag {
    MirroredTag {
        id: tag.id.clone(),
        name: tag.name.clone(),
        emoji: tag.emoji_name.clone().filter(|_| tag.emoji_id.is_none()),
        image: tag
            .emoji_id
            .as_ref()
            .map(|id| format!("{CDN}/emojis/{id}.webp?size=48")),
    }
}

fn mirrored(guild: &Guild, channel: &Channel) -> Option<MirroredChannel> {
    Some(MirroredChannel {
        id: channel.id.clone(),
        name: channel.name.clone().unwrap_or_default(),
        kind: kind_name(channel.kind)?,
        parent: channel.parent_id.clone(),
        topic: channel.topic.clone().filter(|topic| !topic.is_empty()),
        writable: everyone_permissions(guild, channel) & SEND_MESSAGES != 0,
        tags: channel.available_tags.iter().map(mirrored_tag).collect(),
    })
}

fn in_order<'a>(
    guild: &Guild,
    channels: impl Iterator<Item = &'a Channel>,
) -> Vec<MirroredChannel> {
    let mut sorted: Vec<&Channel> = channels.collect();
    sorted.sort_by_key(|channel| {
        (
            matches!(channel.kind, VOICE | STAGE),
            channel.position,
            channel.id.len(),
            channel.id.clone(),
        )
    });
    sorted
        .into_iter()
        .filter_map(|channel| mirrored(guild, channel))
        .collect()
}

pub fn channel_list(guild: &Guild, channels: &[Channel]) -> Vec<MirroredChannel> {
    let seen: Vec<&Channel> = channels
        .iter()
        .filter(|channel| channel.kind != CATEGORY && everyone_sees(guild, channel))
        .collect();
    let under = |parent: Option<&str>| {
        in_order(
            guild,
            seen.iter()
                .copied()
                .filter(|channel| channel.parent_id.as_deref() == parent),
        )
    };
    let mut listed = under(None);

    for category in in_order(
        guild,
        channels.iter().filter(|channel| channel.kind == CATEGORY),
    ) {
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
        boost_tier: Some(guild.premium_tier),
        about: guild.description.clone(),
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
        tag: user.primary_guild.as_ref().and_then(server_tag),
        decoration: member
            .and_then(|member| member.avatar_decoration_data.as_ref())
            .or(user.avatar_decoration_data.as_ref())
            .map(decoration),
        styled: member
            .and_then(|member| member.display_name_styles.as_ref())
            .or(user.display_name_styles.as_ref())
            .and_then(|style| style.font_id)
            .is_some_and(|font| font != DEFAULT_NAME_FONT),
        verified: user.public_flags & VERIFIED_BOT != 0,
        nameplate: user
            .collectibles
            .as_ref()
            .and_then(|worn| worn.nameplate.as_ref())
            .map(|worn| format!("{MEDIA}/assets/collectibles/{}static.png", worn.asset)),
        username: user.username.clone(),
        banner: user
            .banner
            .as_ref()
            .map(|hash| format!("{CDN}/banners/{}/{hash}.webp?size=480", user.id)),
        accent: user.accent_color.map(hex),
        group: member.and_then(|member| {
            guild
                .roles
                .iter()
                .filter(|role| role.hoist && member.roles.contains(&role.id))
                .max_by_key(|role| role.position)
                .map(|role| Group {
                    name: role.name.clone(),
                    position: role.position,
                })
        }),
    }
}

fn decoration(worn: &Asset) -> String {
    format!(
        "{CDN}/avatar-decoration-presets/{}.png?size=160&passthrough=false",
        worn.asset
    )
}

fn server_tag(worn: &PrimaryGuild) -> Option<ServerTag> {
    let name = worn.tag.clone().filter(|tag| !tag.is_empty())?;
    let guild = worn.identity_guild_id.as_ref()?;

    (worn.identity_enabled == Some(true)).then(|| ServerTag {
        name,
        badge: worn
            .badge
            .as_ref()
            .map(|hash| format!("{CDN}/guild-tag-badges/{guild}/{hash}.png?size=32")),
    })
}

pub fn profile(guild: &Guild, user: &User, member: Option<&Member>) -> Profile {
    Profile {
        person: person(guild, user, member),
    }
}

fn picture(url: &str, width: Option<u32>, height: Option<u32>) -> Option<MirroredImage> {
    Some(MirroredImage {
        url: url.to_owned(),
        width: width.filter(|width| *width > 0)?,
        height: height.filter(|height| *height > 0)?,
        described: false,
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
        kind: embed.kind.clone(),
        url: embed.url.clone(),
        provider: named(&embed.provider),
        author: named(&embed.author),
        title: embed.title.clone(),
        description: embed.description.clone(),
        color: embed.color.map(hex),
        image: embed_picture(embed.image.as_ref()),
        thumbnail: embed_picture(embed.thumbnail.as_ref()),
        video: embed_picture(embed.video.as_ref()),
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

pub fn mentioned_roles<'a>(
    guild: &Guild,
    messages: impl Iterator<Item = &'a Message> + Clone,
) -> BTreeMap<String, MirroredRole> {
    guild
        .roles
        .iter()
        .filter(|role| {
            let mention = format!("<@&{}>", role.id);
            messages
                .clone()
                .any(|message| message.content.contains(&mention))
        })
        .map(|role| {
            let shown = MirroredRole {
                name: role.name.clone(),
                color: (role.color != 0).then(|| hex(role.color)),
            };

            (role.id.clone(), shown)
        })
        .collect()
}

fn is_picture(attachment: &Attachment) -> bool {
    attachment
        .content_type
        .as_deref()
        .is_some_and(|kind| kind.starts_with("image/"))
}

fn shown_attachment(attachment: &Attachment) -> Option<MirroredImage> {
    picture(&attachment.url, attachment.width, attachment.height).map(|shown| MirroredImage {
        described: attachment.description.is_some(),
        ..shown
    })
}

fn video(attachment: &Attachment) -> Option<MirroredImage> {
    attachment
        .content_type
        .as_deref()
        .filter(|kind| kind.starts_with("video/"))
        .and_then(|_| shown_attachment(attachment))
}

fn is_only_media(message: &Message) -> bool {
    let link = message.content.trim();
    let attached = !message.attachments.is_empty() || !message.sticker_items.is_empty();
    let shown = message.embeds.iter().any(|embed| {
        matches!(embed.kind.as_str(), "gifv" | "image") && embed.url.as_deref() == Some(link)
    });

    (link.is_empty() && attached) || shown
}

pub fn message(message: &Message) -> Option<MirroredMessage> {
    let joined = message.kind == JOINED;

    if !joined && !SHOWN_MESSAGES.contains(&message.kind) {
        return None;
    }

    let reply = (message.kind == REPLY).then_some(message.referenced_message.as_deref());

    Some(MirroredMessage {
        id: message.id.clone(),
        author: message.author.id.clone(),
        edited: message.edited_timestamp.is_some(),
        joined,
        content: message.content.clone(),
        reply: reply.flatten().map(|replied| MirroredReply {
            author: replied.author.id.clone(),
            content: replied.content.clone(),
            media: is_only_media(replied),
            pictured: !replied.attachments.is_empty() || !replied.embeds.is_empty(),
            pinged: message
                .mentions
                .iter()
                .any(|user| user.id == replied.author.id),
        }),
        images: message
            .attachments
            .iter()
            .filter(|attachment| is_picture(attachment))
            .filter_map(shown_attachment)
            .collect(),
        videos: message.attachments.iter().filter_map(video).collect(),
        files: message
            .attachments
            .iter()
            .filter(|attachment| !is_picture(attachment) && video(attachment).is_none())
            .map(|attachment| attachment.filename.clone())
            .collect(),
        embeds: message.embeds.iter().take(MAX_EMBEDS).map(embed).collect(),
        stickers: message.sticker_items.clone(),
        reactions: message
            .reactions
            .iter()
            .take(MAX_REACTIONS)
            .filter_map(reaction)
            .collect(),
    })
}

/// Whether Discord said the person isn't in the server, which stays true long enough not to ask again at once.
pub fn has_left(error: &str) -> bool {
    error.contains(UNKNOWN_MEMBER)
}
