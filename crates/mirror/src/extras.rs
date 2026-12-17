use serde_json::Value;

use crate::ME;
use crate::compose::{Composer, all, children, id_of, named, of_kind, prop};
use crate::ink;
use crate::message::{avatar_uri, picture, rows};
use crate::node::{Node, Prop, node};
use crate::server::channel_icon;
use crate::text::label;

const CREATE_EVENTS: u64 = 1 << 44;
const MANAGE_EVENTS: u64 = 1 << 33;
const ADMINISTRATOR: u64 = 1 << 3;
const INVITE_ROW: &str = "invite-row-";
const NOTE_LIMIT: usize = 120;
const CORNER: f64 = 12.0;
const CARD_CORNER: f64 = 16.0;
const CARD_FILL: u32 = 0x1497_979f;
const BUTTON_FILL: u32 = 0x1fd6_edff;
const DISABLED: f64 = 0.5;

fn status_name(status: &str) -> &'static str {
    match status {
        "online" => "Online",
        "dnd" => "Do Not Disturb",
        "offline" | "invisible" => "Invisible",
        _ => "Idle",
    }
}

fn with_text<'a>(tree: &'a Value, text: &str) -> Option<&'a Value> {
    all(tree, &|node| prop(node, "text") == text)
        .first()
        .copied()
}

fn holds(tree: &Value, wanted: &dyn Fn(&Value) -> bool) -> bool {
    !all(tree, wanted).is_empty()
}

fn invite_button(id: &str, sent: bool) -> Node {
    let button = node("view")
        .set("direction", "row")
        .set("padding", [13.0, 7.0, 13.0, 7.0])
        .set("minWidth", 66.0)
        .set("minHeight", 32.0)
        .set("align", "center")
        .set("justify", "center")
        .set("background", BUTTON_FILL)
        .set("radius", 8.0)
        .set("borderColor", 0x00ff_ffff)
        .set("borderWidth", 1.0)
        .set("clip", true)
        .set("pressFeedback", "none")
        .set("role", "button")
        .set("accessibilityLabel", if sent { "Sent" } else { "Invite" })
        .set("accessibilityId", format!("invite-send-{id}"))
        .with(label(
            if sent { "Sent" } else { "Invite" }.to_owned(),
            14.0,
            600,
            18.0,
            ink::PRIMARY,
        ));

    if sent {
        button.set("opacity", DISABLED)
    } else {
        button.on(&["press"])
    }
}

