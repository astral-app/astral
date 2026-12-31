use std::collections::BTreeMap;

use astral_mirror::{
    Beside, BotContainer, BotMenu, BotPart, BotSection, Button, Channel, ChoiceOption, ControlRow,
    Direct, Divider, Embed, EmbedField, File, Friend, Group, InVoice, ME, MediaItem, Message,
    Notice, Person, Picture, Poll, PollAnswer, Reaction, Reply, Role, SERVER_ID, Server, ServerTag,
    Snapshot, Sticker, Tag, Thread, Unsent, Used, Voice, avatar_uri, channel_icon, emoji_picture,
};

use astral_base::base64::decode_base64;

use astral_base::interactions::{
    CHANNEL_MENU, EPHEMERAL, MENTION_MENU, PERSON_MENU, ROLE_MENU, ROW, TEXT_MENU,
};

use serde_json::{Value, json};

use crate::bots::THINKING;
use crate::contents::VOICE_MESSAGE;
use crate::ids;
use crate::permissions::{MANAGE_THREADS, MEMBER, SEND_IN_THREADS, SEND_MESSAGES, VIEW_CHANNEL};
use crate::polls;

use crate::state::{
    ANNOUNCEMENT, CATEGORY, FORUM, FRIEND, Guild, PUBLIC_THREAD, REQUESTED, TEXT, VOICE, World,
    is_thread, text,
};

const TAG_PICTURES: &str = "https://cdn.discordapp.com/emojis/";
const TAG_PICTURE_SIZE: &str = ".webp?size=48";
const DECORATIONS: &str = "https://cdn.discordapp.com/avatar-decoration-presets/";
const NAMEPLATES: &str = "https://cdn.discordapp.com/assets/collectibles/";
const VERIFIED_BOT: u64 = 1 << 16;
const CALLED: u64 = 3;
const MINUTE_MS: i64 = 60_000;
const STAGE: u64 = 13;
const CUSTOM_STATUS: u64 = 4;
const DEFAULT_AVATARS: u64 = 6;
const SPOILER_NAME: &str = "SPOILER_";
const PINNED: u64 = 1 << 1;
pub(crate) const JOINED: u64 = 7;
pub(crate) const BOOSTED: u64 = 8;
const REPLY: u64 = 19;
const BUTTON: u64 = 2;
const SECTION: u64 = 9;
const WORDS: u64 = 10;
const THUMBNAIL: u64 = 11;
const GALLERY: u64 = 12;
const FILE: u64 = 13;
const SEPARATOR: u64 = 14;
const CONTAINER: u64 = 17;
const LARGE: u64 = 2;
const UNKNOWN_SIDE: u32 = 300;
const ROLE_ICON: &str = "res://ic_mana_shield_user";
pub(crate) const PIN_NOTICE: u64 = 6;
pub(crate) const THREAD_NOTICE: u64 = 18;
pub(crate) const THREAD_STARTER: u64 = 21;
const OWNER: &str = "1575508337838006283";
const FIRST_ROLE: u64 = 1_575_508_337_900_000_000;
const JOINED_AT: &str = "2026-11-01T12:00:00.000000+00:00";

const KINDS: [(&str, u64); 8] = [
    ("text", TEXT),
    ("voice", VOICE),
    ("category", CATEGORY),
    ("announcement", ANNOUNCEMENT),
    ("stage", STAGE),
    ("forum", FORUM),
    ("media", 16),
    ("directory", 14),
];

fn hash_in(url: &str) -> Option<&str> {
    let file = url.split('?').next()?.rsplit('/').next()?;

    file.split('.').next()
}

fn color_number(color: Option<&str>) -> u64 {
    color
        .and_then(|color| u64::from_str_radix(color.trim_start_matches('#'), 16).ok())
        .unwrap_or_default()
}

fn color_text(color: u64) -> Option<String> {
    (color != 0).then(|| format!("#{color:06x}"))
}

fn picture_json(picture: &Picture) -> Value {
    json!({
        "url": picture.url,
        "proxy_url": picture.url,
        "width": picture.width,
        "height": picture.height,
    })
}

fn file_name(url: &str) -> &str {
    let path = url.split('?').next().unwrap_or(url);

    path.rsplit('/').next().unwrap_or(path)
}

fn video_type(name: &str) -> &'static str {
    match name.rsplit('.').next().map(str::to_lowercase).as_deref() {
        Some("mov" | "qt") => "video/quicktime",
        Some("webm") => "video/webm",
        _ => "video/mp4",
    }
}

fn picture_of(value: &Value) -> Option<Picture> {
    let url = value["proxy_url"]
        .as_str()
        .filter(|url| !url.is_empty())
        .or_else(|| value["url"].as_str())?;

    let side = |name: &str| {
        value[name]
            .as_u64()
            .and_then(|side| u32::try_from(side).ok())
            .unwrap_or_default()
    };

    Some(Picture {
        url: url.to_owned(),
        width: side("width"),
        height: side("height"),
        described: value["description"]
            .as_str()
            .is_some_and(|description| !description.is_empty()),
        spoiler: value["is_spoiler"] == true || text(value, "filename").starts_with(SPOILER_NAME),
    })
}

fn embed_json(embed: &Embed) -> Value {
    let mut shown = json!({ "type": embed.kind });

    for (name, value) in [
        ("url", embed.url.as_ref()),
        ("title", embed.title.as_ref()),
        ("description", embed.description.as_ref()),
    ] {
        if let Some(value) = value {
            shown[name] = json!(value);
        }
    }

    for (name, key, value, icon) in [
        ("provider", "name", embed.provider.as_ref(), None),
        (
            "author",
            "name",
            embed.author.as_ref(),
            embed.author_icon.as_ref(),
        ),
        (
            "footer",
            "text",
            embed.footer.as_ref(),
            embed.footer_icon.as_ref(),
        ),
    ] {
        if let Some(value) = value {
            shown[name] = json!({ key: value });
        }

        if let Some(icon) = icon {
            shown[name]["icon_url"] = json!(icon);
        }
    }

    if !embed.fields.is_empty() {
        shown["fields"] = embed
            .fields
            .iter()
            .map(
                |field| json!({ "name": field.name, "value": field.value, "inline": field.inline }),
            )
            .collect();
    }

    if let Some(sent) = embed.sent_ms {
        shown["timestamp"] = json!(ids::timestamp(sent));
    }

    for (name, value) in [
        ("image", embed.image.as_ref()),
        ("thumbnail", embed.thumbnail.as_ref()),
        ("video", embed.video.as_ref()),
    ] {
        if let Some(value) = value {
            shown[name] = picture_json(value);
        }
    }

    if embed.color.is_some() {
        shown["color"] = json!(color_number(embed.color.as_deref()));
    }

    shown
}

