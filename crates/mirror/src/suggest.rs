use crate::ink;
use crate::message::{avatar_uri, picture};
use crate::node::{Node, Prop, node};
use crate::snapshot::{Command, CommandGroup, NamedEmoji, Person, Snapshot, Suggested};
use crate::text::{emoji_uri, label};

const PANEL: u32 = 0xff24_2429;
const COMMANDS_HEIGHT: f64 = 200.0;
const LIST_HEIGHT: f64 = 198.0;
const HAIRLINE: f64 = 0.333_333;

fn column() -> Node {
    node("view").set("direction", "column").set("width", "fill")
}

fn name_text(text: impl Into<String>) -> Node {
    label(text, 16.0, 600, 20.0, ink::PRIMARY)
        .set("minWidth", 0.0)
        .set("flex", 1.0)
}

fn heading(group: &CommandGroup) -> Node {
    let row = node("view")
        .set("direction", "row")
        .set("width", "fill")
        .set("height", "fill")
        .set("padding", [16.0, 0.0, 16.0, 0.0])
        .set("align", "center")
        .with(picture(&group.icon, 16.0, 16.0, 8.0).set("margin", [0.0, 0.0, 8.0, 0.0]))
        .with(label(group.name.clone(), 14.0, 500, 18.0, ink::SUBTLE));

    node("stack")
        .set("width", "fill")
        .set("height", 32.0)
        .set("background", PANEL)
        .with(row)
}

fn command(command: &Command, owner: &str) -> Node {
    let words = node("view")
        .set("direction", "column")
        .set("height", "fill")
        .set("minWidth", 0.0)
        .set("flex", 1.0)
        .set("justify", "end")
        .set("align", "stretch")
        .with(
            label(format!("/ {}", command.name), 16.0, 600, 20.0, ink::PRIMARY)
                .set("maxLines", 1)
                .set("height", 20.0),
        )
        .with(
            label(command.description.clone(), 12.0, 500, 16.0, ink::NORMAL)
                .set("maxLines", 1)
                .set("height", 16.0),
        );

    node("view")
        .set("direction", "row")
        .set("padding", [16.0, 8.0, 16.0, 8.0])
        .set("width", "fill")
        .set("height", 48.0)
        .set("align", "center")
        .set("role", "button")
        .set(
            "accessibilityLabel",
            format!("/{}, {}, {owner}", command.name, command.description),
        )
        .set(
            "accessibilityId",
            format!("composer.suggestion.command:{}", command.id),
        )
        .on(&["press"])
        .with(words)
        .with(
            label(owner, 14.0, 500, 18.0, ink::MUTED)
                .set("maxLines", 1)
                .set("padding", [16.0, 0.0, 0.0, 0.0])
                .set("maxWidth", "40%")
                .set("shrink", true),
        )
}

fn commands(groups: &[CommandGroup]) -> Node {
    let rows: Vec<Node> = groups
        .iter()
        .flat_map(|group| {
            std::iter::once(heading(group)).chain(
                group
                    .commands
                    .iter()
                    .map(|entry| command(entry, &group.name)),
            )
        })
        .collect();
    let tall: f64 = groups
        .iter()
        .map(|group| 32.0 + 48.0 * f64::from(u32::try_from(group.commands.len()).unwrap_or(1)))
        .sum();
    let count = i32::try_from(rows.len()).unwrap_or_default();

    card(None)
        .set("height", (tall + 2.0).min(COMMANDS_HEIGHT))
        .set("maxHeight", COMMANDS_HEIGHT)
        .with(
            node("stack")
                .set("minHeight", 0.0)
                .set("flexBasis", "auto")
                .set("flex", 1.0)
                .set("clip", true)
                .with(
                    node("list")
                        .set("width", "fill")
                        .set("height", "fill")
                        .set("background", PANEL)
                        .set("accessibilityId", "composer.command_list")
                        .set("count", count)
                        .set("first", 0)
                        .all(rows),
                ),
        )
}

fn divider() -> Node {
    node("view")
        .set("padding", [16.0, 0.0, 0.0, 0.0])
        .set("width", "fill")
        .set("align", "stretch")
        .with(
            node("view")
                .set("margin", [0.0, -0.3333, 0.0, 0.0])
                .set("width", "fill")
                .set("height", HAIRLINE)
                .set("background", ink::LINE)
                .set("align", "stretch"),
        )
}

