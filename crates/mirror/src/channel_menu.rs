use serde_json::Value;

use crate::compose::{Composer, all, children, id_of, named, of_kind, prop};
use crate::dms::{group_face, is_group};
use crate::ink;
use crate::menu::{Row, card, chosen};
use crate::message::avatar_uri;
use crate::node::{Node, Prop, node};
use crate::snapshot::{ChannelMenu, Person};
use crate::text::label;

pub const CHANNEL_ACTION: &str = "channel-action:";
const APP: &str = "launch-pad-app-corners";
const POPOVER: u32 = 0xff2c_2d32;
const POPOVER_SHADE: u32 = 0xcc00_0000;
const POPOVER_WIDTH: f64 = 220.0;
const POPOVER_LEFT: f32 = 72.0;
const POPOVER_TOP: f32 = 198.0;
const POPOVER_CORNER: f64 = 16.0;
const FACE: f64 = 50.0;
const ICON: f64 = 48.0;
const RED: u32 = 0xfff8_7e7a;

pub const DURATIONS: [(&str, i64); 6] = [
    ("For 15 Minutes", 900),
    ("For 1 Hour", 3600),
    ("For 3 Hours", 10800),
    ("For 8 Hours", 28800),
    ("For 24 Hours", 86400),
    ("Until I turn it back on", -1),
];

const FAVORITE: Row = ("favorite", "Add to Favorites", "ic_mana_star_outline");
const UNFAVORITE: Row = ("favorite", "Remove from Favorites", "ic_mana_star");
const INVITE: Row = ("invite", "Invite", "ic_mana_group_plus");
const PIN: Row = ("pin", "Pin Channel to Top", "ic_mana_pin");
const COPY_LINK: Row = ("copy_link", "Copy Link", "ic_mana_link");
const READ: Row = ("read", "Mark As Read", "ic_mana_eye");
const MUTE: Row = ("mute", "Mute Channel", "ic_mana_bell_slash");
const UNMUTE: Row = ("unmute", "Unmute Channel", "ic_mana_bell");
const MUTE_CATEGORY: Row = ("mute", "Mute Category", "ic_mana_bell_slash");
const UNMUTE_CATEGORY: Row = ("unmute", "Unmute Category", "ic_mana_bell");
const MUTE_DIRECT: Row = ("mute", "Mute Conversation", "ic_mana_bell_slash");
const UNMUTE_DIRECT: Row = ("unmute", "Unmute Conversation", "ic_mana_bell");
const NOTIFICATIONS: Row = (
    "notifications",
    "Notification Settings",
    "ic_mana_channel_notification",
);
const EDIT: Row = ("edit", "Edit Channel", "ic_mana_settings");
const DUPLICATE: Row = ("duplicate", "Duplicate Channel", "ic_mana_copy");
const EDIT_CATEGORY: Row = ("edit_category", "Edit Category", "ic_mana_settings");
const CREATE: Row = ("create", "Create Channel", "ic_mana_plus_large");
const COPY_ID: Row = ("copy_id", "Copy Channel ID", "ic_mana_id");
const PROFILE: Row = ("profile", "Profile", "ic_mana_user_circle");
const CLOSE: Row = ("close", "Close DM", "ic_mana_user_minus");
const PIN_DIRECT: Row = ("pin", "Pin", "ic_mana_pin");

const SERVER_ROWS: [Row; 3] = [
    ("read", "Mark As Read", "ic_mana_envelope"),
    ("server_notifications", "Notifications", "ic_mana_bell"),
    ("more", "More Options", "ic_mana_settings"),
];

fn groups(menu: &ChannelMenu, is_direct: bool) -> Vec<Vec<Row>> {
    let favorite = [(UNFAVORITE, menu.favorite), (FAVORITE, !menu.favorite)];
    let manages = menu.can_manage;

    let groups = if is_direct {
        vec![
            chosen(&[(PROFILE, !menu.in_group), (CLOSE, !menu.in_group)]),
            chosen(&favorite),
            chosen(&[(PIN_DIRECT, true)]),
            chosen(&[
                (READ, true),
                (UNMUTE_DIRECT, menu.muted),
                (MUTE_DIRECT, !menu.muted),
            ]),
            chosen(&[(COPY_ID, true)]),
        ]
    } else if menu.kind == "category" {
        vec![
            chosen(&[
                (READ, true),
                (UNMUTE_CATEGORY, menu.muted),
                (MUTE_CATEGORY, !menu.muted),
                (NOTIFICATIONS, true),
            ]),
            chosen(&[(EDIT_CATEGORY, manages), (CREATE, manages), (COPY_ID, true)]),
        ]
    } else {
        vec![
            chosen(&favorite),
            chosen(&[(INVITE, menu.can_invite), (PIN, true), (COPY_LINK, true)]),
            chosen(&[
                (READ, true),
                (UNMUTE, menu.muted),
                (MUTE, !menu.muted),
                (NOTIFICATIONS, true),
            ]),
            chosen(&[(EDIT, manages), (DUPLICATE, manages), (COPY_ID, true)]),
        ]
    };

    groups
        .into_iter()
        .filter(|group| !group.is_empty())
        .collect()
}

