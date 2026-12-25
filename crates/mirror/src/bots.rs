use crate::compose::{Composer, all, of_kind, prop};
use crate::ink;
use crate::message::picture;
use crate::node::{Node, Prop, node};
use crate::snapshot::{BotForm, BotMenu, Button, ControlRow, FormField};
use crate::text::label;

pub const CONTROL: &str = "message.component:";
pub const DISMISS: &str = "message.dismiss:";
pub const FIELD: &str = "bot.form:";
pub const SUBMIT: &str = "bot.form.submit";
const HEIGHT: f64 = 32.0;
const MENU_HEIGHT: f64 = 40.0;
const RADIUS: f64 = 8.0;
const FIELD_HEIGHT: f64 = 44.0;
const LONG_FIELD_HEIGHT: f64 = 120.0;
const GREEN: u32 = 0xff24_8046;
const RED: u32 = 0xffda_373c;
const PRIMARY: u8 = 1;
const SUCCESS: u8 = 3;
const DESTRUCTIVE: u8 = 4;

fn fill(style: u8) -> u32 {
    match style {
        PRIMARY => ink::BLURPLE,
        SUCCESS => GREEN,
        DESTRUCTIVE => RED,
        _ => ink::SELECTED,
    }
}

fn control_id(message: &str, control: &str) -> String {
    format!("{CONTROL}{message}:{control}")
}

pub fn button(message: &str, shown: &Button) -> Node {
    let drawn = node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("justify", "center")
        .set("gap", 6.0)
        .set("padding", [16.0, 0.0, 16.0, 0.0])
        .set("height", HEIGHT)
        .set("radius", RADIUS)
        .set("background", fill(shown.style))
        .set("role", "button")
        .set("accessibilityLabel", shown.label.clone())
        .set("accessibilityId", control_id(message, &shown.id))
        .maybe((!shown.icon.is_empty()).then(|| picture(&shown.icon, 16.0, 16.0, 0.0)))
        .maybe(
            (!shown.label.is_empty())
                .then(|| label(shown.label.clone(), 14.0, 600, 18.0, ink::WHITE)),
        )
        .maybe(shown.url.as_ref().map(|_| {
            picture("res://ic_mana_window_launch", 16.0, 16.0, 0.0).set("tint", ink::WHITE)
        }));

    if shown.disabled {
        drawn.set("opacity", 0.5)
    } else {
        drawn.on(&["press"])
    }
}

fn picked_names(shown: &BotMenu) -> Option<String> {
    let names: Vec<&str> = shown
        .options
        .iter()
        .filter(|option| shown.picked.contains(&option.id))
        .map(|option| option.name.as_str())
        .collect();

    (!names.is_empty()).then(|| names.join(", "))
}

fn menu(message: &str, shown: &BotMenu) -> Node {
    let picked = picked_names(shown);
    let color = if picked.is_some() {
        ink::NORMAL
    } else {
        ink::MUTED
    };
    let words = picked.unwrap_or_else(|| shown.placeholder.clone());
    let drawn = node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("padding", [12.0, 0.0, 12.0, 0.0])
        .set("width", "fill")
        .set("height", MENU_HEIGHT)
        .set("radius", RADIUS)
        .set("background", ink::CARD)
        .set("borderColor", ink::LINE)
        .set("borderWidth", 1.0)
        .set("role", "button")
        .set("accessibilityLabel", shown.placeholder.clone())
        .set("accessibilityId", control_id(message, &shown.id))
        .with(
            label(words, 16.0, 400, 20.0, color)
                .set("flex", 1.0)
                .set("maxLines", 1),
        )
        .with(
            picture("res://ic_mana_chevron_small_down", 20.0, 20.0, 0.0).set("tint", ink::SUBTLE),
        );

    if shown.disabled {
        drawn.set("opacity", 0.5)
    } else {
        drawn.on(&["press"])
    }
}

pub fn control_row(message: &str, row: &ControlRow) -> Node {
    let buttons = row.buttons.iter().map(|shown| button(message, shown));

    node("flow")
        .set("direction", "row")
        .set("gap", 8.0)
        .set("padding", [0.0, 4.0, 0.0, 0.0])
        .set("width", "fill")
        .all(buttons)
        .maybe(row.menu.as_ref().map(|shown| menu(message, shown)))
}

