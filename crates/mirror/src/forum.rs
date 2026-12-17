use crate::clock::sent_at;
use crate::forward::tick;
use crate::ink;
use crate::message::{name_color, name_weight, picture};
use crate::node::{Node, Prop, node};
use crate::snapshot::{Channel, Message, Order, Snapshot, Tag, Thread};
use crate::text::{Writing, label};

const DAY_MS: i64 = 86_400_000;
const MONTH_DAYS: i64 = 30;
const YEAR_DAYS: i64 = 365;

fn newest(snapshot: &Snapshot, thread: &Thread) -> i64 {
    snapshot
        .messages
        .get(&thread.channel.id)
        .and_then(|messages| messages.last())
        .map_or_else(
            || sent_at(&thread.channel.id),
            |message| sent_at(&message.id),
        )
}

pub fn posts<'a>(
    snapshot: &'a Snapshot,
    forum: &str,
    order: Order,
    tags: &[String],
) -> Vec<&'a Thread> {
    let mut posts: Vec<&Thread> = snapshot
        .threads
        .iter()
        .filter(|thread| thread.channel.parent.as_deref() == Some(forum))
        .filter(|thread| tags.is_empty() || tags.iter().any(|tag| thread.applied.contains(tag)))
        .collect();
    posts.sort_by_key(|thread| {
        let at = match order {
            Order::Active => newest(snapshot, thread),
            Order::Posted => sent_at(&thread.channel.id),
        };

        (!thread.pinned, thread.archived, std::cmp::Reverse(at))
    });

    posts
}

fn age(writing: &Writing, at: i64) -> String {
    let days = (writing.clock.now_ms - at) / DAY_MS;

    if days >= YEAR_DAYS {
        ">1y ago".to_owned()
    } else if days >= MONTH_DAYS {
        ">30d ago".to_owned()
    } else {
        writing.clock.ago(at).0 + " ago"
    }
}

fn comments(count: u64) -> Node {
    let spoken = if count == 1 {
        "1 Comment".to_owned()
    } else {
        format!("{count} Comments")
    };

    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("accessibilityLabel", spoken)
        .with(
            picture("res://ic_mana_chat", 16.0, 16.0, 0.0)
                .set("margin", [0.0, 0.0, 4.0, 0.0])
                .set("tint", ink::MUTED),
        )
        .with(label(count.to_string(), 14.0, 600, 18.0, ink::MUTED))
}

fn card(thread: &Thread, writing: &Writing, order: Order) -> Node {
    let snapshot = writing.snapshot;
    let channel = &thread.channel;
    let messages = snapshot.messages.get(&channel.id);
    let first = messages
        .and_then(|messages| messages.first())
        .filter(|message| message.id == channel.id);
    let author = writing.person(&thread.owner);
    let at = match order {
        Order::Active => newest(snapshot, thread),
        Order::Posted => sent_at(&channel.id),
    };
    let preview = first
        .map(|message| writing.plain(&message.content))
        .filter(|preview| !preview.is_empty());
    let heading = node("view")
        .set("direction", "row")
        .set("margin", [0.0, 0.0, 0.0, 6.0])
        .set("align", "center")
        .with(
            label(
                author.name.clone(),
                14.0,
                name_weight(&author),
                18.0,
                name_color(&author),
            )
            .set("margin", [0.0, 0.0, 8.0, 0.0])
            .set("opacity", 0.8),
        )
        .with(label(age(writing, at), 12.0, 400, 18.0, ink::MUTED).set("minHeight", 18.0));
    let words = node("view")
        .set("direction", "column")
        .set("minWidth", 0.0)
        .set("flex", 1.0)
        .set("align", "stretch")
        .with(heading)
        .with(
            label(channel.name.clone(), 16.0, 600, 22.0, ink::MUTED)
                .set("maxLines", 2)
                .set("margin", [0.0, 0.0, 0.0, 6.0]),
        )
        .maybe(preview.map(|preview| {
            node("view")
                .set("gravity", "start|top")
                .set("align", "stretch")
                .with(
                    label(preview, 14.0, 500, 18.0, ink::MUTED)
                        .set("maxLines", 2)
                        .set("width", "fill"),
                )
        }));
    let body = node("view")
        .set("direction", "column")
        .set("padding", [13.0, 13.0, 13.0, 13.0])
        .set("width", "fill")
        .set("minHeight", 110.0)
        .set("background", ink::CARD)
        .set("radius", 16.0)
        .set("borderColor", ink::CARD_LINE)
        .set("borderWidth", 1.0)
        .set("align", "stretch")
        .with(
            node("view")
                .set("direction", "column")
                .set("margin", [0.0, 0.0, 0.0, 12.0])
                .set("width", "fill")
                .set("align", "stretch")
                .with(
                    node("view")
                        .set("direction", "row")
                        .set("align", "start")
                        .with(words),
                ),
        )
        .with(
            node("view")
                .set("direction", "row")
                .set("align", "center")
                .with(comments(thread.count)),
        );

    node("view")
        .set("direction", "row")
        .set("margin", [0.0, 0.0, 0.0, 12.0])
        .set("width", "fill")
        .set("pressFeedback", "none")
        .set("align", "stretch")
        .set("role", "button")
        .set("accessibilityKeepsChildren", true)
        .set("key", format!("forum-post:{}", channel.id))
        .set(
            "accessibilityLabel",
            format!("{}, {}", channel.name, author.name),
        )
        .on(&["accessibilityAction"])
        .with(body)
}

