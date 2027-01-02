use crate::bots;
use crate::clock::sent_at;
use crate::embed_parts;
use crate::gallery;
use crate::ink;
use crate::node::Prop;
use crate::node::{Node, node};
use crate::notices;
use crate::parts;
use crate::polls;

use crate::snapshot::{
    Channel, Embed, Message, Person, Picture, Reaction, Reply, ServerTag, Sticker,
};

use crate::text::{Writing, label, link_label};
use crate::unread;
use crate::viewer::source;
use crate::voice;

const GROUP_MS: i64 = 420_000;
pub const MEDIA_WIDTH: f64 = 309.0;
const GIF_HEIGHT: f64 = 350.0;
pub const IMAGE_HEIGHT: f64 = 400.0;
const GIF_RADIUS: f64 = 8.0;
pub const IMAGE_RADIUS: f64 = 12.0;
const AVATAR: f64 = 40.0;
const QUOTED_AVATAR: f64 = 18.0;
const QUOTED_SIZE: f64 = 14.0;
const QUOTED_LINE: f64 = 18.676;
const CHIP_SCALE: f64 = 0.763;
const REPLY_TO: &str = "reply-to:";
const NO_BREAK: &str = "\u{2060}";
const TITLE_LINES: i32 = 8;
const EMBED_MEDIA_WIDTH: f64 = 277.0;
const THUMBNAIL: f64 = 60.0;
const PLAY: f64 = 64.0;
pub const LINKED: &str = "media.link:";
const PLAY_SHARE: f64 = 28.0 / 64.0;
pub const RECORDED_AVATAR: &str = "/discord-icons/default_avatar_0.png";
const DEFAULT_AVATAR: &str = "https://cdn.discordapp.com/embed/avatars/0.png";

const SHADES: [&str; 6] = [
    DEFAULT_AVATAR,
    "https://cdn.discordapp.com/embed/avatars/1.png",
    "https://cdn.discordapp.com/embed/avatars/2.png",
    "https://cdn.discordapp.com/embed/avatars/3.png",
    "https://cdn.discordapp.com/embed/avatars/4.png",
    "https://cdn.discordapp.com/embed/avatars/5.png",
];

const STICKER: f64 = 160.0;
const STICKER_HOST: &str = "https://media.discordapp.net/stickers/";
const LOTTIE_HOST: &str = "https://cdn.discordapp.com/stickers/";
const APNG: u8 = 2;
const LOTTIE: u8 = 3;
const GIF: u8 = 4;
const CDN_HOST: &str = "https://cdn.discordapp.com/attachments/";
const PROXY_HOST: &str = "https://images-ext-";
const MEDIA_HOST: &str = "https://media.discordapp.net/attachments/";

const WELCOMES: [(&str, &str); 13] = [
    ("", " joined the party."),
    ("", " is here."),
    ("Welcome, ", ". We hope you brought pizza."),
    ("A wild ", " appeared."),
    ("", " just landed."),
    ("", " just slid into the server."),
    ("", " just showed up!"),
    ("Welcome ", ". Say hi!"),
    ("", " hopped into the server."),
    ("Everyone welcome ", "!"),
    ("Glad you're here, ", "."),
    ("Good to see you, ", "."),
    ("Yay you made it, ", "!"),
];

pub fn name_color(person: &Person) -> u32 {
    ink::of(person.color.as_deref()).unwrap_or(ink::PRIMARY)
}

pub fn picture(url: &str, width: f64, height: f64, radius: f64) -> Node {
    node("image")
        .set("uri", url)
        .set("width", width)
        .set("height", height)
        .set("radius", radius)
}

pub fn avatar_uri(person: &Person) -> &str {
    person.avatar.as_deref().unwrap_or_else(|| {
        SHADES
            .get(usize::from(person.shade))
            .copied()
            .unwrap_or(DEFAULT_AVATAR)
    })
}

fn avatar(id: &str, person: &Person) -> Node {
    let face = picture(avatar_uri(person), AVATAR, AVATAR, 9999.0)
        .set("placeholder", "res://rn_default_avatar_0")
        .set("absolute", true)
        .set("gravity", "top|start")
        .set("margin", [4.0, 4.0, 0.0, 0.0])
        .set("fullResolution", "auto")
        .set("wholeSource", true);
    let decoration = person.decoration.as_deref().map(|worn| {
        picture(worn, 48.0, 48.0, 0.0)
            .set("absolute", true)
            .set("scale", "fit")
    });

    node("view")
        .set("gravity", "start|top")
        .set("margin", [0.0, 0.0, 12.0, 0.0])
        .set("width", 40.0)
        .set("height", 40.0)
        .set("pressFeedback", "none")
        .set("align", "stretch")
        .set("accessibilityId", format!("message.avatar:{id}"))
        .set("accessibilityHidden", true)
        .on(&["pressDown", "press"])
        .with(
            node("stack")
                .set("margin", [-4.0, -4.0, -4.0, -4.0])
                .set("width", 48.0)
                .set("height", 48.0)
                .with(face)
                .maybe(decoration),
        )
}

