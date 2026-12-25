use crate::clock::sent_at;
use crate::ink;
use crate::message::{avatar_uri, name_color, name_weight, picture};
use crate::node::{Node, Prop, node};
use crate::snapshot::{Message, Notice, Thread};
use crate::text::{Writing, label};

pub const THREAD_CARD: &str = "thread-card:";
pub const PIN_NOTICE: &str = "pin-notice:";

const FACE: f64 = 18.0;
const FACE_GAP: f64 = 22.0;

fn piece(text: impl Into<String>, color: u32, weight: i32) -> Prop {
    Prop::Map(vec![
        ("text", text.into().into()),
        ("color", color.into()),
        ("weight", weight.into()),
    ])
}

fn said(notice: &Notice) -> Vec<Prop> {
    match notice {
        Notice::Boost => vec![piece(" just boosted the server!", ink::NORMAL, 400)],
        Notice::Pin(_) => vec![
            piece(" pinned ", ink::NORMAL, 400),
            piece("a message", ink::PRIMARY, 500),
            piece(" to this channel. See all ", ink::NORMAL, 400),
            piece("pinned messages", ink::PRIMARY, 500),
            piece(".", ink::NORMAL, 400),
        ],
        Notice::Thread(_, name) => vec![
            piece(" started a thread: ", ink::NORMAL, 400),
            piece(name.clone(), ink::PRIMARY, 700),
            piece(".", ink::NORMAL, 400),
        ],
        Notice::Call { missed: true, .. } => {
            vec![piece(" tried to call you.", ink::NORMAL, 400)]
        }
        Notice::Call {
            minutes: Some(minutes),
            ..
        } => {
            let unit = if *minutes == 1 { "minute" } else { "minutes" };

            vec![piece(
                format!(" started a call that lasted {minutes} {unit}."),
                ink::NORMAL,
                400,
            )]
        }
        Notice::Call { .. } => vec![piece(" started a call.", ink::NORMAL, 400)],
        Notice::Poll(_, question, winner) => {
            let end = if winner.is_empty() {
                " has closed.".to_owned()
            } else {
                format!(" has closed. The winner was {winner}.")
            };

            vec![
                piece("'s poll ", ink::NORMAL, 400),
                piece(question.clone(), ink::PRIMARY, 700),
                piece(end, ink::NORMAL, 400),
            ]
        }
    }
}

fn target(message: &Message, notice: &Notice) -> String {
    match notice {
        Notice::Boost | Notice::Call { .. } => message.id.clone(),
        Notice::Pin(message) | Notice::Poll(message, ..) => format!("{PIN_NOTICE}{message}"),
        Notice::Thread(thread, _) => format!("{THREAD_CARD}{thread}"),
    }
}

pub fn row(message: &Message, notice: &Notice, writing: &Writing) -> Node {
    let person = writing.person(&message.author);

    let icon = match notice {
        Notice::Boost => "res://ic_mana_boost_gem",
        Notice::Pin(_) => "res://ic_mana_pin",
        Notice::Call { missed: true, .. } => "res://ic_mana_phone_hang_up",
        Notice::Call { .. } => "res://ic_mana_phone_call",
        Notice::Thread(..) => "res://ic_mana_thread",
        Notice::Poll(..) => "res://ic_mana_polls",
    };

    let time = Prop::Map(vec![
        (
            "text",
            format!(" {}", writing.clock.short(sent_at(&message.id))).into(),
        ),
        ("color", ink::MUTED.into()),
        ("weight", 500.into()),
        ("scale", 0.75.into()),
    ]);
    let mut spans = vec![piece(
        person.name.clone(),
        name_color(&person),
        name_weight(&person),
    )];
    spans.extend(said(notice));
    spans.push(time);

    let badge = node("view")
        .set("direction", "row")
        .set("padding", [0.0, 3.0, 0.0, 0.0])
        .set("width", 66.0)
        .set("align", "start")
        .set("justify", "center")
        .with(picture(icon, 18.0, 18.0, 0.0).set("tint", ink::SUBTLE));
    let words = node("text")
        .set("spans", Prop::List(spans))
        .set("color", ink::NORMAL)
        .set("fontSize", 16.0)
        .set("fontWeight", 400)
        .set("width", "fill");

    node("view")
        .set("direction", "row")
        .set("padding", [2.0, 2.0, 32.0, 2.0])
        .set("margin", [0.0, 12.0, 0.0, 0.0])
        .set("width", "fill")
        .set("align", "stretch")
        .set("pressFeedback", "none")
        .set("accessibilityLabel", person.name.clone())
        .set("key", target(message, notice))
        .on(&["press"])
        .with(badge)
        .with(
            node("view")
                .set("flex", 1.0)
                .set("minHeight", 21.6667)
                .set("align", "stretch")
                .with(words),
        )
}