fn older() -> Node {
    node("view")
        .set("width", "fill")
        .set("align", "stretch")
        .set("pressable", false)
        .with(
            node("view")
                .set("padding", [4.0, 12.0, 0.0, 12.0])
                .set("width", "fill")
                .set("align", "stretch")
                .with(label("Older Posts", 12.0, 700, 16.0, ink::MUTED).set("role", "header")),
        )
}

pub fn empty(forum: &Channel, filtered: bool) -> Node {
    let (title, about) = if filtered {
        (
            "There are no posts with this tag yet!".to_owned(),
            "Be the first to start a conversation with this tag".to_owned(),
        )
    } else {
        (
            "Be the first to start the conversation!".to_owned(),
            format!("What do you want to post about in #{}?", forum.name),
        )
    };
    let centred = |words: Node| {
        words
            .set("textAlign", "center")
            .set("maxLines", Prop::Unset)
    };

    node("view")
        .set("direction", "column")
        .set("margin", [0.0, 0.0, 0.0, 185.0])
        .set("width", "fill")
        .set("flex", 1.0)
        .set("align", "center")
        .set("justify", "center")
        .with(picture("res://rn_forum_empty_dark", 120.0, 80.0, 0.0).set("fade", false))
        .with(
            centred(label(title, 20.0, 600, 24.0, ink::PRIMARY))
                .set("margin", [20.0, 16.0, 20.0, 0.0])
                .set("role", "header"),
        )
        .with(
            centred(label(about, 14.0, 500, 18.0, ink::NORMAL))
                .set("margin", [20.0, 4.0, 20.0, 0.0]),
        )
}

fn tag_row(tag: &Tag, picked: bool, first: bool, last: bool) -> Node {
    let corner = |rounded: bool| if rounded { 12.0 } else { 0.0 };
    let glyph = node("view")
        .set("direction", "row")
        .set("margin", [0.0, 0.0, 4.0, 0.0])
        .set("width", 18.0)
        .set("height", 18.0)
        .set("align", "center")
        .set("justify", "center")
        .maybe(
            tag.emoji
                .as_ref()
                .map(|emoji| label(emoji.clone(), 14.0, 400, 18.0, ink::PRIMARY)),
        )
        .maybe(
            tag.image
                .as_deref()
                .map(|image| picture(image, 18.0, 18.0, 0.0)),
        );

    node("view")
        .set("direction", "column")
        .set("width", "fill")
        .set("background", ink::TILE_FAINT)
        .set("radiusTopLeft", corner(first))
        .set("radiusTopRight", corner(first))
        .set("radiusBottomLeft", corner(last))
        .set("radiusBottomRight", corner(last))
        .set("pressFeedback", "none")
        .set("align", "stretch")
        .set("role", "switch")
        .set("accessibilityLabel", tag.name.clone())
        .set("accessibilitySelected", picked)
        .set("accessibilityChecked", picked)
        .set("accessibilityId", "forum-tag")
        .set("key", format!("forum-tag:{}", tag.id))
        .set("pressDelay", 130)
        .on(&["press"])
        .with(
            node("view")
                .set("direction", "row")
                .set("padding", [12.0, 12.0, 12.0, 12.0])
                .set("width", "fill")
                .set("minHeight", 56.0)
                .set("align", "center")
                .with(
                    node("view")
                        .set("direction", "row")
                        .set("margin", [0.0, 0.0, 12.0, 0.0])
                        .set("minWidth", 32.0)
                        .set("align", "center")
                        .set("justify", "center")
                        .with(glyph),
                )
                .with(
                    node("view")
                        .set("direction", "column")
                        .set("flex", 1.0)
                        .set("align", "stretch")
                        .with(label(tag.name.clone(), 16.0, 500, 20.0, ink::PRIMARY)),
                )
                .with(tick(picked)),
        )
}

fn tag_line() -> Node {
    node("view")
        .set("padding", [56.0, 0.0, 0.0, 0.0])
        .set("margin", [0.0, -1.0, 0.0, 0.0])
        .set("width", "fill")
        .set("height", 1.0)
        .set("align", "stretch")
        .with(
            node("view")
                .set("width", "fill")
                .set("height", 1.0)
                .set("background", ink::LINE)
                .set("align", "stretch"),
        )
}