fn app_tag() -> Node {
    node("view")
        .set("direction", "row")
        .set("padding", [6.0, 0.0, 6.0, 0.0])
        .set("height", 16.0)
        .set("align", "center")
        .set("background", ink::BLURPLE)
        .set("radius", 3.0)
        .set("clip", true)
        .set("role", "image")
        .set("accessibilityLabel", "App")
        .set("accessible", true)
        .with(label("APP", 12.0, 600, 16.0, ink::WHITE))
}

fn starter_tag() -> Node {
    node("view")
        .set("direction", "row")
        .set("padding", [4.0, 0.0, 4.0, 0.0])
        .set("height", 16.0)
        .set("align", "center")
        .set("background", ink::STARTER)
        .set("radius", 8.0)
        .set("clip", true)
        .set("role", "image")
        .set("accessibilityLabel", "OP")
        .set("accessible", true)
        .with(label("OP", 10.0, 600, 12.0, ink::STARTER_TEXT))
}

fn server_tag(tag: &ServerTag) -> Node {
    let badge = tag
        .badge
        .as_deref()
        .map(|badge| picture(badge, 12.0, 12.0, 0.0));
    let chip = node("view")
        .set("direction", "row")
        .set("padding", [4.0, 0.0, 4.0, 0.0])
        .set("height", 18.0)
        .set("gap", 2.0)
        .set("align", "center")
        .set("background", ink::CHIP)
        .set("radius", 4.0)
        .maybe(badge)
        .with(label(tag.name.clone(), 12.0, 600, 16.0, ink::NORMAL));

    node("view").set("align", "stretch").with(
        node("view")
            .set("direction", "row")
            .set("radius", 4.0)
            .set("pressFeedback", "none")
            .set("align", "stretch")
            .set("role", "button")
            .set("accessibilityLabel", tag.name.clone())
            .with(chip),
    )
}

pub fn name_weight(person: &Person) -> i32 {
    if person.styled { 400 } else { 600 }
}

fn header(id: &str, person: &Person, starter: bool, writing: &Writing) -> Node {
    let sent = sent_at(id);
    let author = label(
        person.name.clone(),
        16.0,
        name_weight(person),
        21.344,
        name_color(person),
    )
    .set("shrink", true)
    .set("pressFeedback", "none")
    .set("accessibilityId", format!("message.author:{id}"))
    .set("accessibilityHidden", true)
    .set("exactHitArea", true)
    .set("longPressDuration", 300)
    .on(&["press", "longPress"]);
    let time = label(writing.clock.short(sent), 12.0, 500, 16.008, ink::MUTED)
        .set("gravity", "center")
        .set("margin", [0.0, 3.0, 0.0, 0.0])
        .set("pressFeedback", "none")
        .set("voiceOverTrails", true)
        .set("role", "button")
        .set("accessibilityLabel", writing.clock.spoken(sent))
        .set("accessibilityId", format!("message.timestamp:{id}"))
        .set("exactHitArea", true)
        .on(&["press"]);

    let named = node("view")
        .set("direction", "row")
        .set("flexBasis", "auto")
        .set("flex", 1.0)
        .set("align", "center")
        .set("voiceOverLeads", true);
    let tags: Vec<Node> = person
        .tag
        .as_ref()
        .map(server_tag)
        .into_iter()
        .chain(person.bot.then(app_tag))
        .chain(starter.then(starter_tag))
        .collect();

    if tags.is_empty() {
        return named.set("gap", 8.0).with(author).with(time);
    }

    named
        .set("gap", 4.0)
        .with(
            node("view")
                .set("direction", "row")
                .set("gap", 4.0)
                .set("shrink", true)
                .set("align", "center")
                .with(author)
                .all(tags),
        )
        .with(time)
}

pub fn fitted(image: &Picture, width: f64, height: f64) -> (f64, f64) {
    let (own_width, own_height) = (f64::from(image.width), f64::from(image.height));
    let scale = (width / own_width).min(height / own_height).min(1.0);

    ((own_width * scale).round(), (own_height * scale).round())
}

pub fn sized(url: &str, width: f64, height: f64) -> String {
    match url.strip_prefix(CDN_HOST) {
        Some(path) => {
            let joint = if path.contains('?') { "&" } else { "?" };
            let path = path.trim_end_matches('&');

            let moves = if path.contains(".gif") {
                "&animated=true"
            } else {
                ""
            };

            format!(
                "{MEDIA_HOST}{path}{joint}format=webp&width={}&height={}{moves}",
                width * 2.0,
                height * 2.0
            )
        }
        None if url.starts_with(PROXY_HOST) && !url.contains('?') => {
            format!("{url}?format=webp&animated=true")
        }
        None => url.to_owned(),
    }
}