fn emoji_row(emoji: &NamedEmoji) -> Node {
    let name = format!(":{}:", emoji.name);
    let uri = emoji_uri(&emoji.surrogates);
    let code = uri.trim_start_matches("emoji://").to_owned();

    node("view")
        .set("direction", "row")
        .set("padding", [16.0, 12.0, 16.0, 12.0])
        .set("width", "fill")
        .set("align", "center")
        .set("clip", true)
        .set("role", "button")
        .set("accessibilityLabel", name.clone())
        .set(
            "accessibilityId",
            format!("composer.suggestion.emoji:{code}"),
        )
        .on(&["press"])
        .with(
            node("view")
                .set("margin", [0.0, 0.0, 16.0, 0.0])
                .set("align", "stretch")
                .with(
                    node("image")
                        .set("uri", uri)
                        .set("width", 32.0)
                        .set("height", 32.0)
                        .set("scale", "fit"),
                ),
        )
        .with(name_text(name))
}

fn scroll(height: f64, rows: impl IntoIterator<Item = Node>) -> Node {
    node("scroll")
        .set("width", "fill")
        .set("maxHeight", height)
        .set("flex", 1.0)
        .set("background", PANEL)
        .with(column().set("align", "start").all(rows))
}

fn emoji(typed: &str, found: &[NamedEmoji]) -> Node {
    let matching = vec![
        Prop::Map(vec![("text", "Emoji matching ".into())]),
        Prop::Map(vec![
            ("text", format!(":{typed}").into()),
            ("weight", 600.into()),
        ]),
    ];
    let title = node("text")
        .set("spans", Prop::List(matching))
        .set("color", ink::NORMAL)
        .set("fontSize", 14.0)
        .set("fontWeight", 600)
        .set("lineHeight", 18.0)
        .set("lineHeightExact", true)
        .set("padding", [12.0, 0.0, 0.0, 0.0])
        .set("margin", [0.0, 12.0, 0.0, 12.0])
        .set("width", "fill")
        .set("background", PANEL)
        .set("role", "header");
    let rows = found.iter().enumerate().flat_map(|(index, emoji)| {
        (index > 0)
            .then(divider)
            .into_iter()
            .chain(std::iter::once(emoji_row(emoji)))
    });

    card(Some("start"))
        .with(column().set("align", "stretch").with(title))
        .with(scroll(LIST_HEIGHT + HAIRLINE, rows))
}

fn person_row(id: &str, person: &Person, first: bool) -> Node {
    let row = node("view")
        .set("direction", "row")
        .set("padding", [16.0, 0.0, 16.0, 0.0])
        .set("width", "fill")
        .set("height", 48.0)
        .set("align", "center")
        .set("clip", true)
        .set("role", "button")
        .set("accessibilityLabel", person.name.clone())
        .set("accessibilityId", format!("composer.suggestion.user:{id}"))
        .on(&["press"]);
    let row = if first {
        row.set("background", ink::CARD)
    } else {
        row
    };
    let chip = person.bot.then(|| {
        node("view")
            .set("direction", "row")
            .set("padding", [4.0, 0.0, 4.0, 0.0])
            .set("margin", [4.0, 0.0, 0.0, 0.0])
            .set("align", "center")
            .set("justify", "center")
            .set("background", ink::BLURPLE)
            .set("radius", 4.0)
            .with(label("APP", 12.0, 600, 16.0, ink::WHITE).set("maxLines", 1))
    });

    row.with(
        node("view")
            .set("margin", [0.0, 0.0, 16.0, 0.0])
            .set("align", "stretch")
            .with(picture(avatar_uri(person), 30.0, 30.0, 9999.0)),
    )
    .with(name_text(person.name.clone()))
    .with(
        node("view")
            .set("direction", "row")
            .set("padding", [16.0, 0.0, 0.0, 0.0])
            .set("align", "center")
            .with(label(person.username.clone(), 14.0, 600, 18.0, ink::MUTED).set("maxLines", 1))
            .maybe(chip),
    )
}

fn card(align: Option<&'static str>) -> Node {
    column()
        .set("padding", [1.0, 1.0, 1.0, 1.0])
        .set("flexBasis", "auto")
        .set("flex", 1.0)
        .set("align", align.unwrap_or("stretch"))
        .set("background", PANEL)
        .set("radius", 16.0)
        .set("borderColor", ink::LINE)
        .set("borderWidth", 1.0)
        .set("clip", true)
}

pub fn panel(suggested: &Suggested, snapshot: &Snapshot) -> Option<Node> {
    let shown = match suggested {
        Suggested::Nothing => return None,
        Suggested::Commands(groups) => commands(groups),
        Suggested::Emoji(typed, found) => emoji(typed, found),
        Suggested::People(people) => card(None).with(scroll(
            LIST_HEIGHT,
            people
                .iter()
                .enumerate()
                .map(|(index, id)| person_row(id, &snapshot.person(id), index == 0)),
        )),
    };

    Some(
        column()
            .set("padding", [16.0, 0.0, 16.0, 8.0])
            .set("align", "stretch")
            .with(shown),
    )
}