fn embed_of(value: &Value) -> Embed {
    let own = |name: &str| value[name].as_str().map(str::to_owned);
    let name_of = |name: &str| value[name]["name"].as_str().map(str::to_owned);

    let icon_of = |name: &str| {
        ["proxy_icon_url", "icon_url"]
            .iter()
            .find_map(|key| value[name][*key].as_str())
            .map(str::to_owned)
    };

    Embed {
        kind: own("type").unwrap_or_else(|| "rich".to_owned()),
        url: own("url"),
        provider: name_of("provider"),
        author: name_of("author"),
        author_icon: icon_of("author"),
        title: own("title"),
        description: own("description"),
        color: value["color"].as_u64().and_then(color_text),
        fields: value["fields"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|field| EmbedField {
                name: text(field, "name").to_owned(),
                value: text(field, "value").to_owned(),
                inline: field["inline"] == true,
            })
            .collect(),
        footer: value["footer"]["text"].as_str().map(str::to_owned),
        footer_icon: icon_of("footer"),
        sent_ms: value["timestamp"].as_str().map(ids::moment),
        image: picture_of(&value["image"]),
        thumbnail: picture_of(&value["thumbnail"]),
        video: picture_of(&value["video"]),
    }
}

fn voice_of(message: &Value) -> Option<Voice> {
    let recording = &message["attachments"][0];

    has_flag(message, VOICE_MESSAGE).then(|| Voice {
        url: text(recording, "url").to_owned(),
        seconds: recording["duration_secs"].as_f64().unwrap_or_default(),
        levels: decode_base64(text(recording, "waveform")).unwrap_or_default(),
    })
}

pub(crate) fn has_flag(message: &Value, flag: u64) -> bool {
    message["flags"].as_u64().unwrap_or_default() & flag != 0
}

fn icon_of(emoji: &Value) -> String {
    let name = text(emoji, "name");

    match emoji["id"].as_str() {
        Some(id) => format!("{TAG_PICTURES}{id}{TAG_PICTURE_SIZE}"),
        None if name.is_empty() => String::new(),
        None => emoji_picture(name),
    }
}

fn number_of(part: &Value, name: &str, otherwise: usize) -> usize {
    part[name]
        .as_u64()
        .and_then(|number| usize::try_from(number).ok())
        .unwrap_or(otherwise)
}

fn listed(part: &Value) -> impl Iterator<Item = &Value> {
    part["components"].as_array().into_iter().flatten()
}

fn button_of(part: &Value) -> Button {
    Button {
        id: text(part, "custom_id").to_owned(),
        label: text(part, "label").to_owned(),
        style: part["style"]
            .as_u64()
            .and_then(|style| u8::try_from(style).ok())
            .unwrap_or_default(),
        url: part["url"].as_str().map(str::to_owned),
        icon: icon_of(&part["emoji"]),
        disabled: part["disabled"] == true,
    }
}

fn written_option(option: &Value) -> ChoiceOption {
    ChoiceOption {
        id: text(option, "value").to_owned(),
        name: text(option, "label").to_owned(),
        icon: icon_of(&option["emoji"]),
        detail: text(option, "description").to_owned(),
    }
}

fn media_of(item: &Value) -> Option<MediaItem> {
    let media = &item["media"];
    let shown = picture_of(media)?;
    let side = |side: u32| if side == 0 { UNKNOWN_SIDE } else { side };

    Some(MediaItem {
        is_video: text(media, "content_type").starts_with("video/"),
        picture: Picture {
            width: side(shown.width),
            height: side(shown.height),
            described: !text(item, "description").is_empty(),
            spoiler: item["spoiler"] == true,
            ..shown
        },
    })
}

fn beside_of(part: &Value) -> Option<Beside> {
    match part["type"].as_u64()? {
        BUTTON => Some(Beside::Button(button_of(part))),
        THUMBNAIL => media_of(part).map(|item| Beside::Picture(item.picture)),
        _ => None,
    }
}

fn section_of(part: &Value) -> BotSection {
    BotSection {
        texts: listed(part)
            .map(|line| text(line, "content").to_owned())
            .collect(),
        beside: beside_of(&part["accessory"]),
    }
}

fn file_of(part: &Value) -> File {
    let named = text(&part["file"], "url")
        .split('?')
        .next()
        .and_then(|url| url.rsplit('/').next())
        .unwrap_or_default();

    File {
        name: part["name"].as_str().unwrap_or(named).to_owned(),
        bytes: part["size"].as_u64().unwrap_or_default(),
    }
}

impl World {
    fn people_in(&self, channel: &str) -> Vec<String> {
        let guild = self.guild_of(channel);

        if let Some(guild) = guild.and_then(|guild| self.guilds.get(&guild)) {
            return guild.members.keys().cloned().collect();
        }

        self.channels
            .get(channel)
            .and_then(|channel| channel["recipient_ids"].as_array())
            .into_iter()
            .flatten()
            .filter_map(|person| person.as_str().map(str::to_owned))
            .chain([self.me.clone()])
            .collect()
    }

    fn person_options(&self, channel: &str) -> Vec<ChoiceOption> {
        self.people_in(channel)
            .iter()
            .map(|id| {
                let person = self.person(id);

                ChoiceOption {
                    id: id.clone(),
                    icon: avatar_uri(&person).to_owned(),
                    name: person.name,
                    detail: person.username,
                }
            })
            .collect()
    }

    fn role_options(&self, guild: &str) -> Vec<ChoiceOption> {
        let roles = self
            .guilds
            .get(guild)
            .into_iter()
            .flat_map(|guild| &guild.roles);

        roles
            .filter(|(id, _)| *id != guild)
            .map(|(id, role)| ChoiceOption {
                id: id.clone(),
                name: text(role, "name").to_owned(),
                icon: ROLE_ICON.to_owned(),
                detail: String::new(),
            })
            .collect()
    }