pub fn framed(width: f64, height: f64, radius: f64) -> Node {
    node("stack")
        .set("width", width)
        .set("height", height)
        .set("background", ink::EMPTY)
        .set("radius", radius)
        .set("borderCurve", "continuous")
        .set("clip", true)
        .set("pressFeedback", "none")
        .set("role", "imagebutton")
        .set("rowActionsTarget", true)
        .on(&["press"])
}

pub fn alt_badge() -> Node {
    node("stack")
        .set("padding", [6.0, 4.0, 6.0, 4.0])
        .set("absolute", true)
        .set("gravity", "bottom|start")
        .set("margin", [8.0, 0.0, 0.0, 8.0])
        .set("background", ink::SHADE)
        .set("radius", 8.0)
        .set("role", "button")
        .set("accessibilityLabel", "Image Description (Alt Text)")
        .with(label("ALT", 12.0, 500, 16.0, ink::WHITE))
}

pub fn media(image: &Picture, opens: &str, width: f64, height: f64, radius: f64) -> Node {
    let (shown_width, shown_height) = fitted(image, width, height);

    framed(shown_width, shown_height, radius)
        .set("accessibilityLabel", "Image")
        .set("accessibilityId", opens)
        .with(picture(
            &sized(&image.url, shown_width, shown_height),
            shown_width,
            shown_height,
            radius,
        ))
        .maybe(image.described.then(alt_badge))
}

pub fn file(name: &str) -> Node {
    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("gap", 8.0)
        .set("width", MEDIA_WIDTH)
        .set("padding", [12.0, 12.0, 12.0, 12.0])
        .set("radius", 8.0)
        .set("background", ink::TILE)
        .with(picture("res://ic_mana_attachment", 24.0, 24.0, 0.0).set("tint", ink::SUBTLE))
        .with(label(name, 16.0, 500, 20.0, ink::LINK).set("shrink", true))
}

fn sticker_at(sticker: &Sticker, size: u32) -> Node {
    let id = &sticker.id;

    match sticker.format_type {
        LOTTIE => node("lottie")
            .set("uri", format!("{LOTTIE_HOST}{id}.json"))
            .set("loop", true),
        APNG => node("image").set("uri", format!("{STICKER_HOST}{id}.png?size={size}")),
        GIF => node("image").set("uri", format!("{STICKER_HOST}{id}.gif?size={size}")),
        _ => node("image").set(
            "uri",
            format!("{STICKER_HOST}{id}.webp?size={size}&quality=lossless"),
        ),
    }
}

pub fn sticker_drawing(sticker: &Sticker) -> Node {
    sticker_at(sticker, 160)
}

fn sticker(sticker: &Sticker) -> Node {
    let id = &sticker.id;
    let drawing = sticker_at(sticker, 320);

    node("view")
        .set("width", STICKER)
        .set("height", STICKER)
        .set("pressFeedback", "none")
        .set("align", "stretch")
        .set("role", "imagebutton")
        .set("accessibilityLabel", "Sticker")
        .set("accessibilityId", format!("sticker:{id}"))
        .set("rowActionsTarget", true)
        .on(&["press", "longPress"])
        .with(
            drawing
                .set("width", STICKER)
                .set("height", STICKER)
                .set("scale", "fit"),
        )
}

fn column(children: Vec<Node>) -> Node {
    node("view")
        .set("align", "stretch")
        .set("width", "fill")
        .all(children)
}

fn clip(video: &Picture, opens: &str) -> Node {
    let (width, height) = fitted(video, MEDIA_WIDTH, GIF_HEIGHT);

    framed(width, height, GIF_RADIUS)
        .set("accessibilityLabel", "GIF")
        .set("accessibilityId", opens)
        .with(
            node("player")
                .set("uri", video.url.as_str())
                .set("width", width)
                .set("height", height)
                .set("radius", GIF_RADIUS)
                .set("loop", true)
                .set("muted", true),
        )
}

fn embed_media(embed: &Embed, opens: &str) -> Option<Node> {
    embed
        .video
        .as_ref()
        .filter(|_| embed.kind != "image")
        .map(|video| clip(video, opens))
        .or_else(|| {
            embed
                .thumbnail
                .as_ref()
                .map(|image| media(image, opens, MEDIA_WIDTH, GIF_HEIGHT, GIF_RADIUS))
        })
}

pub fn play_button(size: f64) -> Node {
    node("view")
        .set("direction", "row")
        .set("absolute", true)
        .set("width", "fill")
        .set("height", "fill")
        .set("align", "center")
        .set("justify", "center")
        .with(
            node("view")
                .set("direction", "row")
                .set("width", size)
                .set("height", size)
                .set("align", "center")
                .set("justify", "center")
                .set("background", ink::PLAY)
                .set("radius", 9999.0)
                .set("opacity", 0.64)
                .set("pressFeedback", "none")
                .set("role", "button")
                .set("accessibilityLabel", "Play")
                .with(
                    node("image")
                        .set("uri", "res://ic_mana_play")
                        .set("width", size * PLAY_SHARE)
                        .set("height", size * PLAY_SHARE)
                        .set("tint", ink::WHITE),
                ),
        )
}

