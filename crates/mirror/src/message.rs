use crate::clock::sent_at;
use crate::ink;
use crate::node::Prop;
use crate::node::{Node, node};
use crate::snapshot::{Channel, Embed, Message, Person, Picture, Reaction, Reply};
use crate::text::{Piece, Writing, emoji_span, emoji_uri, label, pieces};

const GROUP_MS: i64 = 420_000;
const MEDIA_WIDTH: f64 = 309.0;
const MEDIA_HEIGHT: f64 = 300.0;
const EMBED_MEDIA_WIDTH: f64 = 277.0;
const THUMBNAIL: f64 = 60.0;
const REACTION_EMOJI: f64 = 16.0;
pub const DEFAULT_AVATAR: &str = "/discord-icons/default_avatar_0.png";
const CDN_HOST: &str = "https://cdn.discordapp.com/attachments/";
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

fn name_color(person: &Person) -> u32 {
    ink::of(person.color.as_deref()).unwrap_or(ink::PRIMARY)
}

fn picture(url: &str, width: f64, height: f64, radius: f64) -> Node {
    node("image")
        .set("uri", url)
        .set("width", width)
        .set("height", height)
        .set("radius", radius)
}

fn avatar_uri(person: &Person) -> &str {
    person.avatar.as_deref().unwrap_or(DEFAULT_AVATAR)
}

fn avatar(id: &str, person: &Person) -> Node {
    let face = picture(avatar_uri(person), 40.0, 40.0, 9999.0)
        .set("placeholder", "res://rn_default_avatar_0")
        .set("absolute", true)
        .set("gravity", "top|start")
        .set("margin", [4.0, 4.0, 0.0, 0.0])
        .set("fullResolution", "auto")
        .set("wholeSource", true);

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
                .with(face),
        )
}

fn app_tag() -> Node {
    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("height", 16.0)
        .set("radius", 4.0)
        .set("padding", [4.0, 0.0, 4.0, 0.0])
        .set("background", ink::BLURPLE)
        .with(label("APP", 10.0, 600, 13.0, ink::PRIMARY))
}

fn header(id: &str, person: &Person, writing: &Writing) -> Node {
    let sent = sent_at(id);
    let author = label(person.name.clone(), 16.0, 500, 21.344, name_color(person))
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

    node("view")
        .set("direction", "row")
        .set("flexBasis", "auto")
        .set("gap", 4.0)
        .set("flex", 1.0)
        .set("align", "center")
        .set("voiceOverLeads", true)
        .with(
            node("view")
                .set("direction", "row")
                .set("gap", 4.0)
                .set("shrink", true)
                .set("align", "center")
                .with(author)
                .maybe(person.bot.then(app_tag)),
        )
        .with(time)
}

fn fitted(image: &Picture, width: f64, height: f64) -> (f64, f64) {
    let (own_width, own_height) = (f64::from(image.width), f64::from(image.height));
    let scale = (width / own_width).min(height / own_height).min(1.0);

    ((own_width * scale).round(), (own_height * scale).round())
}

fn sized(url: &str, width: f64, height: f64) -> String {
    match url.strip_prefix(CDN_HOST) {
        Some(path) => {
            let joint = if path.contains('?') { "&" } else { "?" };
            let path = path.trim_end_matches('&');
            format!(
                "{MEDIA_HOST}{path}{joint}format=webp&width={}&height={}",
                width * 2.0,
                height * 2.0
            )
        }
        None => url.to_owned(),
    }
}

fn media(image: &Picture, width: f64, height: f64) -> Node {
    let (shown_width, shown_height) = fitted(image, width, height);

    node("stack")
        .set("pressFeedback", "none")
        .set("role", "imagebutton")
        .set("accessibilityLabel", "Image")
        .set("rowActionsTarget", true)
        .on(&["press"])
        .with(
            picture(
                &sized(&image.url, shown_width, shown_height),
                shown_width,
                shown_height,
                8.0,
            )
            .set("background", ink::CODE)
            .set("borderCurve", "continuous"),
        )
}