impl Composer<'_> {
    fn own_status(&self) -> &str {
        self.snapshot
            .statuses
            .get(ME)
            .map_or("idle", String::as_str)
    }

    pub fn status(&mut self) {
        let tree = self.tree;
        let status = self.own_status().to_owned();
        let name = status_name(&status);
        let icon = match status.as_str() {
            "online" | "dnd" | "idle" => status.as_str(),
            _ => "offline",
        };
        let is_bar = |node: &Value| prop(node, "accessibilityId") == "you_bar_profile_button";
        let bars = all(tree, &|node| children(node).any(is_bar));
        let places = bars
            .into_iter()
            .chain(named(tree, "you-scroll"))
            .collect::<Vec<_>>();

        for place in places {
            let dot = of_kind(place, "image")
                .into_iter()
                .find(|image| prop(image, "uri").starts_with("res://rn_status_"));
            self.update(dot, &[("uri", format!("res://rn_status_{icon}").into())]);
            self.update(with_text(place, "Idle"), &[("text", name.into())]);
        }
    }

    pub fn account_sheet(&mut self) {
        let tree = self.tree;
        let is_picker = |node: &Value| {
            prop(node, "role") == "radiogroup"
                && prop(node, "accessibilityLabel") == "Online Status"
        };
        let Some(sheet) = of_kind(tree, "sheet")
            .into_iter()
            .rfind(|sheet| holds(sheet, &is_picker))
        else {
            return;
        };
        let is_tools = |node: &Value| prop(node, "text") == "Developer Tools";
        let Some(sections) = all(sheet, &|node| {
            children(node).any(|child| children(child).any(is_tools))
        })
        .first()
        .copied() else {
            return;
        };
        let kept: Vec<i32> = children(sections)
            .filter(|section| !holds(section, &is_tools))
            .filter_map(id_of)
            .collect();

        if let Some(id) = id_of(sections) {
            self.writer.children(id, &kept);
        }

        let status = named(sheet, "custom-status-edit");
        let shown = status
            .map(|status| of_kind(status, "image"))
            .unwrap_or_default();
        self.update(
            shown.first().copied(),
            &[
                ("uri", "res://ic_mana_reaction".into()),
                ("tint", ink::SUBTLE.into()),
            ],
        );
        self.update(
            status.and_then(|status| of_kind(status, "text").first().copied()),
            &[
                ("text", "Set a custom status".into()),
                ("color", ink::SUBTLE.into()),
            ],
        );
        self.update(
            all(sheet, &|node| {
                prop(node, "accessibilityLabel") == "Clear custom status"
            })
            .first()
            .copied(),
            &[("opacity", 0.0.into()), ("on", Prop::Unset)],
        );
    }

    fn may_create_events(&self) -> bool {
        self.snapshot.server.allowed & (ADMINISTRATOR | MANAGE_EVENTS | CREATE_EVENTS) != 0
    }

    pub fn events_sheet(&mut self) {
        let tree = self.tree;
        let Some(empty) = with_text(tree, "There are no upcoming events.").and_then(id_of) else {
            return;
        };

        if self.may_create_events() {
            return;
        }

        let Some(body) = all(tree, &|node| {
            children(node).any(|child| id_of(child) == Some(empty))
        })
        .first()
        .and_then(|node| id_of(node)) else {
            return;
        };
        self.writer.children(body, &[empty]);
        self.update(
            all(tree, &|node| {
                prop(node, "accessibilityLabel") == "Create Event"
            })
            .first()
            .copied(),
            &[("opacity", 0.0.into()), ("on", Prop::Unset)],
        );
    }

    fn invite_row(&self, id: &str, first: bool, last: bool) -> Node {
        let person = self.writing().contact(id);
        let corner = |rounded: bool| if rounded { CORNER } else { 0.0 };
        let line = node("view")
            .set("direction", "row")
            .set("padding", [12.0, 12.0, 12.0, 12.0])
            .set("width", "fill")
            .set("minHeight", 56.0)
            .set("align", "center")
            .with(
                picture(avatar_uri(&person), 32.0, 32.0, 9999.0)
                    .set("margin", [0.0, 0.0, 12.0, 0.0]),
            )
            .with(
                node("view")
                    .set("direction", "column")
                    .set("flex", 1.0)
                    .set("align", "stretch")
                    .with(
                        label(person.name.clone(), 16.0, 600, 20.0, ink::NORMAL).set("maxLines", 1),
                    ),
            )
            .with(
                node("view")
                    .set("margin", [18.0, 0.0, 0.0, 0.0])
                    .set("align", "stretch")
                    .with(invite_button(
                        id,
                        self.view.invited.iter().any(|invited| invited == id),
                    )),
            );
        let divider = (!last).then(|| {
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
        });

        node("view")
            .set("direction", "column")
            .set("width", "fill")
            .set("align", "stretch")
            .with(
                node("view")
                    .set("direction", "column")
                    .set("width", "fill")
                    .set("background", ink::CARD_SHEEN)
                    .set("radiusTopLeft", corner(first))
                    .set("radiusTopRight", corner(first))
                    .set("radiusBottomLeft", corner(last))
                    .set("radiusBottomRight", corner(last))
                    .set("align", "stretch")
                    .set("accessibilityId", format!("{INVITE_ROW}{id}"))
                    .with(line),
            )
            .maybe(divider)
    }

    pub fn invite_sheet(&mut self) {
        let tree = self.tree;
        let is_row = |node: &Value| prop(node, "accessibilityId").starts_with(INVITE_ROW);
        let Some(sheet) = of_kind(tree, "sheet")
            .into_iter()
            .rfind(|sheet| holds(sheet, &is_row))
        else {
            return;
        };
        let query = self.view.invite_query.trim().to_lowercase();
        let friends: Vec<&str> = self
            .snapshot
            .friends
            .iter()
            .map(|friend| friend.id.as_str())
            .filter(|id| {
                let person = self.writing().contact(id);

                person.name.to_lowercase().contains(&query)
                    || person.username.to_lowercase().contains(&query)
            })
            .collect();
        let shown: Vec<Node> = friends
            .iter()
            .enumerate()
            .map(|(place, id)| self.invite_row(id, place == 0, place + 1 == friends.len()))
            .collect();

        if let Some(list) = of_kind(sheet, "list")
            .into_iter()
            .find(|list| holds(list, &is_row))
        {
            self.fill(list, Vec::new(), &shown);
        }

        let asked = format!("Invite friends to {}", self.snapshot.server.name);
        self.update(
            of_kind(sheet, "input").first().copied(),
            &[
                ("placeholder", asked.into()),
                ("value", self.view.invite_query.clone().into()),
            ],
        );
        let is_link = |node: &Value| prop(node, "text") == "Edit invite link.";
        let expiry = all(sheet, &|node| children(node).any(is_link))
            .first()
            .and_then(|line| children(line).next());
        self.update(
            expiry,
            &[("text", "Your invite link expires in 30 days. ".into())],
        );
    }

    fn saved_card(&self, channel: &str, message: &str) -> Option<Node> {
        let place = self.snapshot.channel(channel)?;
        let message = self
            .snapshot
            .messages
            .get(channel)?
            .iter()
            .find(|known| known.id == message)?;
        let icon = |uri: String, size: f64| {
            node("image")
                .set("uri", uri)
                .set("width", size)
                .set("height", size)
                .set("tint", ink::SUBTLE)
        };
        let server = self.snapshot.server.icon.clone().unwrap_or_default();
        let heading = node("view")
            .set("direction", "row")
            .set("padding", [16.0, 16.0, 16.0, 16.0])
            .set("width", "fill")
            .set("gap", 8.0)
            .set("align", "center")
            .with(picture(&server, 24.0, 24.0, 8.0))
            .with(icon("res://ic_mana_chevron_small_right".to_owned(), 12.0))
            .with(
                node("view")
                    .set("direction", "row")
                    .set("gap", 4.0)
                    .set("shrink", true)
                    .set("align", "center")
                    .with(icon(format!("res://{}", channel_icon(place)), 12.0))
                    .with(
                        label(place.name.clone(), 16.0, 600, 20.0, ink::PRIMARY)
                            .set("maxLines", 1)
                            .set("shrink", true),
                    ),
            );
        let shown = rows(std::slice::from_ref(message), &self.writing(), None)
            .pop()?
            .set("padding", [0.0, 12.0, 0.0, 10.33])
            .set("rowActions", false)
            .set("accessibilityId", "for-later-message");

        Some(
            node("view")
                .set("padding", [16.0, 0.0, 16.0, 0.0])
                .set("margin", [0.0, 0.0, 0.0, 16.0])
                .set("width", "fill")
                .set("align", "stretch")
                .set("role", "button")
                .set("accessibilityLabel", message.content.clone())
                .set(
                    "accessibilityId",
                    format!("for-later-item:{channel}:{}", message.id),
                )
                .set("pressFeedback", "none")
                .on(&["press"])
                .with(
                    node("view")
                        .set("direction", "column")
                        .set("padding", [1.0, 1.0, 1.0, 1.0])
                        .set("width", "fill")
                        .set("background", CARD_FILL)
                        .set("radius", CARD_CORNER)
                        .set("borderColor", ink::LINE)
                        .set("borderWidth", 1.0)
                        .set("clip", true)
                        .set("align", "stretch")
                        .with(heading)
                        .with(
                            node("view")
                                .set("width", "fill")
                                .set("height", 1.0)
                                .set("background", CARD_FILL)
                                .set("align", "stretch"),
                        )
                        .with(shown),
                ),
        )
    }

    pub fn bookmarks(&mut self) {
        let tree = self.tree;
        let is_title = |node: &Value| {
            prop(node, "accessibilityId") == "for-later-title" && prop(node, "text") == "Bookmarks"
        };
        let Some(page) = all(tree, &|node| {
            prop(node, "presentation") == "pageSheet" && holds(node, &is_title)
        })
        .last()
        .copied() else {
            return;
        };
        let shown: Vec<Node> = self
            .view
            .saved
            .iter()
            .rev()
            .filter_map(|(channel, message)| self.saved_card(channel, message))
            .collect();

        if let Some(list) = of_kind(page, "list").first() {
            self.fill(list, Vec::new(), &shown);
        }
    }

    pub fn friend_request(&mut self) {
        let tree = self.tree;
        let Some(send) = named(tree, "add-friend-send") else {
            return;
        };
        let request = &self.view.request;
        let ready = !request.title.trim().is_empty();
        let fields = of_kind(tree, "input");
        let name = fields
            .iter()
            .copied()
            .find(|field| prop(field, "placeholder") == "Enter a username");
        let note = fields
            .iter()
            .copied()
            .rfind(|field| field["props"]["maxLength"] == NOTE_LIMIT);
        self.update(name, &[("value", request.title.clone().into())]);
        self.update(note, &[("value", request.message.clone().into())]);
        let left = NOTE_LIMIT.saturating_sub(request.message.chars().count());
        self.update(
            all(tree, &|node| {
                prop(node, "accessibilityLabel").starts_with("Character count,")
            })
            .last()
            .copied(),
            &[
                ("text", left.to_string().into()),
                (
                    "accessibilityLabel",
                    format!("Character count, {left} characters remaining").into(),
                ),
            ],
        );

        if ready {
            self.update(
                Some(send),
                &[
                    ("opacity", 1.0.into()),
                    ("pointerEvents", Prop::Unset),
                    ("on", Prop::List(vec!["press".into()])),
                ],
            );
        }
    }
}