fn video_card(embed: &Embed) -> Node {
    let line = |text: &String, size: f64, weight: i32, height: f64, color: u32| {
        label(text.clone(), size, weight, height, color).set("width", "fill")
    };

    let words = node("view")
        .set("direction", "column")
        .set("gap", 8.0)
        .set("width", "fill")
        .set("align", "start")
        .maybe(
            embed
                .provider
                .as_ref()
                .map(|text| line(text, 10.0, 500, 13.34, ink::PROVIDER)),
        )
        .maybe(
            embed
                .author
                .as_ref()
                .map(|text| line(text, 12.0, 600, 16.333, ink::PRIMARY)),
        )
        .maybe(embed.title.as_ref().map(|text| {
            link_label(text, 16.0, 500, 22.0)
                .set("width", "fill")
                .set("maxLines", TITLE_LINES)
        }));
    let shown = embed
        .thumbnail
        .as_ref()
        .or(embed.image.as_ref())
        .map(|image| {
            let opens = format!("{LINKED}{}", embed.url.as_deref().unwrap_or_default());

            node("stack")
                .with(media(
                    image,
                    &opens,
                    EMBED_MEDIA_WIDTH,
                    GIF_HEIGHT,
                    GIF_RADIUS,
                ))
                .with(play_button(PLAY))
        });
    let edge = node("view").set("width", 4.0).set("height", "fill").set(
        "background",
        ink::of(embed.color.as_deref()).unwrap_or(ink::HIDDEN),
    );
    let inside = node("view")
        .set("direction", "column")
        .set("padding", [12.0, 16.0, 16.0, 16.0])
        .set("gap", 8.0)
        .set("flex", 1.0)
        .set("align", "start")
        .with(words)
        .maybe(shown);
    let outline = node("stack")
        .set("absolute", true)
        .set("width", "fill")
        .set("height", "fill")
        .set("radius", 16.0)
        .set("borderCurve", "continuous")
        .set("borderColor", ink::LINE)
        .set("borderWidth", 1.0);

    node("stack")
        .set("width", MEDIA_WIDTH)
        .set("background", ink::CARD)
        .set("radius", 16.0)
        .set("borderCurve", "continuous")
        .set("clip", true)
        .with(
            node("view")
                .set("direction", "row")
                .set("width", "fill")
                .set("height", "fill")
                .set("align", "stretch")
                .set("splitContent", true)
                .with(edge)
                .with(inside),
        )
        .with(outline)
}

fn embed(embed: &Embed, message: &str, first: usize, writing: &Writing) -> Node {
    let opens = source(message, first);

    if let Some(shown) = embed
        .is_media()
        .then(|| embed_media(embed, &opens))
        .flatten()
    {
        return shown;
    }

    if embed.kind == "video" {
        return video_card(embed);
    }

    let plain = |text: &String, size: f64, weight: i32, color: u32| {
        column(vec![
            label(text.clone(), size, weight, size + 4.0, color).set("maxLines", 2),
        ])
    };

    let words = node("view")
        .set("align", "start")
        .set("direction", "column")
        .set("flex", 1.0)
        .set("gap", 8.0)
        .maybe(
            embed
                .provider
                .as_ref()
                .map(|text| plain(text, 12.0, 400, ink::SUBTLE)),
        )
        .maybe(if embed.author_icon.is_some() {
            embed_parts::author(embed)
        } else {
            embed
                .author
                .as_ref()
                .map(|text| plain(text, 14.0, 600, ink::NORMAL))
        })
        .maybe(embed.title.as_ref().map(|text| match embed.url {
            Some(_) => column(vec![
                link_label(text, 16.0, 500, 22.0).set("maxLines", TITLE_LINES),
            ]),
            None => column(writing.embed(text, 700)),
        }))
        .maybe(
            embed
                .description
                .as_ref()
                .map(|text| column(writing.embed(text, 400))),
        )
        .maybe(embed_parts::fields(embed, writing));

    let (large, small) = (embed.large(), embed.small());
    let large_opens = source(message, first + usize::from(small.is_some()));
    let thumbnail = small.map(|image| media(image, &opens, THUMBNAIL, THUMBNAIL, GIF_RADIUS));
    let top = node("view")
        .set("align", "stretch")
        .set("direction", "row")
        .set("gapX", 8.0)
        .set("width", "fill")
        .with(words)
        .maybe(thumbnail);
    let edge = node("stack")
        .set("absolute", true)
        .set("gravity", "start")
        .set("height", "fill")
        .set("width", 4.0)
        .set(
            "background",
            ink::of(embed.color.as_deref()).unwrap_or(ink::HIDDEN),
        );
    let inside = node("view")
        .set("align", "start")
        .set("direction", "column")
        .set("flex", 1.0)
        .set("gap", 8.0)
        .set("padding", [15.0, 15.0, 15.0, 15.0])
        .with(top)
        .maybe(large.map(|image| {
            media(
                image,
                &large_opens,
                EMBED_MEDIA_WIDTH,
                GIF_HEIGHT,
                GIF_RADIUS,
            )
        }))
        .maybe(embed_parts::footer(embed, writing));

    node("stack")
        .set("background", ink::TILE)
        .set("borderColor", ink::LINE)
        .set("borderCurve", "continuous")
        .set("borderWidth", 1.0)
        .set("clip", true)
        .set("padding", [1.0, 1.0, 1.0, 1.0])
        .set("radius", 8.0)
        .set("width", MEDIA_WIDTH)
        .with(
            node("view")
                .set("align", "stretch")
                .set("direction", "row")
                .set("height", "fill")
                .set("width", "fill")
                .set("splitContent", true)
                .with(edge)
                .with(inside),
        )
}