fn identity((action, name, _): Row) -> (String, String) {
    (name.to_owned(), format!("{CHANNEL_ACTION}{action}"))
}

fn group(rows: &[Row]) -> Node {
    let color = if rows == [UNFAVORITE] {
        RED
    } else {
        ink::PRIMARY
    };

    node("view")
        .set("direction", "column")
        .set("width", "fill")
        .set("align", "start")
        .set("radius", 12.0)
        .set("clip", true)
        .all(card(rows, color, &identity))
}

fn popover_row((action, name, icon): Row, (is_last, corner): (bool, f64)) -> Node {
    let row = node("view")
        .set("direction", "row")
        .set("width", "fill")
        .set(
            "padding",
            [12.0, 12.0, 12.0, if is_last { 12.0 } else { 13.0 }],
        )
        .set("minHeight", 42.0)
        .set("gap", 8.0)
        .set("align", "center")
        .set("role", "button")
        .set("pressFeedback", "none")
        .set("accessibilityLabel", name)
        .set("accessibilityId", name)
        .set("key", format!("{CHANNEL_ACTION}{action}"))
        .on(&["press"])
        .with(
            node("image")
                .set("uri", format!("res://{icon}"))
                .set("width", 18.0)
                .set("height", 18.0)
                .set("tint", ink::PRIMARY)
                .set("scale", "fit"),
        )
        .with(label(name, 16.0, 500, 20.0, ink::PRIMARY).set("shrink", true));

    if is_last {
        row.set("radiusBottomRight", corner)
            .set("radiusBottomLeft", corner)
    } else {
        row.set("borderColor", ink::LINE)
            .set("borderWidth", 1.0)
            .set("borderSides", [0.0, 0.0, 1.0, 0.0])
    }
}

fn popover(title: &str) -> Node {
    let rows = SERVER_ROWS
        .iter()
        .enumerate()
        .map(|(place, row)| popover_row(*row, (place + 1 == SERVER_ROWS.len(), POPOVER_CORNER)));
    let card = node("view")
        .set("absolute", true)
        .set("gravity", "top|start")
        .set("margin", [POPOVER_LEFT, POPOVER_TOP, 0.0, 0.0])
        .set("width", POPOVER_WIDTH)
        .set("direction", "column")
        .set("align", "stretch")
        .set("background", POPOVER)
        .set("radius", POPOVER_CORNER)
        .set("clip", true)
        .set("borderColor", ink::LINE)
        .set("borderWidth", 1.0)
        .set(
            "shadow",
            Prop::Map(vec![
                ("color", 0xff00_0000_u32.into()),
                ("opacity", 0.239_216.into()),
                ("radius", 24.0.into()),
                ("offsetX", 0.0.into()),
                ("offsetY", 12.0.into()),
            ]),
        )
        .with(
            label(title, 16.0, 600, 20.0, ink::PRIMARY)
                .set("padding", [12.0, 12.0, 12.0, 12.0])
                .set("role", "header")
                .set("accessibilityId", "menu-title"),
        )
        .with(
            node("view")
                .set("width", "fill")
                .set("height", 4.0)
                .set("background", ink::LINE),
        )
        .all(rows);

    node("stack")
        .set("absolute", true)
        .set("width", "fill")
        .set("height", "fill")
        .with(
            node("view")
                .set("width", "fill")
                .set("height", "fill")
                .set("background", POPOVER_SHADE)
                .set("role", "button")
                .set("accessibilityLabel", "Dismiss")
                .set("key", format!("{CHANNEL_ACTION}dismiss"))
                .on(&["press"]),
        )
        .with(card)
}

fn server_icon(uri: Option<&String>) -> Node {
    node("image")
        .set("uri", uri.cloned().unwrap_or_default())
        .set("width", ICON)
        .set("height", ICON)
        .set("radius", 16.0)
        .set("fade", false)
}

fn person_face(person: &Person) -> Node {
    node("image")
        .set("uri", avatar_uri(person).to_owned())
        .set("placeholder", "res://rn_default_avatar_0")
        .set("width", FACE)
        .set("height", FACE)
        .set("radius", 9999.0)
}

fn is_mute_sheet(sheet: &Value) -> bool {
    named(sheet, DURATIONS[0].0).is_some()
}