    fn channel_options(&self, guild: &str, kinds: &Value) -> Vec<ChoiceOption> {
        let is_offered = |kind: &Value| {
            kinds
                .as_array()
                .is_none_or(|kinds| kinds.is_empty() || kinds.contains(kind))
        };

        self.channels
            .values()
            .filter(|channel| channel["guild_id"] == guild && is_offered(&channel["type"]))
            .map(|channel| {
                let shown = self.shown_channel(channel);

                ChoiceOption {
                    id: shown.id.clone(),
                    icon: format!("res://{}", channel_icon(&shown)),
                    name: shown.name,
                    detail: String::new(),
                }
            })
            .collect()
    }

    fn menu_of(&self, part: &Value, channel: &str) -> Option<BotMenu> {
        let kind = part["type"].as_u64()?;
        let guild = self.guild_of(channel).unwrap_or_default();

        let options = match kind {
            TEXT_MENU => part["options"]
                .as_array()
                .into_iter()
                .flatten()
                .map(written_option)
                .collect(),
            PERSON_MENU => self.person_options(channel),
            ROLE_MENU => self.role_options(&guild),
            MENTION_MENU => [self.person_options(channel), self.role_options(&guild)].concat(),
            CHANNEL_MENU => self.channel_options(&guild, &part["channel_types"]),
            _ => return None,
        };

        let written = part["options"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|option| option["default"] == true)
            .map(|option| text(option, "value").to_owned());
        let named = part["default_values"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|picked| text(picked, "id").to_owned());

        Some(BotMenu {
            id: text(part, "custom_id").to_owned(),
            kind,
            placeholder: part["placeholder"]
                .as_str()
                .unwrap_or("Make a selection")
                .to_owned(),
            picked: written.chain(named).collect(),
            least: number_of(part, "min_values", 1),
            most: number_of(part, "max_values", 1),
            disabled: part["disabled"] == true,
            options,
        })
    }