fn add_reaction(message: &Message) -> Node {
    node("view")
        .set("direction", "row")
        .set("padding", [8.0, 6.0, 8.0, 6.0])
        .set("minHeight", 30.0)
        .set("align", "center")
        .set("justify", "center")
        .set("background", ink::REACTION)
        .set("radius", 8.0)
        .set("pressFeedback", "none")
        .set("role", "button")
        .set("accessibilityLabel", "Add Reaction")
        .set(
            "accessibilityId",
            format!("message.add_reaction:{}", message.id),
        )
        .on(&["press"])
        .with(picture("res://ic_mana_reaction", 18.0, 18.0, 0.0).set("tint", ink::SUBTLE))
}

fn reaction(reaction: &Reaction) -> Node {
    let (glyph, height, gap) = match &reaction.image {
        Some(image) => (
            picture(image, 20.0, 20.0, 0.0).set("scale", "fit"),
            28.0,
            8.0,
        ),
        None => (
            label(reaction.emoji.clone(), 18.0, 600, 24.012, ink::MUTED),
            32.333,
            4.0,
        ),
    };

    node("view")
        .set("direction", "row")
        .set("padding", [6.0, 4.0, 6.0, 4.0])
        .set("minHeight", height)
        .set("gap", gap)
        .set("align", "center")
        .set(
            "background",
            if reaction.mine {
                ink::REACTED
            } else {
                ink::REACTION
            },
        )
        .set("borderColor", if reaction.mine { ink::BLURPLE } else { 0 })
        .set("borderWidth", 1.0)
        .set("radius", 8.0)
        .set("pressFeedback", "none")
        .set("role", "imagebutton")
        .set(
            "accessibilityLabel",
            format!(
                "{}, {} reactions, press to {}",
                reaction.emoji,
                reaction.count,
                if reaction.mine { "unreact" } else { "react" }
            ),
        )
        .on(&["press", "longPress"])
        .with(glyph)
        .with(label(
            reaction.count.to_string(),
            14.0,
            600,
            18.0,
            if reaction.mine {
                ink::REACTED_COUNT
            } else {
                ink::MUTED
            },
        ))
}