impl Composer<'_> {
    fn top_sheet(&self) -> Option<&Value> {
        of_kind(self.tree, "sheet").last().copied()
    }

    pub fn channel_menu(&mut self) {
        let Some(menu) = self.view.channel_menu.as_ref() else {
            return;
        };

        if menu.kind == "server" {
            self.server_popover(menu);
            return;
        }

        if let Some(sheet) = self.top_sheet().cloned() {
            if is_mute_sheet(&sheet) {
                self.mute_durations(&sheet, menu);
            } else {
                self.channel_actions(&sheet, menu);
            }
        }

        self.channel_notifications(menu);
    }

    fn server_popover(&mut self, menu: &ChannelMenu) {
        let Some(app) = named(self.tree, APP).and_then(|app| children(app).next()) else {
            return;
        };
        let kept = children(app).filter_map(id_of).collect();
        self.fill(app, kept, &[popover(&menu.name)]);
    }

    fn channel_actions(&mut self, sheet: &Value, menu: &ChannelMenu) {
        let direct = self.snapshot.direct(&menu.id);
        let holds_groups = |node: &Value| {
            node["props"]["gap"] == 24 && children(node).all(|group| group["props"]["radius"] == 12)
        };
        let rows: Vec<Node> = groups(menu, direct.is_some())
            .iter()
            .map(|rows| group(rows))
            .collect();
        self.replace(all(sheet, &holds_groups).first().copied(), &rows);

        let title = of_kind(sheet, "text").first().copied().cloned();
        let face = of_kind(sheet, "image").first().copied().cloned();
        let writing = self.writing();
        let (name, drawn) = match direct {
            Some(direct) if is_group(direct) => (
                direct.channel.name.clone(),
                group_face(&writing, direct, FACE),
            ),
            Some(direct) => {
                let person = direct
                    .people
                    .first()
                    .map(|peer| writing.contact(peer))
                    .unwrap_or_default();

                (format!("@{}", person.name), person_face(&person))
            }
            None if menu.kind == "category" => (
                menu.name.clone(),
                server_icon(self.snapshot.server.icon.as_ref()),
            ),
            None => (
                format!("#{}", menu.name),
                server_icon(self.snapshot.server.icon.as_ref()),
            ),
        };
        self.update(
            title.as_ref(),
            &[
                ("text", name.clone().into()),
                ("accessibilityLabel", name.into()),
            ],
        );

        if let Some(face) = face {
            let holds_face = |node: &Value| children(node).any(|child| child["id"] == face["id"]);
            self.replace(all(sheet, &holds_face).last().copied(), &[drawn]);
        }
    }

    fn mute_durations(&mut self, sheet: &Value, menu: &ChannelMenu) {
        let texts = of_kind(sheet, "text");
        let title = match menu.kind.as_str() {
            "category" => "Mute this category",
            "direct" | "group" => "Mute this conversation",
            _ => "Mute this channel",
        };
        let name = if menu.kind == "category" || menu.in_group {
            menu.name.clone()
        } else if self.snapshot.direct(&menu.id).is_some() {
            format!("@{}", menu.name)
        } else {
            format!("#{}", menu.name)
        };
        self.update(
            texts.first().copied(),
            &[("text", title.into()), ("accessibilityLabel", title.into())],
        );
        self.update(texts.get(1).copied(), &[("text", name.into())]);

        for (shown, seconds) in DURATIONS {
            self.update(
                named(sheet, shown),
                &[("key", format!("{CHANNEL_ACTION}mute:{seconds}").into())],
            );
        }
    }

    fn channel_notifications(&mut self, menu: &ChannelMenu) {
        let Some(page) = named(self.tree, "level-3").cloned() else {
            return;
        };
        let tree = self.tree;
        let verb = if menu.muted { "Unmute" } else { "Mute" };

        if let Some(button) = all(tree, &|node| {
            prop(node, "accessibilityId").starts_with("Mute #")
        })
        .first()
        .copied()
        {
            let action = if menu.muted { "unmute" } else { "mute" };
            let name = format!("{verb} #{}", menu.name);
            self.update(
                Some(button),
                &[
                    ("accessibilityLabel", name.clone().into()),
                    ("accessibilityId", name.into()),
                    ("key", format!("{CHANNEL_ACTION}{action}").into()),
                ],
            );
            let words = of_kind(button, "text").first().copied().cloned();

            if let Some(words) = words {
                let holds = |node: &Value| children(node).any(|child| child["id"] == words["id"]);
                let shown = label(
                    format!("{verb} #{}", menu.name),
                    16.0,
                    500,
                    20.0,
                    ink::PRIMARY,
                );
                self.replace(all(button, &holds).last().copied(), &[shown]);
            }
        }

        let holds_page = |node: &Value| children(node).any(|child| child["id"] == page["id"]);
        let Some(levels) = all(tree, &holds_page).last().copied() else {
            return;
        };

        for level in children(levels).filter(|level| prop(level, "role") == "button") {
            self.update(Some(level), &[("accessibilityDisabled", menu.muted.into())]);
            self.update(
                children(level).next(),
                &[("opacity", if menu.muted { 0.5 } else { 1.0 }.into())],
            );
        }

        let warning = all(tree, &|node| {
            node["props"]["spans"][0]["text"]
                .as_str()
                .is_some_and(|text| text.starts_with("Your server is currently"))
        });
        self.update(
            warning.first().copied(),
            &[
                ("height", 0.0.into()),
                ("opacity", 0.0.into()),
                ("accessibilityHidden", true.into()),
            ],
        );
    }
}