pub fn whisper(message: &str) -> Node {
    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("gap", 4.0)
        .set("padding", [0.0, 4.0, 0.0, 0.0])
        .with(picture("res://ic_mana_eye", 14.0, 14.0, 0.0).set("tint", ink::MUTED))
        .with(label(
            "Only you can see this •",
            12.0,
            400,
            16.0,
            ink::MUTED,
        ))
        .with(
            label("Dismiss message", 12.0, 400, 16.0, ink::LINK)
                .set("role", "button")
                .set("accessibilityId", format!("{DISMISS}{message}"))
                .on(&["press"]),
        )
}

pub fn used(name: &str, command: &str) -> Node {
    let piece =
        |text: String, color: u32| Prop::Map(vec![("text", text.into()), ("color", color.into())]);

    node("text")
        .set(
            "spans",
            Prop::List(vec![
                piece(name.to_owned(), ink::NORMAL),
                piece(" used ".to_owned(), ink::SUBTLE),
                piece(format!("/{command}"), ink::MENTION),
            ]),
        )
        .set("color", ink::SUBTLE)
        .set("fontSize", 14.0)
        .set("padding", [52.0, 0.0, 0.0, 4.0])
}

fn field(shown: &FormField) -> Node {
    let title = if shown.required {
        format!("{} *", shown.label)
    } else {
        shown.label.clone()
    };
    let height = if shown.long {
        LONG_FIELD_HEIGHT
    } else {
        FIELD_HEIGHT
    };

    node("view")
        .set("direction", "column")
        .set("align", "stretch")
        .set("gap", 8.0)
        .set("width", "fill")
        .set("padding", [16.0, 8.0, 16.0, 8.0])
        .with(label(title, 14.0, 600, 18.0, ink::NORMAL))
        .with(
            node("input")
                .set("value", shown.value.clone())
                .set("placeholder", shown.placeholder.clone())
                .set("placeholderColor", ink::MUTED)
                .set("color", ink::PRIMARY)
                .set("fontSize", 16.0)
                .set("multiline", shown.long)
                .set("maxLength", shown.limit)
                .set("width", "fill")
                .set("height", height)
                .set("padding", [12.0, 10.0, 12.0, 10.0])
                .set("radius", RADIUS)
                .set("background", ink::TILE)
                .set("accessibilityLabel", shown.label.clone())
                .set("accessibilityId", format!("{FIELD}{}", shown.id)),
        )
}

pub fn submit(is_ready: bool) -> Node {
    let button = node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("justify", "center")
        .set("width", "fill")
        .set("height", FIELD_HEIGHT)
        .set("margin", [16.0, 8.0, 16.0, 16.0])
        .set("radius", RADIUS)
        .set("background", ink::BLURPLE)
        .set("role", "button")
        .set("accessibilityLabel", "Submit")
        .set("accessibilityId", SUBMIT)
        .with(label("Submit", 16.0, 600, 20.0, ink::WHITE));

    if is_ready {
        button.on(&["press"])
    } else {
        button.set("opacity", 0.5)
    }
}

impl Composer<'_> {
    /// Draws a bot's form into the sheet Discord shows choices in.
    pub fn bot_form(&mut self) {
        let Some(form) = self.view.bot_form.clone() else {
            return;
        };
        let tree = self.tree;
        let Some(sheet) = of_kind(tree, "sheet").last().copied() else {
            return;
        };
        let Some(group) = all(sheet, &|node| prop(node, "role") == "radiogroup")
            .last()
            .copied()
        else {
            return;
        };
        self.update(
            of_kind(sheet, "text").first().copied(),
            &[
                ("text", form.title.clone().into()),
                ("accessibilityLabel", form.title.clone().into()),
            ],
        );
        self.update(
            Some(group),
            &[
                ("role", "none".into()),
                ("accessibilityLabel", form.title.clone().into()),
            ],
        );
        let rows: Vec<Node> = form
            .fields
            .iter()
            .map(field)
            .chain([submit(form.is_complete())])
            .collect();
        self.fill(group, Vec::new(), &rows);
    }
}
