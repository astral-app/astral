use serde_json::Value;

use crate::compose::{Composer, all, children, id_of, named, of_kind, prop};
use crate::ink;
use crate::message::picture;
use crate::node::{Node, Prop, node};
use crate::server::{self, channel_icon};
use crate::snapshot::Channel;
use crate::text::label;

pub const FOLLOW: &str = "channel-browser-";
pub const STATUS_FIELD: &str = "Custom Status";
pub const NAME_FIELD: &str = "Display Name";
const CATEGORY: &str = "channel-browser-category-";
const LOOSE: &str = "channel-browser-category-none";
const UNFILED: &str = "Uncategorized";
const OWN_NAME: &str = "Nova";
const ROW_FILL: u32 = 0x1497_979f;
const CHECK_FILL: u32 = 0x1400_0000;
const CHECK_EDGE: u32 = 0xa397_979f;
const CORNER: f64 = 12.0;
const STATUS_HINT: &str = "Today I learned...";

fn checkbox(on: bool) -> Node {
    let mark = picture("res://ic_mana_checkmark_small_bold", 20.0, 20.0, 0.0)
        .set("tint", 0xffff_ffff_u32)
        .set("opacity", if on { 1.0 } else { 0.0 });

    node("view")
        .set("direction", "row")
        .set("width", 24.0)
        .set("height", 24.0)
        .set("align", "center")
        .set("justify", "center")
        .set("background", if on { ink::BLURPLE } else { CHECK_FILL })
        .set("radius", 4.0)
        .set("borderColor", if on { ink::LINE } else { CHECK_EDGE })
        .set("borderWidth", 1.2)
        .with(mark)
}

fn group_title(id: &str, name: &str, followed: Option<bool>) -> Node {
    let title = node("view")
        .set("direction", "row")
        .set("padding", [0.0, 24.0, 0.0, 8.0])
        .set("align", "center")
        .set("justify", "between")
        .set("pressFeedback", "none")
        .set("accessibilityId", id.to_owned())
        .set("accessibilityLabel", name.to_owned())
        .with(label(name.to_owned(), 16.0, 500, 20.0, ink::SUBTLE).set("role", "header"));

    match followed {
        None => title,
        Some(on) => title.set("role", "button").on(&["press"]).with(
            node("view")
                .set("direction", "row")
                .set("align", "center")
                .with(
                    node("view")
                        .set("margin", [0.0, 0.0, 4.0, 0.0])
                        .set("scaleFactor", 0.75)
                        .with(checkbox(on)),
                )
                .with(label(
                    "Follow Category".to_owned(),
                    12.0,
                    600,
                    16.0,
                    ink::SUBTLE,
                )),
        ),
    }
}