    fn part_of(&self, part: &Value, channel: &str) -> Option<BotPart> {
        Some(match part["type"].as_u64()? {
            ROW => BotPart::Controls(ControlRow {
                buttons: listed(part)
                    .filter(|part| part["type"] == BUTTON)
                    .map(button_of)
                    .collect(),
                menu: listed(part).find_map(|part| self.menu_of(part, channel)),
            }),
            SECTION => BotPart::Section(section_of(part)),
            WORDS => BotPart::Words(text(part, "content").to_owned()),
            GALLERY => BotPart::Pictures(
                part["items"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(media_of)
                    .collect(),
            ),
            FILE => BotPart::File(file_of(part)),
            SEPARATOR => BotPart::Divider(Divider {
                is_drawn: part["divider"] != false,
                is_large: part["spacing"] == LARGE,
            }),
            CONTAINER => BotPart::Container(BotContainer {
                color: part["accent_color"].as_u64().and_then(color_text),
                is_spoiler: part["spoiler"] == true,
                parts: self.parts_of(part, channel),
            }),
            _ => return None,
        })
    }

    fn parts_of(&self, holder: &Value, channel: &str) -> Vec<BotPart> {
        listed(holder)
            .filter_map(|part| self.part_of(part, channel))
            .collect()
    }
}

fn unsent_of(message: &Value) -> Option<Unsent> {
    message["unsent"]["failed"].as_bool().map(|failed| {
        if failed {
            Unsent::Failed
        } else {
            Unsent::Sending
        }
    })
}

fn poll_of(message: &Value) -> Option<Poll> {
    let poll = &message["poll"];
    let counts = poll["results"]["answer_counts"].as_array();

    let counted = |id: u64| {
        counts
            .into_iter()
            .flatten()
            .find(|counted| counted["id"] == id)
    };

    let total: u64 = counts
        .into_iter()
        .flatten()
        .filter_map(|counted| counted["count"].as_u64())
        .sum();
    let answers = polls::answers(message)
        .into_iter()
        .zip(poll["answers"].as_array().into_iter().flatten())
        .map(|(id, answer)| {
            let votes = counted(id)
                .and_then(|counted| counted["count"].as_u64())
                .unwrap_or_default();

            PollAnswer {
                id,
                text: text(&answer["poll_media"], "text").to_owned(),
                icon: icon_of(&answer["poll_media"]["emoji"]),
                votes,
                percent: polls::share(votes, total),
                voted: counted(id).is_some_and(|counted| counted["me_voted"] == true),
            }
        })
        .collect();

    poll.is_object().then(|| Poll {
        question: text(&poll["question"], "text").to_owned(),
        answers,
        takes_several: poll["allow_multiselect"] == true,
        ends_ms: ids::moment(text(poll, "expiry")),
        is_closed: !polls::is_open(message),
    })
}

fn closed_poll(message: &Value) -> Notice {
    let result = polls::result_of(message);

    let said = |name: &str| {
        result
            .get(name)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };

    let votes = |name: &str| said(name).parse().unwrap_or_default();
    let winner = said("victor_answer_text");
    let share = polls::share(votes("victor_answer_votes"), votes("total_votes"));

    Notice::Poll(
        text(&message["message_reference"], "message_id").to_owned(),
        said("poll_question_text"),
        if winner.is_empty() {
            winner
        } else {
            format!("\u{201c}{winner}\u{201d} ({share}%)")
        },
    )
}

fn emoji_json(reaction: &Reaction) -> Value {
    let id = reaction
        .image
        .as_deref()
        .filter(|url| url.contains("/emojis/"))
        .and_then(hash_in);

    json!({ "name": reaction.emoji, "id": id, "animated": false })
}

fn reaction_of(value: &Value) -> Reaction {
    Reaction {
        mine: value["me"] == true,
        emoji: text(&value["emoji"], "name").to_owned(),
        image: value["emoji"]["id"]
            .as_str()
            .map(|id| format!("https://cdn.discordapp.com/emojis/{id}.webp?size=48")),
        count: value["count"].as_u64().unwrap_or_default(),
    }
}

pub(crate) fn user_json(id: &str, person: &Person) -> Value {
    let mut user = World::user(id, &person.name);

    if !person.username.is_empty() {
        user["username"] = json!(person.username);
    }

    user["avatar"] = json!(person.avatar.as_deref().and_then(hash_in));
    user["banner"] = json!(person.banner.as_deref().and_then(hash_in));
    user["bot"] = json!(person.bot);

    if person.accent.is_some() {
        user["accent_color"] = json!(color_number(person.accent.as_deref()));
    }

    if person.verified {
        user["public_flags"] = json!(VERIFIED_BOT);
        user["flags"] = json!(VERIFIED_BOT);
    }

    if let Some(decoration) = person.decoration.as_deref().and_then(hash_in) {
        user["avatar_decoration_data"] = json!({ "asset": decoration, "sku_id": "0" });
    }

    if let Some(tag) = &person.tag {
        let mut badge = tag.badge.as_deref().unwrap_or_default().rsplit('/');
        let hash = badge.next().and_then(hash_in);
        let guild = badge.next();
        user["primary_guild"] = json!({
            "identity_guild_id": guild, "identity_enabled": true, "tag": tag.name, "badge": hash,
        });
    }

    if let Some((_, asset)) = person
        .nameplate
        .as_deref()
        .and_then(|url| url.split_once("/collectibles/"))
    {
        user["collectibles"] = json!({
            "nameplate": { "asset": asset.trim_end_matches("static.png"), "label": "", "palette": "none", "sku_id": "0" },
        });
    }

    user
}

fn message_json(
    world: &World,
    channel: &str,
    message: &Message,
    replied: Option<&Message>,
) -> Value {
    let author = world.resolved(&message.author);

    let user = |id: &str| {
        world
            .users
            .get(id)
            .cloned()
            .unwrap_or_else(|| World::user(id, "Unknown User"))
    };

    let at = ids::created_at(&message.id);
    let attachments: Vec<Value> = message
        .images
        .iter()
        .enumerate()
        .map(|(index, image)| {
            let mut shown = picture_json(image);
            shown["id"] = json!(ids::snowflake(at, index as u64));
            shown["filename"] = json!(file_name(&image.url));
            shown["content_type"] = json!("image/png");
            shown["size"] = json!(0);

            if image.described {
                shown["description"] = json!("Image");
            }

            if image.spoiler {
                shown["is_spoiler"] = json!(true);
            }

            shown
        })
        .chain(message.videos.iter().enumerate().map(|(index, video)| {
            let mut shown = picture_json(video);
            let name = file_name(&video.url);
            shown["id"] = json!(ids::snowflake(at, 50 + index as u64));
            shown["filename"] = json!(name);
            shown["content_type"] = json!(video_type(name));
            shown["size"] = json!(0);

            if video.spoiler {
                shown["is_spoiler"] = json!(true);
            }

            shown
        }))
        .chain(message.files.iter().enumerate().map(|(index, file)| {
            json!({
                "id": ids::snowflake(at, 100 + index as u64),
                "filename": file.name,
                "content_type": "application/octet-stream",
                "size": file.bytes,
                "url": format!("https://cdn.discordapp.com/attachments/{channel}/{}/{}", message.id, file.name),
                "proxy_url": format!("https://media.discordapp.net/attachments/{channel}/{}/{}", message.id, file.name),
            })
        }))
        .collect();
    let mut shown = json!({
        "id": message.id,
        "channel_id": channel,
        "author": user(&author),
        "content": message.content,
        "timestamp": ids::timestamp(at),
        "edited_timestamp": message.edited.then(|| ids::timestamp(at)),
        "tts": false,
        "mention_everyone": message.content.contains("@everyone"),
        "mentions": [],
        "mention_roles": world.roles_named(channel, &message.content),
        "attachments": attachments,
        "embeds": message.embeds.iter().map(embed_json).collect::<Vec<_>>(),
        "pinned": false,
        "type": if message.joined { JOINED } else { TEXT },
        "flags": 0,
        "components": [],
        "reactions": message.reactions.iter().map(|reaction| json!({
            "emoji": emoji_json(reaction),
            "count": reaction.count,
            "count_details": { "burst": 0, "normal": reaction.count },
            "burst_colors": [],
            "me": false,
            "me_burst": false,
            "burst_me": false,
            "burst_count": 0,
            "by": [],
        })).collect::<Vec<_>>(),
        "sticker_items": message.stickers.iter().map(|sticker| json!({
            "id": sticker.id, "name": "sticker", "format_type": sticker.format_type,
        })).collect::<Vec<_>>(),
    });

    if let Some(reply) = &message.reply {
        let quoted = world.resolved(&reply.author);
        shown["type"] = json!(REPLY);
        shown["message_reference"] = json!({
            "type": 0, "channel_id": channel, "guild_id": SERVER_ID, "message_id": replied.map(|found| &found.id),
        });
        shown["referenced_message"] = json!({
            "id": replied.map(|found| &found.id),
            "channel_id": channel,
            "author": user(&quoted),
            "content": reply.content,
            "attachments": if reply.pictured { json!([{ "filename": "image.png", "content_type": "image/png" }]) } else { json!([]) },
            "embeds": [],
            "type": 0,
            "timestamp": ids::timestamp(replied.map_or(0, |found| ids::created_at(&found.id))),
            "edited_timestamp": null,
            "tts": false,
            "mention_everyone": false,
            "mentions": [],
            "mention_roles": [],
            "pinned": false,
            "flags": 0,
            "components": [],
        });

        if reply.pinged {
            shown["mentions"] = json!([user(&quoted)]);
        }
    }

    shown
}

fn picture_at(
    known: Option<String>,
    hash: &Value,
    address: impl Fn(&str) -> String,
) -> Option<String> {
    let hash = hash.as_str()?;

    known
        .filter(|url| hash_in(url) == Some(hash))
        .or_else(|| Some(address(hash)))
}

fn nameplate_of(known: Option<String>, nameplate: &Value) -> Option<String> {
    let asset = nameplate["asset"].as_str()?;

    known
        .filter(|url| url.contains(asset))
        .or_else(|| Some(format!("{NAMEPLATES}{asset}static.png")))
}

pub fn person_of(
    face: Option<&Person>,
    user: &Value,
    member: &Value,
    roles: &BTreeMap<String, Value>,
) -> Person {
    let mut person = face.cloned().unwrap_or_default();
    let id = text(user, "id");
    let name = [
        text(member, "nick"),
        text(user, "global_name"),
        text(user, "username"),
    ]
    .into_iter()
    .find(|name| !name.is_empty())
    .unwrap_or("Unknown User");
    name.clone_into(&mut person.name);
    text(user, "username").clone_into(&mut person.username);
    person.bot = user["bot"] == true;
    person.shade = u8::try_from((ids::number(id) >> 22) % DEFAULT_AVATARS).unwrap_or_default();

    person.avatar = picture_at(person.avatar, &user["avatar"], |hash| {
        format!("https://cdn.discordapp.com/avatars/{id}/{hash}.webp?size=80")
    });
    person.banner = picture_at(person.banner, &user["banner"], |hash| {
        format!("https://cdn.discordapp.com/banners/{id}/{hash}.webp?size=480")
    });
    person.decoration = picture_at(
        person.decoration,
        &user["avatar_decoration_data"]["asset"],
        |hash| format!("{DECORATIONS}{hash}.png?size=160&passthrough=true"),
    );
    person.nameplate = nameplate_of(person.nameplate, &user["collectibles"]["nameplate"]);
    person.accent = user["accent_color"].as_u64().and_then(color_text);
    person.verified = user["public_flags"].as_u64().unwrap_or_default() & VERIFIED_BOT != 0;

    if let Some(tag) = user["primary_guild"]["tag"].as_str() {
        let badge = person.tag.take().and_then(|tag| tag.badge);
        person.tag = Some(ServerTag {
            name: tag.to_owned(),
            badge,
        });
    } else {
        person.tag = None;
    }

    let mut held: Vec<&Value> = member["roles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|role| roles.get(role.as_str()?))
        .collect();
    person.roles = held
        .iter()
        .map(|role| text(role, "id").to_owned())
        .collect();
    held.sort_by_key(|role| std::cmp::Reverse(role["position"].as_i64()));
    person.color = held
        .iter()
        .find_map(|role| color_text(role["color"].as_u64()?));
    person.group = held
        .iter()
        .find(|role| role["hoist"] == true)
        .map(|role| Group {
            name: text(role, "name").to_owned(),
            position: role["position"].as_i64().unwrap_or_default(),
        });

    person
}

impl World {
    fn used(&self, message: &Value) -> Option<Used> {
        let name = message["interaction"]["name"].as_str()?;

        Some(Used {
            person: self.shown_as(text(&message["interaction"]["user"], "id")),
            command: name.to_owned(),
        })
    }

    fn resolved(&self, author: &str) -> String {
        if author == ME {
            self.me.clone()
        } else {
            author.to_owned()
        }
    }

    pub fn mirroring(snapshot: &Snapshot, me: &str, face: Option<&Person>, now_ms: i64) -> World {
        let own = snapshot.people.get(ME).cloned().unwrap_or_default();
        let face = face.cloned().unwrap_or(own);
        let mut world = World::new(me, &face.name, now_ms);

        if !face.username.is_empty() || face.avatar.is_some() {
            let mut user = user_json(me, &face);
            user["premium_type"] = json!(0);
            world.users.insert(me.to_owned(), user);
        }

        world.faces.insert(me.to_owned(), face);

        for (id, person) in snapshot.people.iter().filter(|(id, _)| *id != ME) {
            world.users.insert(id.clone(), user_json(id, person));
            world.faces.insert(id.clone(), person.clone());
        }

        world.add_server(snapshot);

        if !snapshot.directs.is_empty() || !snapshot.contacts.is_empty() {
            world.add_directs(snapshot);
        }

        for (channel, messages) in &snapshot.messages {
            for message in messages {
                let replied = message.reply.as_ref().and_then(|reply| {
                    messages.iter().rev().find(|candidate| {
                        candidate.author == reply.author
                            && candidate.content == reply.content
                            && ids::number(&candidate.id) < ids::number(&message.id)
                    })
                });

                if let Some(reply) = &message.reply {
                    world.quotes.insert(message.id.clone(), reply.clone());
                }

                let stored = message_json(&world, channel, message, replied);
                world.insert(stored);
            }
        }

        for thread in &snapshot.threads {
            if let Some(stored) = world.channels.get_mut(&thread.channel.id) {
                stored["message_count"] = json!(thread.count);
                stored["total_message_sent"] = json!(thread.count);
            }
        }

        world.complete = snapshot.complete.iter().cloned().collect();

        if snapshot.directs.is_empty() && snapshot.contacts.is_empty() {
            world.befriend();
        }

        world.read_everything();

        world
    }

    pub fn read_everything(&mut self) {
        let newest: Vec<(String, Value)> = self
            .channels
            .iter()
            .filter(|(_, channel)| channel["last_message_id"].is_string())
            .map(|(id, channel)| (id.clone(), channel["last_message_id"].clone()))
            .collect();

        for (channel, message) in newest {
            let state = self.read_state(&channel);
            state["last_message_id"] = message;
            state["mention_count"] = json!(0);
        }
    }

    fn add_server(&mut self, snapshot: &Snapshot) {
        let mut guild = Guild {
            properties: server_json(&snapshot.server),
            member_count: snapshot.server.members,
            online: snapshot.server.online,
            ..Guild::default()
        };

        guild.roles.insert(
            SERVER_ID.to_owned(),
            role_json(SERVER_ID, "@everyone", 0, false, 0),
        );

        for (id, role) in &snapshot.roles {
            guild.roles.insert(
                id.clone(),
                role_json(
                    id,
                    &role.name,
                    color_number(role.color.as_deref()),
                    false,
                    1,
                ),
            );
        }

        for (id, person) in &snapshot.people {
            let id = self.resolved(id);
            let role = worn_role(&mut guild.roles, person);
            guild.members.insert(
                id.clone(),
                json!({
                    "user_id": id,
                    "roles": role.into_iter().collect::<Vec<_>>(),
                    "nick": null,
                    "avatar": null,
                    "joined_at": JOINED_AT,
                    "premium_since": null,
                    "communication_disabled_until": null,
                    "flags": 0,
                    "deaf": false,
                    "mute": false,
                    "pending": false,
                }),
            );
        }

        guild.members.entry(self.me.clone()).or_insert_with(|| {
            json!({ "user_id": self.me, "roles": [], "nick": null, "avatar": null, "joined_at": JOINED_AT, "flags": 0, "deaf": false, "mute": false, "pending": false })
        });
        self.guilds.insert(SERVER_ID.to_owned(), guild);

        for (position, channel) in snapshot.channels.iter().enumerate() {
            self.order.push(channel.id.clone());
            self.channels
                .insert(channel.id.clone(), channel_json(channel, position));
        }

        for thread in &snapshot.threads {
            let stored = self.thread_json(thread);
            self.channels.insert(thread.channel.id.clone(), stored);
        }
    }

    fn thread_json(&self, thread: &Thread) -> Value {
        let id = &thread.channel.id;
        let opened = ids::timestamp(ids::created_at(id));

        json!({
            "id": id,
            "type": PUBLIC_THREAD,
            "guild_id": SERVER_ID,
            "parent_id": thread.channel.parent,
            "owner_id": self.resolved(&thread.owner),
            "name": thread.channel.name,
            "last_message_id": null,
            "message_count": thread.count,
            "total_message_sent": thread.count,
            "member_count": 1,
            "rate_limit_per_user": 0,
            "flags": if thread.pinned { PINNED } else { 0 },
            "applied_tags": thread.applied,
            "thread_metadata": {
                "archived": thread.archived, "auto_archive_duration": 4320, "locked": thread.locked,
                "archive_timestamp": opened, "create_timestamp": opened,
            },
            "member": thread.followed.then(|| json!({ "id": id, "user_id": self.me, "flags": 1, "join_timestamp": opened, "muted": false })),
        })
    }

    /// Who wrote in a channel without being a member, such as a bot people brought along.
    fn strangers<'a>(&'a self, guild: &'a Guild) -> impl Iterator<Item = &'a String> {
        self.messages
            .values()
            .flat_map(BTreeMap::values)
            .filter_map(|message| self.users.get_key_value(text(&message["author"], "id")))
            .map(|(id, _)| id)
            .filter(|id| !guild.members.contains_key(*id))
    }

    pub fn person(&self, id: &str) -> Person {
        let member = self
            .guilds
            .get(SERVER_ID)
            .and_then(|guild| guild.members.get(id))
            .unwrap_or(&Value::Null);
        let nobody = BTreeMap::new();
        let roles = self
            .guilds
            .get(SERVER_ID)
            .map_or(&nobody, |guild| &guild.roles);

        self.users.get(id).map_or_else(
            || Person {
                name: "Unknown User".to_owned(),
                ..Person::default()
            },
            |user| Person {
                doing: self.doing(id),
                ..person_of(self.faces.get(id), user, member, roles)
            },
        )
    }

    fn doing(&self, id: &str) -> Option<String> {
        let activity = self.presences.get(id)?["activities"]
            .as_array()?
            .iter()
            .find(|activity| activity["type"] != CUSTOM_STATUS)?;
        let name = text(activity, "name");

        Some(match activity["type"].as_i64() {
            Some(1) => format!("Streaming {name}"),
            Some(2) => format!("Listening to {name}"),
            Some(3) => format!("Watching {name}"),
            Some(5) => format!("Competing in {name}"),
            _ => format!("Playing {name}"),
        })
    }

    fn in_voice(&self) -> BTreeMap<String, Vec<InVoice>> {
        let mut rooms: BTreeMap<String, Vec<InVoice>> = BTreeMap::new();

        for (user, state) in &self.voices {
            rooms
                .entry(text(state, "channel_id").to_owned())
                .or_default()
                .push(InVoice {
                    id: self.shown_as(user),
                    muted: state["self_mute"] == true || state["mute"] == true,
                    deafened: state["self_deaf"] == true || state["deaf"] == true,
                    live: state["self_stream"] == true,
                });
        }

        for people in rooms.values_mut() {
            people.sort_by_cached_key(|person| self.person(&person.id).name.to_lowercase());
        }

        rooms
    }

    fn contact(&self, id: &str) -> Person {
        self.users.get(id).map_or_else(Person::default, |user| {
            person_of(self.faces.get(id), user, &Value::Null, &BTreeMap::new())
        })
    }

    fn directs(&self) -> Vec<Direct> {
        self.private_channels()
            .into_iter()
            .map(|channel| {
                let people: Vec<String> = channel["recipient_ids"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|id| id.as_str().map(str::to_owned))
                    .collect();
                let named = text(channel, "name");
                let mut shown = self.shown_channel(channel);
                "dm".clone_into(&mut shown.kind);

                shown.name = if named.is_empty() {
                    people
                        .iter()
                        .map(|id| self.contact(id).name)
                        .collect::<Vec<_>>()
                        .join(", ")
                } else {
                    named.to_owned()
                };

                Direct {
                    unread: self.unread(&shown.id),
                    channel: shown,
                    people,
                }
            })
            .collect()
    }

    pub fn shown_as(&self, id: &str) -> String {
        if id == self.me {
            ME.to_owned()
        } else {
            id.to_owned()
        }
    }

    fn called(&self, message: &Value) -> Notice {
        let call = &message["call"];
        let ended = call["ended_timestamp"].as_str().map(ids::moment);
        let took_part = call["participants"]
            .as_array()
            .is_some_and(|people| people.iter().any(|person| person == self.me.as_str()));
        let minutes = ended.map(|ended| {
            let lasted = ended - ids::moment(text(message, "timestamp"));

            u64::try_from(lasted / MINUTE_MS).unwrap_or_default().max(1)
        });

        Notice::Call {
            missed: ended.is_some() && !took_part,
            minutes,
        }
    }

    fn notice(&self, message: &Value) -> Option<Notice> {
        let reference = &message["message_reference"];

        match message["type"].as_u64()? {
            BOOSTED => Some(Notice::Boost),
            CALLED => Some(self.called(message)),
            polls::POLL_RESULT => Some(closed_poll(message)),
            PIN_NOTICE => Some(Notice::Pin(text(reference, "message_id").to_owned())),
            THREAD_NOTICE => Some(Notice::Thread(
                text(reference, "channel_id").to_owned(),
                text(message, "content").to_owned(),
            )),
            _ => None,
        }
    }

    pub fn shown_message(&self, message: &Value) -> Message {
        if message["type"] == THREAD_STARTER && message["referenced_message"].is_object() {
            return Message {
                id: text(message, "id").to_owned(),
                ..self.shown_message(&message["referenced_message"])
            };
        }

        let original = &message["message_snapshots"][0]["message"];

        if original.is_object() {
            return Message {
                id: text(message, "id").to_owned(),
                author: self.shown_as(text(&message["author"], "id")),
                forwarded: true,
                pinned: message["pinned"] == true,
                reply: None,
                reactions: message["reactions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(reaction_of)
                    .collect(),
                ..self.shown_message(original)
            };
        }

        let (videos, others): (Vec<&Value>, Vec<&Value>) = message["attachments"]
            .as_array()
            .into_iter()
            .flatten()
            .partition(|attachment| text(attachment, "content_type").starts_with("video/"));
        let (images, files): (Vec<&Value>, Vec<&Value>) =
            others.into_iter().partition(|attachment| {
                attachment["width"].is_u64()
                    || text(attachment, "content_type").starts_with("image/")
            });
        let id = text(message, "id");
        let reply = message["referenced_message"].as_object().map(|_| {
            let original = &message["referenced_message"];
            let own = self
                .quotes
                .get(id)
                .cloned()
                .unwrap_or_else(|| self.shown_message(original).quoted());

            Reply {
                of: text(original, "id").to_owned(),
                author: self.shown_as(text(&original["author"], "id")),
                pinged: message["mentions"].as_array().is_some_and(|people| {
                    people
                        .iter()
                        .any(|person| person["id"] == original["author"]["id"])
                }),
                ..own
            }
        });

        Message {
            id: id.to_owned(),
            unsent: unsent_of(message),
            thinking: has_flag(message, THINKING),
            whispered: has_flag(message, EPHEMERAL),
            used: self.used(message),
            parts: self.parts_of(message, text(message, "channel_id")),
            author: self.shown_as(text(&message["author"], "id")),
            edited: message["edited_timestamp"].is_string(),
            joined: message["type"] == JOINED,
            pinned: message["pinned"] == true,
            forwarded: false,
            notice: self.notice(message),
            content: text(message, "content").to_owned(),
            reply,
            images: images.into_iter().filter_map(picture_of).collect(),
            videos: videos.into_iter().filter_map(picture_of).collect(),
            voice: voice_of(message),
            poll: poll_of(message),
            files: files
                .into_iter()
                .filter(|_| !has_flag(message, VOICE_MESSAGE))
                .map(|file| File {
                    name: text(file, "filename").to_owned(),
                    bytes: file["size"].as_u64().unwrap_or_default(),
                })
                .collect(),
            embeds: message["embeds"]
                .as_array()
                .into_iter()
                .flatten()
                .map(embed_of)
                .collect(),
            stickers: message["sticker_items"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|sticker| Sticker {
                    id: text(sticker, "id").to_owned(),
                    name: text(sticker, "name").to_owned(),
                    format_type: sticker["format_type"]
                        .as_u64()
                        .and_then(|format| u8::try_from(format).ok())
                        .unwrap_or(1),
                })
                .collect(),
            reactions: message["reactions"]
                .as_array()
                .into_iter()
                .flatten()
                .map(reaction_of)
                .collect(),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let Some(guild) = self.guilds.get(SERVER_ID) else {
            return Snapshot::default();
        };

        let listed = |channel: &Value| !is_thread(channel) && channel["guild_id"] == SERVER_ID;
        let channels: Vec<Channel> = self
            .order
            .iter()
            .filter_map(|id| self.channels.get(id))
            .filter(|channel| listed(channel))
            .filter(|channel| {
                channel["type"] == CATEGORY || self.permissions(&self.me, text(channel, "id")) != 0
            })
            .map(|channel| self.shown_channel(channel))
            .collect();
        let threads: Vec<Thread> = self
            .channels
            .values()
            .filter(|channel| is_thread(channel) && channel["guild_id"] == SERVER_ID)
            .filter(|thread| self.permissions(&self.me, text(thread, "id")) != 0)
            .map(|thread| self.shown_thread(thread))
            .collect();
        let directs = self.directs();
        let friends: Vec<Friend> = self
            .relationships
            .iter()
            .filter(|(_, tie)| tie["type"] == FRIEND)
            .map(|(id, tie)| Friend {
                id: id.clone(),
                since_ms: ids::moment(text(tie, "since")),
            })
            .collect();
        let contacts = self
            .strangers(guild)
            .chain(friends.iter().map(|friend| &friend.id))
            .chain(directs.iter().flat_map(|direct| &direct.people))
            .chain([&self.me])
            .map(|id| (self.shown_as(id), self.contact(id)))
            .chain([(self.me.clone(), self.contact(&self.me))])
            .collect();
        let messages = channels
            .iter()
            .chain(threads.iter().map(|thread| &thread.channel))
            .chain(directs.iter().map(|direct| &direct.channel))
            .filter_map(|channel| {
                let messages = self.messages.get(&channel.id)?;

                Some((
                    channel.id.clone(),
                    messages
                        .values()
                        .map(|message| self.shown_message(message))
                        .collect(),
                ))
            })
            .collect();

        Snapshot {
            server: Server {
                name: text(&guild.properties, "name").to_owned(),
                icon: guild.properties["icon"].as_str().map(|hash| {
                    format!("https://cdn.discordapp.com/icons/{SERVER_ID}/{hash}.webp?size=128")
                }),
                members: guild.member_count,
                online: guild.online,
                community: guild.properties["features"]
                    .as_array()
                    .is_some_and(|features| features.contains(&json!("COMMUNITY"))),
                boost_tier: guild.properties["premium_tier"]
                    .as_u64()
                    .and_then(|tier| u8::try_from(tier).ok()),
                about: guild.properties["description"]
                    .as_str()
                    .filter(|about| !about.is_empty())
                    .map(str::to_owned),
                allowed: self.guild_permissions(&self.me, SERVER_ID),
                rank: self.rank(SERVER_ID, &self.me).0,
            },
            channels,
            people: guild
                .members
                .keys()
                .map(|id| (self.shown_as(id), self.person(id)))
                .collect(),
            roles: guild
                .roles
                .iter()
                .map(|(id, role)| {
                    (
                        id.clone(),
                        Role {
                            name: text(role, "name").to_owned(),
                            color: role["color"].as_u64().and_then(color_text),
                            position: role["position"].as_i64().unwrap_or_default(),
                            holders: guild
                                .members
                                .values()
                                .filter(|member| wears(member, id))
                                .count(),
                        },
                    )
                })
                .collect(),
            messages,
            complete: self.complete.iter().cloned().collect(),
            loaded: self.loaded.clone(),
            threads,
            me: self.me.clone(),
            directs,
            contacts,
            friends,
            requests: self
                .relationships
                .iter()
                .filter(|(_, tie)| tie["type"] == REQUESTED)
                .map(|(id, tie)| Friend {
                    id: id.clone(),
                    since_ms: ids::moment(text(tie, "since")),
                })
                .collect(),
            voices: self.in_voice(),
            statuses: self
                .presences
                .iter()
                .map(|(id, presence)| (self.shown_as(id), text(presence, "status").to_owned()))
                .collect(),
        }
    }

    fn shown_thread(&self, thread: &Value) -> Thread {
        let state = &thread["thread_metadata"];
        let locked = state["locked"] == true;
        let parent = self.channels.get(text(thread, "parent_id"));
        let allowed = self.permissions(&self.me, text(thread, "id"));
        let mut channel = self.shown_channel(thread);
        let in_forum = parent.is_some_and(|parent| parent["type"] == FORUM);
        channel.kind = if in_forum { "post" } else { "thread" }.to_owned();
        channel.writable =
            allowed & SEND_IN_THREADS != 0 && (!locked || allowed & MANAGE_THREADS != 0);

        Thread {
            channel,
            owner: self.shown_as(text(thread, "owner_id")),
            count: thread["message_count"].as_u64().unwrap_or_default(),
            pinned: thread["flags"].as_u64().unwrap_or_default() & PINNED != 0,
            locked,
            archived: state["archived"] == true,
            followed: thread["member"].is_object(),
            applied: thread["applied_tags"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|tag| tag.as_str().map(str::to_owned))
                .collect(),
        }
    }

    fn shown_channel(&self, channel: &Value) -> Channel {
        let id = text(channel, "id");
        let kind = channel["type"].as_u64().unwrap_or_default();

        Channel {
            id: id.to_owned(),
            name: text(channel, "name").to_owned(),
            kind: KINDS
                .iter()
                .find(|(_, number)| *number == kind)
                .map_or("text", |(name, _)| *name)
                .to_owned(),
            parent: channel["parent_id"].as_str().map(str::to_owned),
            topic: channel["topic"].as_str().map(str::to_owned),
            writable: kind != CATEGORY && self.permissions(&self.me, id) & SEND_MESSAGES != 0,
            tags: channel["available_tags"]
                .as_array()
                .into_iter()
                .flatten()
                .map(tag_of)
                .collect(),
            private: is_private(channel),
            unread: self.read_states.contains_key(id) && self.unread(id),
            mentions: self.read_states.get(id).map_or(0, |state| {
                state["mention_count"].as_u64().unwrap_or_default()
            }),
            muted: self.is_muted(id),
        }
    }
}

fn wears(member: &Value, role: &str) -> bool {
    member["roles"]
        .as_array()
        .is_some_and(|roles| roles.iter().any(|own| own == role))
}

fn is_private(channel: &Value) -> bool {
    channel["permission_overwrites"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|overwrite| overwrite["id"] == channel["guild_id"])
        .filter_map(|overwrite| overwrite["deny"].as_str()?.parse::<u64>().ok())
        .any(|denied| denied & VIEW_CHANNEL != 0)
}

fn tag_of(tag: &Value) -> Tag {
    let image = tag["emoji_id"]
        .as_str()
        .map(|id| format!("{TAG_PICTURES}{id}{TAG_PICTURE_SIZE}"));

    Tag {
        id: text(tag, "id").to_owned(),
        name: text(tag, "name").to_owned(),
        emoji: tag["emoji_name"]
            .as_str()
            .filter(|_| image.is_none())
            .map(str::to_owned),
        image,
    }
}

fn tag_json(tag: &Tag) -> Value {
    let emoji = tag
        .image
        .as_deref()
        .and_then(|image| image.strip_prefix(TAG_PICTURES))
        .and_then(|image| image.strip_suffix(TAG_PICTURE_SIZE));

    json!({
        "id": tag.id,
        "name": tag.name,
        "moderated": false,
        "emoji_id": emoji,
        "emoji_name": tag.emoji,
    })
}

fn worn_role(roles: &mut BTreeMap<String, Value>, person: &Person) -> Option<String> {
    if person.color.is_none() && person.group.is_none() {
        return None;
    }

    let color = color_number(person.color.as_deref());
    let name = person
        .group
        .as_ref()
        .map_or("Coloured", |group| group.name.as_str());
    let position = person.group.as_ref().map_or(1, |group| group.position);
    let hoist = person.group.is_some();
    let known = roles.iter().find(|(id, role)| {
        id.as_str() != SERVER_ID
            && role["name"] == name
            && role["color"] == color
            && role["hoist"] == hoist
    });

    if let Some((id, _)) = known {
        return Some(id.clone());
    }

    let id = (FIRST_ROLE + roles.len() as u64).to_string();
    roles.insert(id.clone(), role_json(&id, name, color, hoist, position));

    Some(id)
}

fn role_json(id: &str, name: &str, color: u64, hoist: bool, position: i64) -> Value {
    json!({
        "id": id,
        "name": name,
        "color": color,
        "colors": { "primary_color": color, "secondary_color": null, "tertiary_color": null },
        "hoist": hoist,
        "position": position,
        "permissions": if id == SERVER_ID { MEMBER.to_string() } else { "0".to_owned() },
        "managed": false,
        "mentionable": false,
        "icon": null,
        "unicode_emoji": null,
        "flags": 0,
    })
}

fn server_json(server: &Server) -> Value {
    json!({
        "id": SERVER_ID,
        "name": server.name,
        "icon": server.icon.as_deref().and_then(hash_in),
        "banner": null,
        "splash": null,
        "description": server.about,
        "owner_id": OWNER,
        "features": if server.community { json!(["COMMUNITY"]) } else { json!([]) },
        "premium_tier": server.boost_tier,
        "premium_subscription_count": 0,
        "nsfw_level": 0,
        "verification_level": 1,
        "default_message_notifications": 1,
        "explicit_content_filter": 2,
        "preferred_locale": "en-US",
        "vanity_url_code": null,
        "rules_channel_id": null,
        "system_channel_id": null,
        "system_channel_flags": 0,
        "premium_progress_bar_enabled": false,
        "nsfw": false,
        "max_stage_video_channel_users": 50,
    })
}

fn channel_json(channel: &Channel, position: usize) -> Value {
    let kind = KINDS
        .iter()
        .find(|(name, _)| *name == channel.kind)
        .map_or(TEXT, |(_, number)| *number);

    let overwrites = if kind == CATEGORY || channel.writable {
        json!([])
    } else {
        json!([{ "id": SERVER_ID, "type": 0, "allow": "0", "deny": SEND_MESSAGES.to_string() }])
    };

    json!({
        "id": channel.id,
        "type": kind,
        "guild_id": SERVER_ID,
        "name": channel.name,
        "position": position,
        "parent_id": channel.parent,
        "topic": channel.topic,
        "available_tags": channel.tags.iter().map(tag_json).collect::<Vec<_>>(),
        "nsfw": false,
        "last_message_id": null,
        "rate_limit_per_user": 0,
        "permission_overwrites": overwrites,
        "flags": 0,
    })
}
