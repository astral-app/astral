use crate::clock::sent_at;
use crate::ink;
use crate::message::{name_color, picture};
use crate::node::{Node, node};
use crate::snapshot::{Channel, Message, Thread};
use crate::text::{Writing, label};

fn chevron() -> Node {
    node("view")
        .set("direction", "row")
        .set("margin", [8.0, 0.0, 8.0, 0.0])
        .set("width", 12.0)
        .set("height", 24.0)
        .set("align", "center")
        .set("justify", "center")
        .set("clip", true)
        .with(
            picture("res://ic_mana_chevron_small_right", 12.0, 24.0, 0.0).set("tint", ink::SUBTLE),
        )
}

fn card(margin: [f32; 4]) -> Node {
    node("view")
        .set("direction", "row")
        .set("padding", [12.0, 12.0, 12.0, 12.0])
        .set("margin", margin)
        .set("width", "fill")
        .set("minHeight", 56.0)
        .set("align", "center")
        .set("background", ink::TILE_FAINT)
        .set("radius", 12.0)
        .set("pressFeedback", "none")
        .set("role", "button")
        .set("pressDelay", 130)
        .on(&["press"])
}

fn create() -> Node {
    card([16.0, 24.0, 16.0, 10.0])
        .set("accessibilityLabel", "Create Thread")
        .with(
            node("view")
                .set("direction", "row")
                .set("margin", [0.0, 0.0, 12.0, 0.0])
                .set("width", 32.0)
                .set("height", 32.0)
                .set("align", "center")
                .set("justify", "center")
                .with(
                    picture("res://ic_mana_thread_plus", 24.0, 24.0, 0.0)
                        .set("tint", ink::PRIMARY)
                        .set("scale", "fit"),
                ),
        )
        .with(
            node("view")
                .set("flex", 1.0)
                .set("align", "stretch")
                .with(label("Create Thread", 16.0, 500, 20.0, ink::PRIMARY)),
        )
        .with(chevron())
}

fn heading(name: &str, count: usize) -> Node {
    node("view")
        .set("direction", "row")
        .set("padding", [16.0, 16.0, 16.0, 8.0])
        .set("width", "fill")
        .set("pressFeedback", "none")
        .set("pressable", false)
        .set("align", "stretch")
        .with(
            label(
                format!("{name} - {count}"),
                12.0,
                600,
                16.0,
                ink::NORMAL,
            )
            .set("width", "fill")
            .set("role", "header"),
        )
}

fn last_said<'a>(thread: &Thread, writing: &'a Writing) -> Option<&'a Message> {
    writing
        .snapshot
        .messages
        .get(&thread.channel.id)?
        .iter()
        .rfind(|message| !message.is_empty())
}

fn line(thread: &Thread, writing: &Writing) -> Node {
    let row = node("view")
        .set("direction", "row")
        .set("margin", [0.0, 2.0, 0.0, 0.0])
        .set("width", "fill")
        .set("align", "center");
    let Some(message) = last_said(thread, writing) else {
        return row.with(label("No messages yet", 14.0, 500, 18.0, ink::MUTED));
    };
    let person = writing.person(&message.author);
    let (short, long) = writing.clock.ago(sent_at(&message.id));

    row.with(
        node("view")
            .set("direction", "row")
            .set("minWidth", 0.0)
            .set("shrink", true)
            .set("align", "center")
            .with(
                label(person.name.clone(), 14.0, 600, 18.0, name_color(&person))
                    .set("margin", [0.0, 0.0, 4.0, 0.0]),
            )
            .with(
                label(
                    writing.plain(&message.content),
                    14.0,
                    500,
                    18.0,
                    ink::NORMAL,
                )
                .set("minWidth", 0.0)
                .set("shrink", true),
            ),
    )
    .with(
        node("view")
            .set("margin", [4.0, 0.0, 4.0, 0.0])
            .set("width", 4.0)
            .set("height", 4.0)
            .set("background", ink::SELECTED)
            .set("radius", 9999.0)
            .set("align", "stretch"),
    )
    .with(
        label(format!("{short} ago"), 14.0, 500, 18.0, ink::MUTED)
            .set("accessibilityLabel", long),
    )
}

fn row(thread: &Thread, writing: &Writing, first: bool) -> Node {
    let top = if first { 0.0 } else { 8.0 };

    card([16.0, top, 16.0, 0.0])
        .set("accessibilityLabel", thread.channel.name.clone())
        .set(
            "accessibilityId",
            format!("threads.row:{}", thread.channel.id),
        )
        .with(
            node("view")
                .set("direction", "column")
                .set("flex", 1.0)
                .set("align", "start")
                .with(label(
                    thread.channel.name.clone(),
                    16.0,
                    500,
                    20.0,
                    ink::PRIMARY,
                ))
                .with(line(thread, writing)),
        )
        .with(chevron())
}

pub fn page(writing: &Writing, channel: &Channel) -> Option<Node> {
    let threads: Vec<&Thread> = writing
        .snapshot
        .threads
        .iter()
        .filter(|thread| thread.channel.parent.as_deref() == Some(channel.id.as_str()))
        .collect();

    if threads.is_empty() {
        return None;
    }

    let groups: [(&str, &dyn Fn(&Thread) -> bool); 3] = [
        ("JOINED THREADS", &|thread| {
            thread.followed && !thread.archived
        }),
        ("OTHER ACTIVE THREADS", &|thread| {
            !thread.followed && !thread.archived
        }),
        ("OLDER THREADS", &|thread| thread.archived),
    ];
    let mut rows = vec![create()];

    for (name, belongs) in groups {
        let shown: Vec<&Thread> = threads
            .iter()
            .copied()
            .filter(|thread| belongs(thread))
            .collect();

        if shown.is_empty() {
            continue;
        }

        rows.push(heading(name, shown.len()));
        rows.extend(
            shown
                .iter()
                .enumerate()
                .map(|(place, thread)| row(thread, writing, place == 0)),
        );
    }

    Some(
        node("list")
            .set("padding", [0.0, 0.0, 0.0, 50.0])
            .set("width", "fill")
            .set("flex", 1.0)
            .set("count", i32::try_from(rows.len()).unwrap_or_default())
            .set("first", 0)
            .all(rows),
    )
}
