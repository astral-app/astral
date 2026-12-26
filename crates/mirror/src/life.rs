use serde_json::Value;

use crate::choices::rows;
use crate::clock::Clock;
use crate::compose::{Composer, all, children, id_of, named, of_kind, prop};
use crate::ink;
use crate::message::picture;
use crate::node::{Node, node};
use crate::snapshot::{ChoiceOption, EventDraft, Listed};
use crate::text::label;

const WHERE: &str = "Where is your event?";
pub const EVENT_NAME: &str = "Event Topic";
pub const EVENT_PLACE: &str = "Enter a location";
pub const EVENT_ABOUT: &str = "Event Description";
pub const EVENT_START: &str = "event-start-";
pub const EVENT_NEXT: &str = "guild-event-where-next";
pub const EVENT_CREATE: &str = "guild-event-details-next";
pub const LISTED: &str = "listed-";

/// When a new event can start, in minutes from now.
pub const EVENT_STARTS: [(&str, i64); 4] = [
    ("In an hour", 60),
    ("In three hours", 180),
    ("Tomorrow", 1440),
    ("Next week", 10_080),
];

const MINUTE_MS: i64 = 60_000;
const NO_EVENTS: &str = "There are no upcoming events.";
const TITLES: [&str; 5] = [
    "invites-title",
    "audit-title",
    "guild-webhooks-title",
    "guild-emoji-title",
    "guild-stickers-title",
];

fn listed_row(entry: &Listed) -> Node {
    let image = if entry.icon.starts_with("res://") {
        picture(&entry.icon, 24.0, 24.0, 0.0).set("tint", ink::SUBTLE)
    } else {
        picture(
            &entry.icon,
            32.0,
            32.0,
            if entry.is_face { 9999.0 } else { 4.0 },
        )
    };
    let words = node("view")
        .set("direction", "column")
        .set("flex", 1.0)
        .set("align", "stretch")
        .with(label(entry.name.clone(), 16.0, 600, 20.0, ink::PRIMARY))
        .maybe(
            (!entry.detail.is_empty())
                .then(|| label(entry.detail.clone(), 14.0, 400, 18.0, ink::SUBTLE)),
        );

    node("view")
        .set("direction", "row")
        .set("gap", 12.0)
        .set("padding", [16.0, 10.0, 16.0, 10.0])
        .set("width", "fill")
        .set("minHeight", 56.0)
        .set("align", "center")
        .set("role", "button")
        .set("pressFeedback", "none")
        .set("accessibilityId", format!("{LISTED}{}", entry.id))
        .set(
            "accessibilityLabel",
            format!("{}, {}", entry.name, entry.detail),
        )
        .set("key", format!("{LISTED}{}", entry.id))
        .on(&["press"])
        .with(
            node("view")
                .set("width", 32.0)
                .set("height", 32.0)
                .set("align", "center")
                .set("justify", "center")
                .with(image),
        )
        .with(words)
}

fn heading(text: &str) -> Node {
    node("view")
        .set("margin", [0.0, 16.0, 0.0, 8.0])
        .with(label(text.to_owned(), 14.0, 600, 18.0, ink::SUBTLE))
}

fn field(name: &str, hint: &str, value: &str) -> Node {
    node("view")
        .set("direction", "column")
        .set("width", "fill")
        .set("align", "stretch")
        .with(heading(name))
        .with(
            node("view")
                .set("padding", [12.0, 12.0, 12.0, 12.0])
                .set("width", "fill")
                .set("radius", 12.0)
                .set("background", ink::TILE_FAINT)
                .set("align", "stretch")
                .with(
                    node("input")
                        .set("width", "fill")
                        .set("fontSize", 16.0)
                        .set("color", ink::PRIMARY)
                        .set("placeholder", hint.to_owned())
                        .set("placeholderColor", ink::MUTED)
                        .set("value", value.to_owned())
                        .set("accessibilityLabel", name.to_owned())
                        .on(&["changeText"]),
                ),
        )
}