type Span = Vec<(&'static str, Prop)>;

fn gap(width: f64) -> Span {
    vec![("text", NO_BREAK.into()), ("advance", width.into())]
}

fn quoted_chip(spans: Vec<Span>, color: u32, fill: u32, radius: f64) -> Vec<Span> {
    spans
        .into_iter()
        .map(|mut span| {
            span.extend([
                ("weight", 600.into()),
                ("color", color.into()),
                ("bg", fill.into()),
                ("bgRadius", radius.into()),
                ("bgHeight", 14.24.into()),
                ("scale", CHIP_SCALE.into()),
            ]);
            span
        })
        .collect()
}

fn quoted_tag(tag: &ServerTag) -> Vec<Span> {
    let badge = tag.badge.as_deref().map(|badge| {
        vec![
            ("text", NO_BREAK.into()),
            (
                "image",
                Prop::Map(vec![("uri", badge.into()), ("size", 9.493.into())]),
            ),
        ]
    });
    let name = vec![("text", tag.name.clone().into())];
    let spans = [
        Some(gap(3.56)),
        badge,
        Some(gap(1.78)),
        Some(name),
        Some(gap(3.56)),
    ];

    quoted_chip(
        spans.into_iter().flatten().collect(),
        ink::NORMAL,
        ink::CHIP,
        3.56,
    )
}

fn quoted_app_tag() -> Vec<Span> {
    quoted_chip(
        vec![gap(3.56), vec![("text", "APP".into())], gap(3.56)],
        ink::WHITE,
        ink::BLURPLE,
        2.67,
    )
}

fn media_icon() -> [Prop; 2] {
    let icon = vec![
        ("uri", "res://ic_mana_image".into()),
        ("size", 18.0.into()),
        ("tint", ink::SUBTLE.into()),
    ];

    [
        Prop::Map(vec![("text", " ".into())]),
        Prop::Map(vec![("text", "".into()), ("image", Prop::Map(icon))]),
    ]
}

fn quoted_text(reply: &Reply, writing: &Writing) -> Vec<Prop> {
    let hidden = reply.media || writing.plain(&reply.content).is_empty();

    let mut spans = if hidden {
        vec![Prop::Map(vec![
            ("text", "Tap to see attachment".into()),
            ("italic", true.into()),
        ])]
    } else {
        writing.quote(&reply.content)
    };

    if hidden || reply.pictured {
        spans.extend(media_icon());
    }

    spans
}

fn reply_line() -> Node {
    let floating = || node("stack").set("absolute", true);
    let bend = floating()
        .set("margin", [19.0, 8.0, -4.0, -4.0])
        .set("width", "fill")
        .set("height", "fill")
        .set("radiusTopLeft", 4.0)
        .set("borderColor", ink::REPLY_LINE)
        .set("borderWidth", 2.0);
    let foot = floating()
        .set("gravity", "bottom|start")
        .set("margin", [19.0, 0.0, 0.0, -1.0])
        .set("width", 2.0)
        .set("height", 1.0)
        .set("background", ink::REPLY_LINE);
    let tip = floating()
        .set("gravity", "top|start")
        .set("margin", [48.0, 8.0, 0.0, 0.0])
        .set("width", 1.0)
        .set("height", 2.0)
        .set("background", ink::REPLY_LINE);

    node("stack")
        .set("margin", [0.0, 0.0, 4.0, 0.0])
        .set("width", 48.0)
        .set("height", "fill")
        .set("minHeight", 19.0)
        .with(
            floating()
                .set("width", "fill")
                .set("height", "fill")
                .set("clip", true)
                .with(bend),
        )
        .with(foot)
        .with(tip)
}

fn reply(reply: &Reply, writing: &Writing) -> Node {
    let person = writing.person(&reply.author);
    let at = if reply.pinged { "@" } else { "" };
    let name = vec![
        ("text", format!("{at}{}", person.name).into()),
        ("weight", name_weight(&person).into()),
        ("color", name_color(&person).into()),
    ];
    let space = || vec![("text", " ".into())];
    let tags = person
        .tag
        .as_ref()
        .map(quoted_tag)
        .into_iter()
        .chain(person.bot.then(quoted_app_tag))
        .flat_map(|tag| [gap(2.0), space()].into_iter().chain(tag));
    let spans = std::iter::once(name)
        .chain(tags)
        .chain([space()])
        .map(Prop::Map)
        .chain(quoted_text(reply, writing))
        .collect();
    let words = node("text")
        .set("spans", Prop::List(spans))
        .set("color", ink::SUBTLE)
        .set("fontSize", QUOTED_SIZE)
        .set("fontWeight", 400)
        .set("lineHeight", QUOTED_LINE)
        .set("firstLineIndent", 22.0)
        .set("maxLines", 2)
        .set("width", "fill")
        .set("minHeight", 19.0);
    let face = picture(avatar_uri(&person), QUOTED_AVATAR, QUOTED_AVATAR, 9999.0)
        .set("absolute", true)
        .set("gravity", "top|start");

    node("view")
        .set("direction", "column")
        .set("padding", [14.0, 0.0, 16.0, 0.0])
        .set("width", "fill")
        .set("align", "start")
        .with(
            node("view")
                .set("direction", "row")
                .set("padding", [0.0, 0.0, 0.0, 4.0])
                .set("width", "fill")
                .set("align", "stretch")
                .set("pressFeedback", "none")
                .set("accessibilityTapLabel", "Scroll to message")
                .set("key", format!("{REPLY_TO}{}", reply.of))
                .on(&["press"])
                .with(reply_line())
                .with(node("stack").set("flex", 1.0).with(words).with(face)),
        )
}

fn welcome(message: &Message, person: &Person, writing: &Writing) -> Node {
    let sent = sent_at(&message.id);
    let pick = usize::try_from(sent.rem_euclid(13)).unwrap_or_default();
    let (before, after) = WELCOMES[pick];

    let piece =
        |text: String, color: u32| Prop::Map(vec![("text", text.into()), ("color", color.into())]);

    let spans = vec![
        piece(before.to_owned(), ink::SUBTLE),
        piece(person.name.clone(), name_color(person)),
        piece(after.to_owned(), ink::SUBTLE),
        piece(format!(" {}", writing.clock.short(sent)), ink::MUTED),
    ];

    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("width", "fill")
        .set("padding", [27.0, 0.0, 16.0, 2.0])
        .set("gap", 23.0)
        .with(picture("res://ic_mana_arrow_large_right", 18.0, 18.0, 0.0).set("tint", ink::ONLINE))
        .with(
            node("text")
                .set("spans", Prop::List(spans))
                .set("color", ink::SUBTLE)
                .set("fontSize", 16.0)
                .set("flex", 1.0),
        )
}

/// The address of a video's first picture, which Discord's media server makes when asked for a size.
pub fn still(video: &Picture) -> Picture {
    let url = if video.url.contains("format=") {
        video.url.clone()
    } else {
        video.url.replacen(MEDIA_HOST, CDN_HOST, 1)
    };

    Picture {
        url,
        ..video.clone()
    }
}

fn embeds(message: &Message, writing: &Writing) -> Vec<Node> {
    let mut place = message.images.len() + message.videos.len();

    message
        .embeds
        .iter()
        .map(|shown| {
            let first = place;
            place += shown.opened().len();

            embed(shown, &message.id, first, writing)
        })
        .collect()
}

fn extras(message: &Message, writing: &Writing) -> Option<Node> {
    let shown: Vec<Node> = gallery::gallery(message, writing)
        .into_iter()
        .chain(voice::bubble(message, writing))
        .chain(message.files.iter().map(|shared| file(&shared.name)))
        .chain(
            message
                .poll
                .as_ref()
                .map(|poll| polls::card(&message.id, poll, writing)),
        )
        .chain(embeds(message, writing))
        .chain(message.stickers.iter().map(sticker))
        .chain(parts::drawn(message, writing))
        .chain(message.whispered.then(|| bots::whisper(&message.id)))
        .collect();
    let reactions = (!message.reactions.is_empty()).then(|| {
        node("flow")
            .set("direction", "row")
            .set("padding", [0.0, 2.0, 0.0, 2.0])
            .set("gap", 4.0)
            .set("width", "fill")
            .all(message.reactions.iter().map(reaction))
            .with(add_reaction(message))
    });

    (!shown.is_empty() || reactions.is_some()).then(|| {
        node("view")
            .set("align", "start")
            .set("direction", "column")
            .set("gap", 4.0)
            .set("padding", [0.0, 4.0, 0.0, 0.0])
            .set("width", "fill")
            .all(shown)
            .maybe(reactions)
    })
}

fn content(message: &Message, leads: bool, writing: &Writing) -> Node {
    let words = if message.thinking {
        let name = writing.person(&message.author).name;
        vec![label(
            format!("{name} is thinking…"),
            16.0,
            400,
            20.0,
            ink::MUTED,
        )]
    } else {
        writing.message(message)
    };

    node("view")
        .set("width", "fill")
        .set(
            "voiceOverLeads",
            if leads { true.into() } else { Prop::Unset },
        )
        .set("align", "stretch")
        .set("accessibilityId", format!("message.content:{}", message.id))
        .set("rowActionsTarget", true)
        .set("accessibilityMessageReading", message.content.clone())
        .all(words)
}

fn row(message: &Message, leads: bool, answered: bool, writing: &Writing) -> Node {
    let fill = if answered { ink::ANSWERED } else { 0 };
    let person = writing.person(&message.author);
    let sent = writing.clock.spoken(sent_at(&message.id));
    let row = node("view")
        .set("direction", "column")
        .set("padding", [0.0, if leads { 16.0 } else { 0.0 }, 0.0, 0.0])
        .set("width", "fill")
        .set("background", 0)
        .set("pressFeedback", "none")
        .set("noPressHold", true)
        .set("pressCell", true)
        .set("align", "stretch")
        .set(
            "accessibilityLabel",
            format!("{}, {sent}, {}", person.name, message.content),
        )
        .set("accessibilityId", "message-row")
        .set("key", message.id.clone())
        .set("accessibilityText", person.name.clone())
        .set("rowActions", true)
        .set("pressDelay", 150);

    if message.joined {
        return row.with(welcome(message, &person, writing));
    }

    if let Some(notice) = &message.notice {
        return row
            .set("padding", Prop::Unset)
            .set(
                "rowActionsOmit",
                Prop::List(vec!["reply".into(), "edit".into()]),
            )
            .with(notices::row(message, notice, writing));
    }

    let words = node("view")
        .set("direction", "column")
        .set("flex", 1.0)
        .set("align", "start")
        .maybe(leads.then(|| {
            header(
                &message.id,
                &person,
                writing.starter == Some(message.author.as_str()),
                writing,
            )
        }))
        .maybe(message.forwarded.then(notices::forwarded))
        .maybe((!message.is_only_media()).then(|| content(message, leads, writing)))
        .maybe(extras(message, writing))
        .maybe(notices::thread_card(message, writing));

    let gutter = if leads {
        avatar(&message.id, &person)
    } else {
        node("view").set("width", 52.0).set("align", "stretch")
    };

    let body = node("view")
        .set("direction", "row")
        .set("width", "fill")
        .set("align", "stretch");

    let Some(quoted) = &message.reply else {
        let used = message
            .used
            .as_ref()
            .map(|used| bots::used(&writing.person(&used.person).name, &used.command));

        return row.maybe(used).with(
            body.set("padding", [16.0, 0.0, 16.0, 2.0])
                .set("background", fill)
                .with(gutter)
                .with(words),
        );
    };

    row.with(
        node("view")
            .set("direction", "column")
            .set("padding", [2.0, 0.0, 0.0, 2.0])
            .set("width", "fill")
            .set("align", "start")
            .set("background", fill)
            .with(reply(quoted, writing))
            .with(
                body.set("padding", [14.0, 0.0, 16.0, 0.0])
                    .with(gutter)
                    .with(words),
            ),
    )
}

fn day_divider(date: String) -> Node {
    let line = || {
        node("view")
            .set("margin", [9.0, 0.0, 9.0, 0.0])
            .set("height", 1.0)
            .set("flex", 1.0)
            .set("background", ink::DIVIDER)
            .set("align", "stretch")
    };

    node("view")
        .set("direction", "row")
        .set("padding", [4.0, 16.0, 4.0, 0.0])
        .set("width", "fill")
        .set("align", "center")
        .set("pressFeedback", "none")
        .set("role", "text")
        .set("accessibilityLabel", date.clone())
        .set("accessible", true)
        .with(line())
        .with(label(date, 12.0, 600, 16.008, ink::MUTED))
        .with(line())
}

pub fn intro(channel: &Channel) -> Node {
    let badge = node("view")
        .set("direction", "row")
        .set("width", 64.0)
        .set("height", 64.0)
        .set("align", "center")
        .set("justify", "center")
        .set("background", ink::CARD_SHEEN)
        .set("radius", 32.0)
        .with(picture("res://ic_mana_text", 32.0, 32.0, 0.0).set("tint", ink::PRIMARY));

    let line = |text: String, size: f64, weight: i32, height: f64, color: u32| {
        node("text")
            .set("text", text)
            .set("color", color)
            .set("fontSize", size)
            .set("fontWeight", weight)
            .set("lineHeight", height)
            .set("lineHeightExact", true)
    };

    node("view")
        .set("direction", "column")
        .set("padding", [12.0, 8.0, 12.0, 8.0])
        .set("width", "fill")
        .set("pressFeedback", "none")
        .set("align", "stretch")
        .with(badge)
        .with(
            line(
                format!("Welcome to #{}!", channel.name),
                24.0,
                600,
                32.0,
                ink::PRIMARY,
            )
            .set("margin", [0.0, 16.0, 0.0, 8.0])
            .set("role", "header"),
        )
        .with(
            line(
                format!("This is the start of the #{} channel.", channel.name),
                16.0,
                500,
                20.0,
                ink::NORMAL,
            )
            .set("margin", [0.0, 0.0, 0.0, 16.0]),
        )
}

pub fn beginning(person: &Person) -> Node {
    let line = |text: String, size: f64, weight: i32, height: f64, color: u32| {
        node("text")
            .set("text", text)
            .set("color", color)
            .set("fontSize", size)
            .set("fontWeight", weight)
            .set("lineHeight", height)
            .set("lineHeightExact", true)
    };

    node("view")
        .set("direction", "column")
        .set("padding", [16.0, 8.0, 16.0, 16.0])
        .set("width", "fill")
        .set("pressFeedback", "none")
        .set("align", "stretch")
        .with(picture(avatar_uri(person), 80.0, 80.0, 9999.0))
        .with(
            line(person.name.clone(), 24.0, 600, 32.0, ink::PRIMARY)
                .set("margin", [0.0, 12.0, 0.0, 0.0])
                .set("role", "header"),
        )
        .with(line(person.username.clone(), 20.0, 500, 24.0, ink::PRIMARY))
        .with(
            line(
                format!(
                    "This is the beginning of your direct message history with {}.",
                    person.name
                ),
                14.0,
                400,
                18.0,
                ink::SUBTLE,
            )
            .set("margin", [0.0, 12.0, 0.0, 0.0]),
        )
}

pub fn rows(messages: &[Message], writing: &Writing, replying: Option<&str>) -> Vec<Node> {
    let mut rows = Vec::new();
    let mut previous: Option<&Message> = None;
    let first_new = unread::unseen(messages, writing.read_to)
        .iter()
        .find(|message| !message.is_empty())
        .map(|message| message.id.as_str());

    for message in messages.iter().filter(|message| !message.is_empty()) {
        let sent = sent_at(&message.id);
        let same_day = previous.is_some_and(|previous| {
            writing.clock.day(sent_at(&previous.id)) == writing.clock.day(sent)
        });
        let follows = previous.is_some_and(|previous| {
            !previous.joined
                && previous.notice.is_none()
                && previous.author == message.author
                && sent - sent_at(&previous.id) < GROUP_MS
        });

        let is_first_new = first_new == Some(message.id.as_str());
        let date = (!same_day).then(|| writing.clock.date(sent));

        if is_first_new {
            rows.push(unread::new_line(date));
        } else {
            rows.extend(date.map(day_divider));
        }

        rows.push(row(
            message,
            !same_day
                || is_first_new
                || !follows
                || message.reply.is_some()
                || message.used.is_some(),
            replying == Some(message.id.as_str()),
            writing,
        ));
        previous = Some(message);
    }

    rows
}
