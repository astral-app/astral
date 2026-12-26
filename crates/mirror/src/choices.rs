use serde_json::Value;

use crate::bots::submit;
use crate::clock::Clock;
use crate::compose::{Composer, all, children, named, of_kind, prop};
use crate::ink;
use crate::message::picture;
use crate::node::{Node, node};
use crate::server::channel_icon;
use crate::snapshot::{Channel, Choice, ChoiceOption, MediaTile};
use crate::text::label;

const REPORT_APP: &str = "Report App";
const REPORT_PERSON: &str = "Report User Profile";
const RECORDED_EMOJI: &str = "emoji://1f602";
const OWN_EMOJI: &str = "emoji://1f600";
pub const MAIN_PROFILE: &str = "Main Profile";
pub const SERVER_PROFILE: &str = "server";
pub const UNCATEGORIZED: &str = "Uncategorized";

pub const CLEAR_AFTER: [(&str, i64); 5] = [
    ("24 hours", 1440),
    ("4 hours", 240),
    ("1 hour", 60),
    ("30 minutes", 30),
    ("Don't clear", 0),
];

const ROW_FILL: u32 = 0x1497_979f;
const RING: u32 = 0xa397_979f;
const ICON_INSET: f32 = 56.0;
const TEXT_INSET: f32 = 12.0;
const TILES_PER_ROW: usize = 3;
const PREVIEW_HEIGHT: f64 = 260.0;
pub const REMOVE_PICKED: &str = "draft-sheet-remove-1";
pub const SEND_PICKED: &str = "draft-sheet-send";
const TILE_HEIGHT: f64 = 116.0;
const TILE_GAP: f32 = 4.0;
const LENGTH_FILL: u32 = 0x9900_0000;
const MINUTE_MS: i64 = 60_000;
const DAY_MINUTES: i64 = 1440;

fn mark(on: bool) -> Node {
    let dot = node("view")
        .set("width", 8.0)
        .set("height", 8.0)
        .set("background", 0xffff_ffff_u32)
        .set("radius", 9999.0);

    node("view")
        .set("direction", "row")
        .set("width", 24.0)
        .set("height", 24.0)
        .set("align", "center")
        .set("justify", "center")
        .set("background", if on { ink::BLURPLE } else { 0 })
        .set("radius", 9999.0)
        .set("borderColor", if on { ink::BLURPLE } else { RING })
        .set("borderWidth", 1.2)
        .with(dot.set("opacity", if on { 1.0 } else { 0.0 }))
}