fn last_words(thread: &Thread, writing: &Writing) -> Option<Node> {
    let last = writing
        .snapshot
        .messages
        .get(&thread.channel.id)?
        .iter()
        .skip(1)
        .rfind(|message| !message.is_empty())?;
    let person = writing.person(&last.author);
    let spans = vec![
        piece(person.name.clone(), name_color(&person), 700),
        piece(" ", ink::SUBTLE, 500),
        piece(writing.plain(&last.content), ink::SUBTLE, 500),
    ];

    Some(
        node("stack")
            .set("margin", [0.0, 2.0, 0.0, 0.0])
            .set("width", "fill")
            .set("minHeight", FACE)
            .with(
                node("text")
                    .set("spans", Prop::List(spans))
                    .set("color", ink::SUBTLE)
                    .set("fontSize", 14.0)
                    .set("fontWeight", 500)
                    .set("lineHeight", 18.676)
                    .set("firstLineIndent", FACE_GAP)
                    .set("maxLines", 2),
            )
            .with(
                picture(avatar_uri(&person), FACE, FACE, 9999.0)
                    .set("absolute", true)
                    .set("paddingBox", true)
                    .set("gravity", "top|start"),
            ),
    )
}

pub fn thread_card(message: &Message, writing: &Writing) -> Option<Node> {
    let thread = writing.snapshot.thread(&message.id)?;
    let is_post = writing
        .snapshot
        .channel(thread.channel.parent.as_deref()?)
        .is_none_or(|parent| parent.kind == "forum");

    if is_post {
        return None;
    }

    let plural = if thread.count == 1 { "" } else { "s" };
    let title = node("view")
        .set("direction", "row")
        .set("width", "fill")
        .set("align", "center")
        .with(
            node("view")
                .set("flex", 1.0)
                .set("minWidth", 0.0)
                .set("align", "stretch")
                .set("accessibilityLabel", thread.channel.name.clone())
                .with(label(
                    thread.channel.name.clone(),
                    14.0,
                    600,
                    18.676,
                    ink::PRIMARY,
                )),
        )
        .with(
            node("view")
                .set("margin", [8.0, 0.0, 0.0, 0.0])
                .set("align", "stretch")
                .set("role", "button")
                .set(
                    "accessibilityLabel",
                    format!("{} Message{plural}", thread.count),
                )
                .with(label(
                    format!("{} \u{203a}", thread.count),
                    14.0,
                    600,
                    18.676,
                    ink::LINK,
                )),
        );
    let card = node("view")
        .set("direction", "column")
        .set("padding", [16.0, 8.0, 16.0, 8.0])
        .set("width", "fill")
        .set("align", "start")
        .set("background", ink::TILE)
        .set("radius", 12.0)
        .set("borderColor", ink::LINE)
        .set("borderWidth", 1.0)
        .set("pressFeedback", "none")
        .set("key", format!("{THREAD_CARD}{}", thread.channel.id))
        .on(&["press"])
        .with(title)
        .maybe(last_words(thread, writing));

    Some(
        node("view")
            .set("padding", [0.0, 4.0, 0.0, 0.0])
            .set("width", "fill")
            .set("align", "stretch")
            .set("accessibilityId", "thread-card-accessory")
            .with(card),
    )
}

pub fn forwarded() -> Node {
    node("view")
        .set("direction", "row")
        .set("gap", 4.0)
        .set("align", "center")
        .set("margin", [0.0, 0.0, 0.0, 2.0])
        .with(
            picture("res://ic_mana_arrow_angle_right_up", 16.0, 16.0, 0.0).set("tint", ink::SUBTLE),
        )
        .with(label("Forwarded", 14.0, 500, 18.0, ink::SUBTLE).set("italic", true))
}

pub fn thread_intro(thread: &Thread, writing: &Writing) -> Node {
    let owner = writing.person(&thread.owner);

    node("view")
        .set("direction", "column")
        .set("padding", [12.0, 8.0, 12.0, 8.0])
        .set("width", "fill")
        .set("pressFeedback", "none")
        .set("align", "stretch")
        .with(
            node("view")
                .set("direction", "row")
                .set("width", 64.0)
                .set("height", 64.0)
                .set("align", "center")
                .set("justify", "center")
                .set("background", ink::CARD_SHEEN)
                .set("radius", 32.0)
                .with(
                    picture("res://ic_mana_thread", 32.0, 32.0, 0.0)
                        .set("tint", ink::PRIMARY)
                        .set("accessibilityLabel", "Thread"),
                ),
        )
        .with(
            label(thread.channel.name.clone(), 24.0, 600, 32.0, ink::PRIMARY)
                .set("maxLines", Prop::Unset)
                .set("margin", [0.0, 16.0, 0.0, 8.0])
                .set("role", "header"),
        )
        .with(
            node("text")
                .set(
                    "spans",
                    Prop::List(vec![
                        piece("Started by ", ink::NORMAL, 500),
                        piece(owner.name.clone(), name_color(&owner), 600),
                    ]),
                )
                .set("color", ink::NORMAL)
                .set("fontSize", 16.0)
                .set("fontWeight", 500)
                .set("lineHeight", 20.0)
                .set("lineHeightExact", true),
        )
}