pub fn tag_rows(tags: &[Tag], picked: &[String]) -> Vec<Node> {
    tags.iter()
        .enumerate()
        .flat_map(|(place, tag)| {
            let row = tag_row(
                tag,
                picked.contains(&tag.id),
                place == 0,
                place + 1 == tags.len(),
            );

            [(place > 0).then(tag_line), Some(row)]
        })
        .flatten()
        .collect()
}

pub fn list(writing: &Writing, forum: &Channel, order: Order, tags: &[String]) -> Vec<Node> {
    let mut rows = Vec::new();
    let mut divided = false;

    for thread in posts(writing.snapshot, &forum.id, order, tags) {
        if thread.archived && !divided {
            rows.push(older());
            divided = true;
        }

        rows.push(card(thread, writing, order));
    }

    rows
}

pub fn intro(thread: &Thread) -> Node {
    let face = picture("res://ic_mana_chat", 32.0, 32.0, 0.0).set("tint", ink::PRIMARY);

    node("view")
        .set("direction", "column")
        .set("padding", [12.0, 8.0, 12.0, 8.0])
        .set("width", "fill")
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
                    node("view")
                        .set("align", "stretch")
                        .set("accessibilityLabel", "Forum Post")
                        .set("accessible", true)
                        .with(face),
                ),
        )
        .with(
            label(thread.channel.name.clone(), 24.0, 600, 32.0, ink::PRIMARY)
                .set("maxLines", 0)
                .set("margin", [0.0, 16.0, 0.0, 0.0])
                .set("role", "header"),
        )
}

fn bar_button(id: &str, name: &str) -> Node {
    node("view")
        .set("direction", "row")
        .set("padding", [8.0, 4.0, 8.0, 4.0])
        .set("align", "center")
        .set("background", ink::CARD)
        .set("radius", 4.0)
        .set("pressFeedback", "none")
        .set("noPressHold", true)
        .set("role", "button")
        .set("accessibilityLabel", name.to_owned())
        .set("accessibilityId", id.to_owned())
        .set("controlTap", true)
        .on(&["press"])
}

fn follow(followed: bool) -> Node {
    let (name, image, color) = if followed {
        ("Following", "res://ic_mana_checkmark_large", ink::FOLLOWED)
    } else {
        ("Follow", "res://ic_mana_bell", ink::SUBTLE)
    };

    bar_button("forum-follow", name)
        .set("margin", [0.0, 2.0, 4.0, 2.0])
        .set("gap", 4.0)
        .with(picture(image, 20.0, 20.0, 0.0).set("tint", color))
        .with(label(name, 14.0, 600, 18.0, color))
}

pub fn bar(thread: &Thread, message: &Message) -> Node {
    let react = node("view")
        .set("direction", "row")
        .set("padding", [8.0, 6.0, 8.0, 6.0])
        .set("minHeight", 30.0)
        .set("align", "center")
        .set("justify", "center")
        .set("background", ink::REACTION)
        .set("radius", 8.0)
        .set("role", "button")
        .set("accessibilityLabel", "Add Reaction")
        .set(
            "accessibilityId",
            format!("message.add_reaction:{}", message.id),
        )
        .on(&["press"])
        .with(picture("res://ic_mana_reaction", 18.0, 18.0, 0.0).set("tint", ink::SUBTLE));
    let line = node("view")
        .set("margin", [0.0, 8.0, 0.0, 0.0])
        .set("width", "fill")
        .set("height", 1.0)
        .set("background", ink::LINE)
        .set("align", "stretch")
        .set("accessibilityId", "forum-post-bar-divider");
    let band = node("view")
        .set("width", "fill")
        .set("height", 8.0)
        .set("background", ink::CARD)
        .set("align", "stretch")
        .set("accessibilityId", "forum-post-bar-band");

    node("view")
        .set("direction", "column")
        .set("padding", [0.0, 0.0, 0.0, 2.0])
        .set("margin", [0.0, 2.0, 0.0, 0.0])
        .set("width", "fill")
        .set("align", "stretch")
        .with(line)
        .with(
            node("view")
                .set("direction", "row")
                .set("padding", [12.0, 8.0, 12.0, 8.0])
                .set("align", "center")
                .with(
                    node("flow")
                        .set("direction", "row")
                        .set("padding", [0.0, 2.0, 4.0, 2.0])
                        .set("minWidth", 0.0)
                        .set("gap", 4.0)
                        .set("flex", 1.0)
                        .set("align", "center")
                        .set("clip", true)
                        .with(react),
                )
                .with(follow(thread.followed))
                .with(
                    bar_button("forum-share", "Share Link").with(
                        picture("res://ic_mana_link", 20.0, 20.0, 0.0).set("tint", ink::SUBTLE),
                    ),
                ),
        )
        .with(band)
}