fn rule(inset: f32) -> Node {
    node("view")
        .set("padding", [inset, 0.0, 0.0, 0.0])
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

fn row(
    id: &str,
    name: &str,
    detail: &str,
    spoken: String,
    icon: &str,
    chosen: Option<bool>,
) -> Node {
    let mut line = node("view")
        .set("direction", "row")
        .set("padding", [12.0, 12.0, 12.0, 12.0])
        .set("width", "fill")
        .set("minHeight", 56.0)
        .set("align", "center");

    if !icon.is_empty() {
        let image = picture(icon, 24.0, 24.0, 0.0);

        let image = if icon.starts_with("res://") {
            image.set("tint", ink::PRIMARY)
        } else {
            image.set("radius", 8.0)
        };

        line = line.with(
            node("view")
                .set("direction", "row")
                .set("margin", [0.0, 0.0, 12.0, 0.0])
                .set("width", 32.0)
                .set("height", 32.0)
                .set("align", "center")
                .set("justify", "center")
                .with(image),
        );
    }

    line = line.with(
        node("view")
            .set("direction", "column")
            .set("flex", 1.0)
            .set("align", "stretch")
            .with(label(name.to_owned(), 16.0, 500, 20.0, ink::PRIMARY))
            .maybe(
                (!detail.is_empty())
                    .then(|| label(detail.to_owned(), 14.0, 400, 18.0, ink::SUBTLE)),
            ),
    );

    if let Some(on) = chosen {
        line = line.with(
            node("view")
                .set("margin", [18.0, 0.0, 0.0, 0.0])
                .with(mark(on)),
        );
    }

    let row = node("view")
        .set("direction", "column")
        .set("width", "fill")
        .set("background", ROW_FILL)
        .set("pressFeedback", "none")
        .set("align", "stretch")
        .set("role", "button")
        .set("accessibilityLabel", spoken)
        .set("accessibilityId", id.to_owned())
        .set("pressDelay", 130)
        .on(&["press"])
        .with(line);

    match chosen {
        Some(on) => row
            .set("accessibilitySelected", on)
            .set("accessibilityChecked", on),
        None => row,
    }
}

pub fn rows(options: &[ChoiceOption], is_chosen: impl Fn(&str) -> bool) -> Vec<Node> {
    let mut shown = Vec::new();

    for (place, option) in options.iter().enumerate() {
        if place > 0 {
            shown.push(rule(if option.icon.is_empty() {
                TEXT_INSET
            } else {
                ICON_INSET
            }));
        }

        shown.push(row(
            &option.id,
            &option.name,
            &option.detail,
            format!("{}, ", option.name),
            &option.icon,
            Some(is_chosen(&option.id)),
        ));
    }

    shown
}

fn media_tile(tile: &MediaTile) -> Node {
    let length = (tile.seconds > 0).then(|| {
        node("view")
            .set("margin", [6.0, 6.0, 0.0, 0.0])
            .set("padding", [5.0, 2.0, 5.0, 2.0])
            .set("background", LENGTH_FILL)
            .set("radius", 6.0)
            .with(label(
                format!("{}:{:02}", tile.seconds / 60, tile.seconds % 60),
                12.0,
                600,
                16.0,
                0xffff_ffff,
            ))
    });

    node("stack")
        .set("flex", 1.0)
        .set("height", TILE_HEIGHT)
        .set("pressFeedback", "none")
        .set("role", "button")
        .set("accessibilityLabel", tile.name.clone())
        .set("accessibilityId", tile.id.clone())
        .on(&["press"])
        .with(
            node("image")
                .set("uri", tile.uri.clone())
                .set("width", "fill")
                .set("height", TILE_HEIGHT)
                .set("radius", 8.0),
        )
        .maybe(length)
}

/// A picked file before it is sent, as Discord's sheet shows it: large, with a button to take it off again.
fn media_preview(tile: &MediaTile) -> Vec<Node> {
    let picture = node("stack")
        .set("width", "fill")
        .set("height", PREVIEW_HEIGHT)
        .with(
            node("image")
                .set("uri", tile.uri.clone())
                .set("width", "fill")
                .set("height", PREVIEW_HEIGHT)
                .set("radius", 8.0),
        );

    vec![
        picture,
        row(REMOVE_PICKED, "Remove", "", "Remove".to_owned(), "", None),
        row(SEND_PICKED, "Send", "", "Send".to_owned(), "", None),
    ]
}

fn media_rows(tiles: &[MediaTile]) -> Vec<Node> {
    tiles
        .chunks(TILES_PER_ROW)
        .map(|tiles| {
            tiles.iter().fold(
                node("view")
                    .set("direction", "row")
                    .set("width", "fill")
                    .set("gap", f64::from(TILE_GAP))
                    .set("margin", [0.0, 0.0, 0.0, TILE_GAP]),
                |row, tile| row.with(media_tile(tile)),
            )
        })
        .collect()
}

pub fn clear_name(clock: &Clock, place: usize) -> String {
    let (name, minutes) = CLEAR_AFTER[place.min(CLEAR_AFTER.len() - 1)];

    if minutes == 0 {
        return name.to_owned();
    }

    let until = clock.time(clock.now_ms + minutes * MINUTE_MS);

    if minutes == DAY_MINUTES {
        format!("{name} (tomorrow at {until})")
    } else {
        format!("{name} ({until})")
    }
}

impl Composer<'_> {
    fn choice_group(&self) -> Option<&Value> {
        let sheet = of_kind(self.tree, "sheet").last().copied()?;

        all(sheet, &|node| prop(node, "role") == "radiogroup")
            .last()
            .copied()
    }

    fn choose(&mut self, choice: &Choice) {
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

        let titles = of_kind(sheet, "text");
        self.update(
            titles.first().copied(),
            &[
                ("text", choice.title.clone().into()),
                ("accessibilityLabel", choice.title.clone().into()),
            ],
        );

        if !choice.detail.is_empty() {
            self.update(
                titles.get(1).copied(),
                &[("text", choice.detail.clone().into())],
            );
        }

        self.update(
            Some(group),
            &[("accessibilityLabel", choice.title.clone().into())],
        );
        let mut shown = rows(&choice.options, |id| {
            id == choice.chosen || choice.picked.iter().any(|picked| picked == id)
        });
        shown.extend(media_rows(&choice.media));
        shown.extend(choice.preview.iter().flat_map(media_preview));
        shown.extend(choice.submits.map(submit));
        self.fill(group, Vec::new(), &shown);
    }

    fn answer(&mut self, control: &str, shown: &str) {
        let tree = self.tree;
        let is_control = |node: &Value| prop(node, "accessibilityId") == control;

        let Some(row) = all(tree, &is_control).last().copied() else {
            return;
        };

        let spoken = prop(row, "accessibilityLabel");
        let spoken = spoken
            .rsplit_once(", ")
            .map_or(spoken, |(start, _)| start)
            .to_owned();
        self.update(
            Some(row),
            &[("accessibilityLabel", format!("{spoken}, {shown}").into())],
        );
        self.update(
            of_kind(row, "text").last().copied(),
            &[("text", shown.to_owned().into())],
        );
    }

    fn categories(&mut self) {
        let tree = self.tree;

        let Some(page) = all(tree, &|node| {
            node["kind"] == "scroll" && named(node, UNCATEGORIZED).is_some()
        })
        .last()
        .and_then(|scroll| children(scroll).next()) else {
            return;
        };

        let here = self.view.managing.values["parent_id"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let current = self
            .snapshot
            .channel(&here)
            .map_or_else(|| UNCATEGORIZED.to_owned(), |parent| parent.name.clone());
        let options: Vec<Node> = self
            .snapshot
            .channels
            .iter()
            .filter(|channel| channel.kind == "category" && channel.id != here)
            .map(|channel| {
                row(
                    &format!("move-to-{}", channel.id),
                    &channel.name,
                    "",
                    channel.name.clone(),
                    "",
                    None,
                )
            })
            .collect();
        let heading = of_kind(page, "text").first().copied();
        self.update(
            heading,
            &[("text", format!("Move from {current} to").into())],
        );

        let Some(group) = all(page, &|node| {
            children(node).any(|row| prop(row, "accessibilityId") == "category")
        })
        .last()
        .copied() else {
            return;
        };

        let mut shown = Vec::new();

        for (place, option) in options.into_iter().enumerate() {
            if place > 0 {
                shown.push(rule(TEXT_INSET));
            }

            shown.push(option);
        }

        self.fill(group, Vec::new(), &shown);
    }

    fn clear_after(&mut self) {
        if named(self.tree, "custom-status-duration-ok").is_none() {
            return;
        }

        let Some(group) = self.choice_group().cloned() else {
            return;
        };

        let clock = Clock {
            now_ms: self.view.now_ms,
            offset_minutes: self.view.offset_minutes,
        };

        let options: Vec<ChoiceOption> = (0..CLEAR_AFTER.len())
            .map(|place| ChoiceOption {
                id: format!("clear-after-{place}"),
                name: clear_name(&clock, place),
                icon: String::new(),
                detail: String::new(),
            })
            .collect();
        let chosen = format!("clear-after-{}", self.view.clear_after);
        self.fill(&group, Vec::new(), &rows(&options, |id| id == chosen));
    }

    fn profile_choice(&mut self) {
        let is_choice = |node: &Value| prop(node, "accessibilityLabel") == "Choose a Profile";

        let Some(group) = self
            .choice_group()
            .filter(|group| is_choice(group))
            .cloned()
        else {
            return;
        };

        let server = &self.snapshot.server;
        let options = [
            ChoiceOption {
                id: MAIN_PROFILE.to_owned(),
                name: MAIN_PROFILE.to_owned(),
                icon: "res://ic_mana_clyde".to_owned(),
                detail: String::new(),
            },
            ChoiceOption {
                id: SERVER_PROFILE.to_owned(),
                name: server.name.clone(),
                icon: server.icon.clone().unwrap_or_default(),
                detail: String::new(),
            },
        ];

        let chosen = if self.view.server_profile {
            SERVER_PROFILE
        } else {
            MAIN_PROFILE
        };

        self.fill(&group, Vec::new(), &rows(&options, |id| id == chosen));
    }

    fn event_radios(&mut self) {
        let Some(chosen) = self
            .view
            .event
            .as_ref()
            .filter(|draft| !draft.details)
            .map(|draft| draft.place.clone())
        else {
            return;
        };

        let tree = self.tree;

        for place in ["Voice Channel", "Somewhere Else"] {
            let Some(row) = named(tree, place) else {
                continue;
            };

            let on = chosen == place;
            self.update(
                Some(row),
                &[
                    ("accessibilitySelected", on.into()),
                    ("accessibilityChecked", on.into()),
                ],
            );
            let ring = all(row, &|node| {
                node["props"]["width"] == 24 && node["props"]["borderWidth"].is_number()
            });
            self.replace(
                ring.last().and_then(|ring| {
                    all(row, &|node| {
                        children(node).any(|child| child["id"] == ring["id"])
                    })
                    .last()
                    .copied()
                }),
                &[mark(on)],
            );
        }
    }

    fn report_row(&mut self) {
        let is_app = self
            .view
            .person
            .as_ref()
            .is_none_or(|id| self.snapshot.person(id).bot);

        if is_app {
            return;
        }

        for part in all(self.tree, &|node| {
            prop(node, "accessibilityLabel") == REPORT_APP || prop(node, "text") == REPORT_APP
        }) {
            let name = if part["kind"] == "text" {
                "text"
            } else {
                "accessibilityLabel"
            };

            self.update(Some(part), &[(name, REPORT_PERSON.into())]);
        }
    }

    fn own_emoji(&mut self) {
        if named(self.tree, "custom-status-clear-at-row").is_none() {
            return;
        }

        for picture in all(self.tree, &|node| prop(node, "uri") == RECORDED_EMOJI) {
            self.update(Some(picture), &[("uri", OWN_EMOJI.into())]);
        }
    }

    pub fn choices(&mut self) {
        if let Some(choice) = self.view.choice.clone() {
            self.choose(&choice);
        }

        for (control, shown) in self.view.answers.clone() {
            self.answer(&control, &shown);
        }

        self.own_emoji();
        self.report_row();
        self.categories();
        self.clear_after();
        self.profile_choice();
        self.event_radios();
    }
}

pub fn channel_option(channel: &Channel) -> ChoiceOption {
    ChoiceOption {
        id: channel.id.clone(),
        name: channel.name.clone(),
        icon: format!("res://{}", channel_icon(channel)),
        detail: String::new(),
    }
}