fn file(name: &str) -> Node {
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

fn column(children: Vec<Node>) -> Node {
    node("view")
        .set("align", "stretch")
        .set("width", "fill")
        .all(children)
}

fn clip(video: &Picture) -> Node {
    let (width, height) = fitted(video, MEDIA_WIDTH, MEDIA_HEIGHT);

    node("player")
        .set("uri", video.url.as_str())
        .set("width", width)
        .set("height", height)
        .set("radius", 8.0)
        .set("loop", true)
        .set("muted", true)
}

fn embed_media(embed: &Embed) -> Option<Node> {
    embed
        .video
        .as_ref()
        .filter(|_| embed.kind != "image")
        .map(clip)
        .or_else(|| {
            embed
                .thumbnail
                .as_ref()
                .map(|image| media(image, MEDIA_WIDTH, MEDIA_HEIGHT))
        })
}

fn embed(embed: &Embed, writing: &Writing) -> Node {
    if let Some(shown) = embed.is_media().then(|| embed_media(embed)).flatten() {
        return shown;
    }

    let spacious = embed.kind == "video";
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
        .maybe(
            embed
                .author
                .as_ref()
                .map(|text| plain(text, 14.0, 600, ink::NORMAL)),
        )
        .maybe(
            embed
                .title
                .as_ref()
                .map(|text| column(writing.embed(text, 700))),
        )
        .maybe(
            embed
                .description
                .as_ref()
                .map(|text| column(writing.embed(text, 400))),
        );
    let thumbnail = embed
        .thumbnail
        .as_ref()
        .filter(|_| !spacious)
        .map(|image| media(image, THUMBNAIL, THUMBNAIL));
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
        .maybe(
            embed
                .image
                .as_ref()
                .or(embed.thumbnail.as_ref().filter(|_| spacious))
                .map(|image| media(image, EMBED_MEDIA_WIDTH, MEDIA_HEIGHT)),
        );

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

fn reaction(reaction: &Reaction) -> Node {
    let image = reaction
        .image
        .clone()
        .unwrap_or_else(|| emoji_uri(&reaction.emoji));
    let glyph = emoji_span(&reaction.emoji, image, REACTION_EMOJI, ink::PRIMARY, 0);

    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("gap", 6.0)
        .set("height", 32.0)
        .set("padding", [8.0, 0.0, 8.0, 0.0])
        .set("radius", 8.0)
        .set("background", ink::TILE)
        .set("role", "button")
        .set(
            "accessibilityLabel",
            format!("{}, {} reactions", reaction.emoji, reaction.count),
        )
        .on(&["press", "longPress"])
        .with(
            node("text")
                .set("spans", Prop::List(vec![glyph]))
                .set("fontSize", REACTION_EMOJI)
                .set("lineHeight", 20.0)
                .set("color", ink::PRIMARY),
        )
        .with(label(
            reaction.count.to_string(),
            14.0,
            600,
            18.0,
            ink::SUBTLE,
        ))
}

fn reply(reply: &Reply, writing: &Writing) -> Node {
    let person = writing.person(&reply.author);
    let quoted = writing.plain(&reply.content);
    let quoted = if quoted.is_empty() {
        "Tap to see attachment".to_owned()
    } else {
        quoted
    };
    let spans = pieces(&quoted)
        .into_iter()
        .enumerate()
        .map(|(index, piece)| match piece {
            Piece::Plain(text) => {
                Prop::Map(vec![("text", text.into()), ("color", ink::SUBTLE.into())])
            }
            Piece::Emoji(emoji) => emoji_span(&emoji, emoji_uri(&emoji), 14.0, ink::SUBTLE, index),
        })
        .collect();

    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("width", "fill")
        .set("height", 20.0)
        .set("padding", [35.0, 0.0, 16.0, 0.0])
        .set("margin", [0.0, 0.0, 0.0, 4.0])
        .set("gap", 4.0)
        .with(
            node("view")
                .set("width", 29.0)
                .set("height", 12.0)
                .set("margin", [0.0, 10.0, 0.0, 0.0])
                .set("borderColor", ink::HIDDEN)
                .set("borderWidth", 2.0)
                .set(
                    "borderSides",
                    Prop::List(vec![2.0.into(), 2.0.into(), 0.0.into(), 0.0.into()]),
                )
                .set("radiusTopLeft", 6.0),
        )
        .with(picture(avatar_uri(&person), 16.0, 16.0, 8.0))
        .with(label(
            person.name.clone(),
            14.0,
            500,
            18.0,
            name_color(&person),
        ))
        .with(
            node("text")
                .set("spans", Prop::List(spans))
                .set("color", ink::SUBTLE)
                .set("fontSize", 14.0)
                .set("lineHeight", 18.0)
                .set("maxLines", 1)
                .set("flex", 1.0),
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

fn extras(message: &Message, writing: &Writing) -> Option<Node> {
    let shown: Vec<Node> = message
        .images
        .iter()
        .map(|image| media(image, MEDIA_WIDTH, MEDIA_HEIGHT))
        .chain(message.files.iter().map(|name| file(name)))
        .chain(message.embeds.iter().map(|shown| embed(shown, writing)))
        .collect();
    let reactions = (!message.reactions.is_empty()).then(|| {
        node("flow")
            .set("direction", "row")
            .set("gap", 4.0)
            .set("width", "fill")
            .all(message.reactions.iter().map(reaction))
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

fn content(message: &Message, writing: &Writing) -> Node {
    let words = if message.is_only_media() {
        Vec::new()
    } else {
        writing.message(&message.content, message.edited)
    };

    node("view")
        .set("width", "fill")
        .set("voiceOverLeads", true)
        .set("align", "stretch")
        .set("accessibilityId", format!("message.content:{}", message.id))
        .set("rowActionsTarget", true)
        .set("accessibilityMessageReading", message.content.clone())
        .all(words)
}

fn row(message: &Message, leads: bool, writing: &Writing) -> Node {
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
        .set("accessibilityText", person.name.clone())
        .set("rowActions", true)
        .set("pressDelay", 150);

    if message.joined {
        return row.with(welcome(message, &person, writing));
    }

    let words = node("view")
        .set("direction", "column")
        .set("flex", 1.0)
        .set("align", "start")
        .maybe(leads.then(|| header(&message.id, &person, writing)))
        .with(content(message, writing))
        .maybe(extras(message, writing));
    let gutter = if leads {
        avatar(&message.id, &person)
    } else {
        node("view")
            .set("width", 40.0)
            .set("height", 1.0)
            .set("margin", [0.0, 0.0, 12.0, 0.0])
    };

    row.maybe(message.reply.as_ref().map(|quoted| reply(quoted, writing)))
        .with(
            node("view")
                .set("direction", "row")
                .set("padding", [16.0, 0.0, 16.0, 2.0])
                .set("width", "fill")
                .set("background", 0)
                .set("align", "stretch")
                .with(gutter)
                .with(words),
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
        .set("width", 64.0)
        .set("height", 64.0)
        .set("radius", 9999.0)
        .set("background", ink::TILE)
        .set("align", "center")
        .set("justify", "center")
        .with(
            node("image")
                .set("uri", "res://ic_mana_text")
                .set("tint", ink::PRIMARY)
                .set("width", 26.0)
                .set("height", 26.0),
        );

    node("view")
        .set("direction", "column")
        .set("align", "start")
        .set("width", "fill")
        .set("gap", 8.0)
        .set("padding", [12.0, 16.0, 12.0, 8.0])
        .with(badge)
        .with(
            label(
                format!("Welcome to #{}!", channel.name),
                24.0,
                700,
                32.0,
                ink::PRIMARY,
            )
            .set("margin", [0.0, 10.0, 0.0, 0.0]),
        )
        .with(label(
            format!("This is the start of the #{} channel.", channel.name),
            16.0,
            500,
            20.0,
            ink::PRIMARY,
        ))
}

pub fn rows(messages: &[Message], writing: &Writing) -> Vec<Node> {
    let mut rows = Vec::new();
    let mut previous: Option<&Message> = None;

    for message in messages.iter().filter(|message| !message.is_empty()) {
        let sent = sent_at(&message.id);
        let same_day = previous.is_some_and(|previous| {
            writing.clock.day(sent_at(&previous.id)) == writing.clock.day(sent)
        });
        let follows = previous.is_some_and(|previous| {
            !previous.joined
                && previous.author == message.author
                && sent - sent_at(&previous.id) < GROUP_MS
        });

        if !same_day {
            rows.push(day_divider(writing.clock.date(sent)));
        }

        rows.push(row(
            message,
            !same_day || !follows || message.reply.is_some(),
            writing,
        ));
        previous = Some(message);
    }

    rows
}