fn line() -> Node {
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

fn browsed(channel: &Channel, on: bool) -> Node {
    let words = node("view")
        .set("direction", "column")
        .set("flex", 1.0)
        .set("align", "stretch")
        .with(
            label(channel.name.clone(), 16.0, 500, 20.0, ink::PRIMARY)
                .set("maxLines", 1)
                .set("shrink", true),
        );

    node("view")
        .set("direction", "row")
        .set("width", "fill")
        .set("minHeight", 56.0)
        .set("padding", [12.0, 12.0, 12.0, 12.0])
        .set("align", "center")
        .set("background", ROW_FILL)
        .set("pressFeedback", "none")
        .set("role", "button")
        .set("accessibilityLabel", channel.name.clone())
        .set("accessibilityId", format!("{FOLLOW}{}", channel.id))
        .set("pressDelay", 130)
        .on(&["press"])
        .with(
            picture(&format!("res://{}", channel_icon(channel)), 24.0, 24.0, 0.0)
                .set("margin", [4.0, 4.0, 16.0, 4.0])
                .set("tint", ink::PRIMARY),
        )
        .with(words)
        .with(
            node("view")
                .set("margin", [18.0, 0.0, 0.0, 0.0])
                .with(checkbox(on)),
        )
}

impl Composer<'_> {
    fn follows(&self, channel: &Channel) -> bool {
        !self.view.unfollowed.contains(&channel.id)
    }

    fn group_of(&self, channels: &[&Channel]) -> Node {
        let mut group = node("view")
            .set("direction", "column")
            .set("width", "fill")
            .set("align", "start")
            .set("radius", CORNER)
            .set("clip", true);

        for (place, channel) in channels.iter().enumerate() {
            if place > 0 {
                group = group.with(line());
            }

            group = group.with(browsed(channel, self.follows(channel)));
        }

        group
    }

    fn browse_channels(&mut self) {
        let tree = self.tree;
        let Some(page) = of_kind(tree, "scroll")
            .into_iter()
            .rfind(|scroll| prop(scroll, "accessibilityLabel") == "Browse Channels")
            .and_then(|scroll| children(scroll).next())
        else {
            return;
        };
        let channels: Vec<&Channel> = self
            .snapshot
            .channels
            .iter()
            .filter(|channel| channel.kind != "category")
            .filter(|channel| {
                channel
                    .name
                    .to_lowercase()
                    .contains(&self.view.browse_query.trim().to_lowercase())
            })
            .collect();
        let loose: Vec<&Channel> = channels
            .iter()
            .copied()
            .filter(|channel| channel.parent.is_none())
            .collect();
        let mut shown = Vec::new();

        if !loose.is_empty() {
            shown.push(group_title(LOOSE, UNFILED, None));
            shown.push(self.group_of(&loose));
        }

        for category in &self.snapshot.channels {
            let held: Vec<&Channel> = channels
                .iter()
                .copied()
                .filter(|channel| channel.parent.as_deref() == Some(category.id.as_str()))
                .collect();

            if category.kind != "category" || held.is_empty() {
                continue;
            }

            let all_followed = held.iter().all(|channel| self.follows(channel));
            shown.push(group_title(
                &format!("{CATEGORY}{}", category.id),
                &category.name,
                Some(all_followed),
            ));
            shown.push(self.group_of(&held));
        }

        self.fill(page, Vec::new(), &shown);
    }

    pub fn shows_favorites(&self) -> bool {
        named(self.tree, "favorites-add").is_some()
    }

    fn favorites(&mut self) {
        let tree = self.tree;

        if !self.shows_favorites() {
            return;
        }

        let Some(list) = named(tree, "channel-list") else {
            return;
        };
        let rows: Vec<Node> = self
            .view
            .favorites
            .iter()
            .filter_map(|id| self.snapshot.channel(id))
            .map(|channel| server::channel_row(channel, channel.id == self.view.channel))
            .collect();

        self.fill(list, Vec::new(), &rows);
    }

    fn empty_lists(&mut self) {
        for title in ["invites-title", "audit-title"] {
            let Some(page) = self.page_body(title) else {
                continue;
            };
            let Some(list) = of_kind(page, "list").first().copied() else {
                continue;
            };
            let kept = children(list)
                .filter(|row| named(row, "pause-invites").is_some())
                .filter_map(id_of)
                .collect();

            self.fill(list, kept, &[]);
        }

        let apps = all(self.tree, &|node| {
            children(node).any(|row| prop(row, "accessibilityId") == "integrations-app")
        });

        if let Some(apps) = apps.last() {
            self.fill(apps, Vec::new(), &[]);
        }

        let heading = of_kind(self.tree, "text")
            .into_iter()
            .rfind(|text| prop(text, "text") == "Bots and Apps");
        self.update(heading, &[("text", "".into())]);
    }

    fn status_editor(&mut self) {
        let tree = self.tree;
        let is_field = |node: &Value| prop(node, "accessibilityLabel") == STATUS_FIELD;
        let field = of_kind(tree, "input")
            .into_iter()
            .rfind(|node| is_field(node));

        if field.is_none() {
            return;
        }

        let kept = self.view.status_text.clone();
        let draft = self.view.status_draft.clone().unwrap_or(kept.clone());
        self.wake_save(draft != kept);
        self.update(
            field,
            &[("value", draft.into()), ("placeholder", STATUS_HINT.into())],
        );
    }

    fn status_bar(&mut self) {
        let text = self.view.status_text.clone();

        if text.is_empty() {
            return;
        }

        let tree = self.tree;
        let names = ["Online", "Idle", "Do Not Disturb", "Invisible"];
        let is_bar = |node: &Value| prop(node, "accessibilityId") == "you_bar_profile_button";
        let Some(bar) = all(tree, &|node| children(node).any(is_bar))
            .last()
            .copied()
        else {
            return;
        };
        let line = of_kind(bar, "text")
            .into_iter()
            .find(|node| names.contains(&prop(node, "text")));
        self.update(line, &[("text", text.into())]);
    }

    fn own_name(&mut self) {
        let Some(name) = self.view.own_name.clone() else {
            return;
        };
        let tree = self.tree;

        for text in of_kind(tree, "text") {
            if prop(text, "text") == OWN_NAME {
                self.update(Some(text), &[("text", name.clone().into())]);
            }
        }
    }

    fn wake_save(&mut self, awake: bool) {
        if !awake {
            return;
        }

        let is_save = |node: &Value| {
            prop(node, "accessibilityLabel") == "Save"
                && node["props"]["accessibilityDisabled"] == true
        };
        let save = all(self.tree, &is_save).last().copied();
        self.update(
            save,
            &[
                ("opacity", 1.0.into()),
                ("pointerEvents", Prop::Unset),
                ("accessibilityDisabled", false.into()),
            ],
        );
    }

    fn profile_editor(&mut self) {
        let tree = self.tree;
        let shown = self
            .view
            .name_draft
            .clone()
            .or_else(|| self.view.own_name.clone());
        let Some(name) = shown else {
            return;
        };
        let field = of_kind(tree, "input")
            .into_iter()
            .rfind(|node| prop(node, "accessibilityLabel") == NAME_FIELD);

        if field.is_some() {
            self.wake_save(self.view.name_draft.is_some());
        }

        self.update(field, &[("value", name.into())]);
    }

    fn server_mute(&mut self) {
        let Some(row) = named(self.tree, "notify-mute") else {
            return;
        };
        let verb = if self.view.server_muted {
            "Unmute"
        } else {
            "Mute"
        };
        let name = self.snapshot.server.name.clone();
        self.update(
            Some(row),
            &[("accessibilityLabel", format!("{verb} {name}").into())],
        );
        self.update(
            of_kind(row, "text").first().copied(),
            &[(
                "spans",
                Prop::List(vec![
                    Prop::Map(vec![("text", format!("{verb} ").into())]),
                    Prop::Map(vec![("text", name.into()), ("weight", 600.into())]),
                ]),
            )],
        );
    }

    fn voice_mode(&mut self) {
        let Some(mode) = self.view.voice_mode.clone() else {
            return;
        };
        let Some(row) = named(self.tree, "Input Mode") else {
            return;
        };
        let shown = of_kind(row, "text").last().copied();
        self.update(shown, &[("text", mode.clone().into())]);
        self.update(
            Some(row),
            &[("accessibilityLabel", format!("Input Mode, {mode}").into())],
        );
    }

    pub fn recorded_pages(&mut self) {
        self.browse_channels();
        self.favorites();
        self.empty_lists();
        self.status_editor();
        self.status_bar();
        self.own_name();
        self.profile_editor();
        self.server_mute();
        self.voice_mode();
        self.choices();
    }
}
