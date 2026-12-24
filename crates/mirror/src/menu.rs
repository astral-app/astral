use crate::compose::{Composer, ME, all, children, id_of, named, of_kind, prop};
use crate::ink;
use crate::node::{Node, node};
use crate::snapshot::{Message, Unsent};
use crate::text::label;
use serde_json::Value;

const ACTION: &str = "message.actions.";
const QUICK: &str = "message.actions.quick_reaction:";
const CORNER: f64 = 12.0;
const LETTER: &str = "message.actions.quick_reaction:unicode:1f1f4";
const JOY: &str = "message.actions.quick_reaction:unicode:1f602";
const HEART: &str = "message.actions.quick_reaction:unicode:2764-fe0f";

pub type Row = (&'static str, &'static str, &'static str);

const EDIT: Row = ("edit", "Edit Message", "ic_mana_pencil");
const RETRY: Row = ("retry", "Retry", "ic_mana_retry");
const REPLY: Row = ("reply", "Reply", "ic_mana_arrow_angle_left_up");
const FORWARD: Row = ("forward", "Forward", "ic_mana_arrow_angle_right_up");
const CREATE_THREAD: Row = ("create_thread", "Create Thread", "ic_mana_thread");
const VIEW_THREAD: Row = ("view_thread", "View Thread", "ic_mana_thread");
const COPY_TEXT: Row = ("copy_text", "Copy Text", "ic_mana_copy");
const MARK_UNREAD: Row = ("mark_unread", "Mark Unread", "ic_mana_chat_mark_unread");
const REACTIONS: Row = ("reactions", "Reactions", "ic_mana_reaction");
const PIN: Row = ("pin", "Pin Message", "ic_mana_pin");
const UNPIN: Row = ("unpin", "Unpin Message", "ic_mana_pin");
const BOOKMARK: Row = (
    "bookmark_save",
    "Bookmark Message",
    "ic_mana_bookmark_outline",
);
const UNBOOKMARK: Row = ("bookmark_remove", "Remove Bookmark", "ic_mana_bookmark");
const REMINDER: Row = ("reminder_create", "Create Reminder", "ic_mana_clock");
const APPS: Row = ("apps", "Apps", "ic_mana_robot");
const DIRECT: Row = ("send_dm", "Message", "ic_mana_chat");
const MENTION: Row = ("mention", "Mention", "ic_mana_at");
const COPY_LINK: Row = ("copy_link", "Copy Message Link", "ic_mana_link");
const COPY_ID: Row = ("copy_id", "Copy Message ID", "ic_mana_id");
const REPORT: Row = ("report", "Report", "ic_mana_flag");
const CLEAR_REACTIONS: Row = (
    "remove_all_reactions",
    "Remove All Reactions",
    "ic_mana_trash",
);
const DELETE: Row = ("delete", "Delete Message", "ic_mana_trash");

fn divider() -> Node {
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

type Identity = dyn Fn(Row) -> (String, String);

fn row(shown: Row, color: u32, (first, last): (bool, bool), identity: &Identity) -> Node {
    let (action, name, icon) = shown;
    let (id, key) = identity(shown);
    let opens_more = matches!(action, "apps" | "reminder_create");
    let chevron = opens_more.then(|| {
        node("view")
            .set("direction", "row")
            .set("margin", [8.0, 0.0, 8.0, 0.0])
            .set("width", 12.0)
            .set("height", 24.0)
            .set("align", "center")
            .set("justify", "center")
            .set("clip", true)
            .with(
                node("image")
                    .set("uri", "res://ic_mana_chevron_small_right")
                    .set("width", 12.0)
                    .set("height", 24.0)
                    .set("tint", ink::SUBTLE),
            )
    });
    let line = node("view")
        .set("direction", "row")
        .set("padding", [12.0, 12.0, 12.0, 12.0])
        .set("width", "fill")
        .set("minHeight", 56.0)
        .set("align", "center")
        .with(
            node("image")
                .set("uri", format!("res://{icon}"))
                .set("margin", [4.0, 4.0, 16.0, 4.0])
                .set("width", 24.0)
                .set("height", 24.0)
                .set("tint", color)
                .set("scale", "fit"),
        )
        .with(
            node("view")
                .set("direction", "column")
                .set("flex", 1.0)
                .set("align", "stretch")
                .with(label(name, 16.0, 500, 20.0, color)),
        )
        .maybe(chevron);
    let mut shown = node("view")
        .set("direction", "column")
        .set("width", "fill")
        .set("background", ink::CARD_SHEEN);

    if first {
        shown = shown
            .set("radiusTopLeft", CORNER)
            .set("radiusTopRight", CORNER);
    }

    if last {
        shown = shown
            .set("radiusBottomRight", CORNER)
            .set("radiusBottomLeft", CORNER);
    }

    if !key.is_empty() {
        shown = shown.set("key", key);
    }

    shown
        .set("pressFeedback", "none")
        .set("align", "stretch")
        .set("role", "button")
        .set("accessibilityLabel", name)
        .set("accessibilityId", id)
        .set("pressDelay", 130)
        .on(&["press"])
        .with(line)
}

pub fn card(rows: &[Row], color: u32, identity: &Identity) -> Vec<Node> {
    let last = rows.len().saturating_sub(1);

    rows.iter()
        .enumerate()
        .flat_map(|(place, shown)| {
            [
                Some(row(*shown, color, (place == 0, place == last), identity)),
                (place != last).then(divider),
            ]
        })
        .flatten()
        .collect()
}

pub fn chosen(rows: &[(Row, bool)]) -> Vec<Row> {
    rows.iter()
        .filter_map(|(row, shown)| shown.then_some(*row))
        .collect()
}

impl Composer<'_> {
    pub fn message_menu(&mut self) {
        let tree = self.tree;
        if self.view.pressed.is_none() {
            return;
        }

        let message = self.pressed_message().unwrap_or_default();
        let own = message.author == ME;
        let moderates = self.view.moderates;
        let private = self.direct().is_some();
        let threaded = self.snapshot.thread(&message.id).is_some();
        let in_thread = self.thread().is_some();
        let has_reactions = !message.reactions.is_empty();
        let is_notice = message.notice.is_some();
        let saved = self
            .view
            .saved
            .iter()
            .any(|(_, saved)| *saved == message.id);
        let unsent = message.unsent;
        let sent_cards = [
            chosen(&[
                (EDIT, own && !message.forwarded && !is_notice),
                (REPLY, !is_notice),
                (FORWARD, !is_notice),
                (VIEW_THREAD, threaded),
                (CREATE_THREAD, !threaded && !in_thread && !private),
            ]),
            chosen(&[
                (COPY_TEXT, !message.content.is_empty()),
                (MARK_UNREAD, true),
                (REACTIONS, has_reactions),
                (UNPIN, message.pinned && (moderates || private)),
                (PIN, !message.pinned && (moderates || private)),
                (BOOKMARK, !saved),
                (UNBOOKMARK, saved),
                (REMINDER, true),
                (APPS, true),
                (DIRECT, !own && !private),
                (MENTION, true),
                (COPY_LINK, true),
                (COPY_ID, true),
            ]),
            chosen(&[
                (REPORT, !own),
                (CLEAR_REACTIONS, has_reactions && moderates),
                (DELETE, own || moderates),
            ]),
        ];
        let cards = if unsent.is_some() {
            [
                chosen(&[(RETRY, unsent == Some(Unsent::Failed))]),
                vec![COPY_TEXT],
                vec![DELETE],
            ]
        } else {
            sent_cards
        };
        let holds_actions = |node: &Value| {
            children(node).any(|child| {
                let id = prop(child, "accessibilityId");
                id.starts_with(ACTION)
                    && !id.starts_with(QUICK)
                    && !id.ends_with(".root")
                    && !id.ends_with(".add_reaction")
            })
        };

        for ((holder, rows), color) in all(tree, &holds_actions).into_iter().zip(cards).zip([
            ink::PRIMARY,
            ink::PRIMARY,
            ink::DANGER,
        ]) {
            self.replace(
                Some(holder),
                &card(&rows, color, &|(action, _, _)| {
                    (format!("{ACTION}{action}"), String::new())
                }),
            );
        }

        self.usual_reaction();
        self.no_letter();
    }

    fn usual_reaction(&mut self) {
        let tree = self.tree;
        let custom = all(tree, &|node| {
            prop(node, "accessibilityId").starts_with("message.actions.quick_reaction:custom")
        });

        for button in custom {
            self.update(
                Some(button),
                &[
                    ("accessibilityId", HEART.into()),
                    ("accessibilityLabel", "Add Reaction: heart".into()),
                ],
            );
            self.update(
                of_kind(button, "image").first().copied(),
                &[("uri", "emoji://2764-fe0f".into())],
            );
        }
    }

    fn no_letter(&mut self) {
        let Some(button) = named(self.tree, LETTER) else {
            return;
        };
        self.update(
            Some(button),
            &[
                ("accessibilityId", JOY.into()),
                ("accessibilityLabel", "Add Reaction: joy".into()),
            ],
        );
        self.update(
            of_kind(button, "text").first().copied(),
            &[("text", "😂".into())],
        );
    }

    pub fn pressed_message(&self) -> Option<Message> {
        let pressed = self.view.pressed.as_ref()?;

        self.messages()
            .into_iter()
            .rfind(|message| message.id == *pressed)
    }

    pub fn reactions_sheet(&mut self) {
        let tree = self.tree;
        let lists = all(tree, &|node| {
            node["kind"] == "list" && prop(node, "accessibilityLabel") == "Reactions"
        });
        let (Some(list), Some(message)) = (lists.last().copied(), self.pressed_message()) else {
            return;
        };
        let Some(sheet) = all(tree, &|node| {
            node["kind"] == "sheet" && all(node, &|part| part["id"] == list["id"]).len() == 1
        })
        .last()
        .copied() else {
            return;
        };
        let picked = self
            .view
            .reaction
            .min(message.reactions.len().saturating_sub(1));
        let Some(shown) = message.reactions.get(picked) else {
            return;
        };
        let names = &self.view.reaction_names;
        let name_at = |place: usize| names.get(place).map_or("", String::as_str);
        let chips: Vec<Node> = message
            .reactions
            .iter()
            .enumerate()
            .map(|(place, reaction)| {
                crate::reactions::chip(reaction, name_at(place), place == picked)
            })
            .collect();
        let bar = all(sheet, &|node| prop(node, "role") == "tablist")
            .first()
            .copied();
        self.replace(bar, &chips);
        self.update(
            of_kind(sheet, "text")
                .into_iter()
                .find(|text| text["props"]["flex"] == 1.0 && text["props"]["fontSize"] == 14.0),
            &[("text", name_at(picked).into())],
        );

        let writing = self.writing();
        let removable = shown
            .mine
            .then(|| {
                all(list, &|node| node["props"]["rowActions"] == true)
                    .first()
                    .copied()
            })
            .flatten();
        let mut rows: Vec<Node> = self
            .view
            .reactors
            .iter()
            .filter(|person| removable.is_none() || person.as_str() != ME)
            .map(|person| crate::reactions::person(&writing.person(person)))
            .collect();
        let kept: Vec<i32> = removable.and_then(id_of).into_iter().collect();
        let unnamed = usize::try_from(shown.count)
            .unwrap_or_default()
            .saturating_sub(rows.len() + kept.len());

        if unnamed > 0 {
            rows.push(crate::reactions::others(unnamed));
        }

        if let Some(row) = removable {
            self.dress_own_reactor(row, &writing.person(ME));
        }

        self.fill(list, kept, &rows);
        self.update(Some(list), &[("footerRows", 0.into())]);
    }

    fn dress_own_reactor(&mut self, row: &Value, person: &crate::snapshot::Person) {
        let name = of_kind(row, "text")
            .into_iter()
            .find(|text| text["props"]["fontSize"] == 16.0);
        self.update(name, &[("text", person.name.clone().into())]);
        let avatar = of_kind(row, "image")
            .into_iter()
            .find(|image| image["props"]["radius"] == 9999.0);
        self.update(
            avatar,
            &[("uri", crate::message::avatar_uri(person).into())],
        );
    }
}