impl Composer<'_> {
    fn listed_rows(&self) -> Vec<Node> {
        self.view.listed.iter().map(listed_row).collect()
    }

    fn event_list(&mut self) {
        let tree = self.tree;
        let holder = all(tree, &|node| {
            children(node).any(|child| child["kind"] == "text" && prop(child, "text") == NO_EVENTS)
        })
        .last()
        .copied();

        if let Some(holder) = holder.filter(|_| !self.view.listed.is_empty()) {
            let rows = self.listed_rows();
            self.update(
                Some(holder),
                &[
                    ("align", "stretch".into()),
                    ("padding", [0.0, 8.0, 0.0, 24.0].into()),
                ],
            );
            self.fill(holder, Vec::new(), &rows);
        }
    }

    fn event_details(&mut self, draft: &EventDraft) {
        let tree = self.tree;
        let Some(page) = of_kind(tree, "scroll").last().copied() else {
            return;
        };
        let Some(body) = children(page).next() else {
            return;
        };
        let clock = Clock {
            now_ms: self.view.now_ms,
            offset_minutes: self.view.offset_minutes,
        };
        let starts: Vec<ChoiceOption> = EVENT_STARTS
            .iter()
            .map(|(name, minutes)| ChoiceOption {
                id: format!("{EVENT_START}{minutes}"),
                name: (*name).to_owned(),
                detail: clock.short(clock.now_ms + minutes * MINUTE_MS),
                ..ChoiceOption::default()
            })
            .collect();
        let chosen = format!("{EVENT_START}{}", draft.after_minutes);
        let mut shown = vec![field(EVENT_NAME, "What's your event?", &draft.name)];

        if draft.is_elsewhere() {
            shown.push(field(
                EVENT_PLACE,
                "Add a location, link, or something.",
                &draft.location,
            ));
        }

        shown.push(heading("Start Time"));
        shown.push(
            node("view")
                .set("direction", "column")
                .set("width", "fill")
                .set("radius", 12.0)
                .set("clip", true)
                .set("role", "radiogroup")
                .set("align", "stretch")
                .all(rows(&starts, |id| id == chosen)),
        );
        shown.push(field(
            EVENT_ABOUT,
            "Tell people a little more about your event.",
            &draft.about,
        ));
        let titles = children(body)
            .filter(|child| {
                of_kind(child, "text")
                    .iter()
                    .any(|text| prop(text, "text") == WHERE)
            })
            .filter_map(id_of)
            .collect();
        self.fill(body, titles, &shown);

        let step = of_kind(tree, "text")
            .into_iter()
            .rfind(|text| prop(text, "text").starts_with("Step 1"));
        self.update(step, &[("text", "Step 2 of 2".into())]);

        for (before, now) in [
            (WHERE, "What's your event about?"),
            (
                "So no one gets lost on where to go.",
                "Fill out the details of your event.",
            ),
        ] {
            let title = of_kind(tree, "text")
                .into_iter()
                .rfind(|text| prop(text, "text") == before);
            self.update(title, &[("text", now.into())]);
        }

        if let Some(next) = named(tree, EVENT_NEXT) {
            self.update(
                Some(next),
                &[
                    ("accessibilityId", EVENT_CREATE.into()),
                    ("accessibilityLabel", "Create Event".into()),
                ],
            );
            self.update(
                of_kind(next, "text").last().copied(),
                &[("text", "Create Event".into())],
            );
        }
    }

    fn listed_page(&mut self, title: &str) {
        let Some(page) = self.page_body(title) else {
            return;
        };
        let rows = self.listed_rows();

        match title {
            "guild-webhooks-title" => {
                let holder = all(page, &|node| {
                    children(node).any(|row| prop(row, "accessibilityId").starts_with("webhook-1"))
                });

                if let Some(holder) = holder.last() {
                    self.fill(holder, Vec::new(), &rows);
                }
            }
            "guild-stickers-title" => {
                let slots = |node: &Value| {
                    children(node).any(|child| prop(child, "accessibilityId") == "sticker-tier-0")
                };

                if let Some(holder) = all(page, &slots).last().filter(|_| !rows.is_empty()) {
                    let kept = children(holder).filter_map(id_of).collect();
                    self.fill(holder, kept, &rows);
                }
            }
            _ => {
                let Some(list) = of_kind(page, "list").first().copied() else {
                    return;
                };
                let kept = children(list)
                    .filter(|row| {
                        named(row, "pause-invites").is_some()
                            || named(row, "Upload Emoji").is_some()
                            || (title == "guild-emoji-title" && rows.is_empty())
                    })
                    .filter_map(id_of)
                    .collect();
                self.fill(list, kept, &rows);
            }
        }
    }

    /// Shows what the server holds on the pages that were recorded empty.
    pub fn server_life(&mut self) {
        self.event_list();

        if let Some(draft) = self.view.event.clone().filter(|draft| draft.details) {
            self.event_details(&draft);
        }

        for title in TITLES {
            self.listed_page(title);
        }
    }
}
