use crate::answer;
use crate::clock::Clock;
use crate::dms::{group_beginning, is_group};
use crate::guard;
use crate::ink;
use crate::links::Link;
use crate::loading;
use crate::member_list;
use crate::message::{beginning, intro, rows};
use crate::myself;
use crate::node::{Node, Prop, Writer};
use crate::notices::thread_intro;
use crate::profile;
use crate::search;

use crate::server::{
    add_server, channel_icon, channel_rows, grouped, members, rail_item, rail_top,
};

use crate::snapshot::{Channel, Message, Person, Snapshot, View};
use crate::suggest;
use crate::text::Writing;
use crate::unread::{self, NEW_LINE};
use crate::window::{HeldRows, key};
use serde_json::Value;
use std::collections::BTreeMap;

const EARNED_BADGE: &str = "https://cdn.discordapp.com/badge-icons/astral-badge-";
const BADGE_ICONS: &str = "https://api.astral.llc/v1/badges/";
const FIRST_NODE: i32 = 1_500_000_000;
const FALLBACK_CHANNEL: &str = "chat";
const VOICE_BUTTON: &str = "Record Voice Message";
const SEND_BUTTON: &str = "send";
const SEND_SIZE: f64 = 36.0;
pub const ME: &str = "me";

pub fn children(tree: &Value) -> impl Iterator<Item = &Value> {
    tree["children"].as_array().into_iter().flatten()
}

pub fn id_of(tree: &Value) -> Option<i32> {
    i32::try_from(tree["id"].as_i64()?).ok()
}

pub fn prop<'a>(tree: &'a Value, name: &str) -> &'a str {
    tree["props"][name].as_str().unwrap_or_default()
}

fn find_all<'a>(tree: &'a Value, wanted: &dyn Fn(&Value) -> bool, found: &mut Vec<&'a Value>) {
    if wanted(tree) {
        found.push(tree);
    }

    for child in children(tree) {
        find_all(child, wanted, found);
    }
}

pub fn all<'a>(tree: &'a Value, wanted: &dyn Fn(&Value) -> bool) -> Vec<&'a Value> {
    let mut found = Vec::new();
    find_all(tree, wanted, &mut found);
    found
}

pub fn named<'a>(tree: &'a Value, id: &str) -> Option<&'a Value> {
    if prop(tree, "accessibilityId") == id {
        return Some(tree);
    }

    children(tree).find_map(|child| named(child, id))
}

pub fn of_kind<'a>(tree: &'a Value, kind: &str) -> Vec<&'a Value> {
    all(tree, &|node| node["kind"] == kind)
}

/// The operations that put a server on a screen, and the rows its chat holds.
pub struct Composed {
    pub batch: Vec<u8>,
    pub rows: Option<HeldRows>,
}

pub struct Composer<'a> {
    pub writer: Writer<'a>,
    pub tree: &'a Value,
    pub snapshot: &'a Snapshot,
    pub view: &'a View,
    touched: bool,
    rows: Option<HeldRows>,
}

impl<'a> Composer<'a> {
    pub fn writing(&self) -> Writing<'a> {
        Writing {
            snapshot: self.snapshot,
            me: self.view.me.as_ref().map(|me| &me.person),
            clock: Clock {
                now_ms: self.view.now_ms,
                zone: &self.view.zone,
            },
            starter: self.thread().map(|thread| thread.owner.as_str()),
            private: self.direct().is_some(),
            revealed: &self.view.revealed,
            polling: &self.view.polling,
            playing: self.view.playing.as_ref(),
            read_to: self.view.read_to.as_deref(),
        }
    }

    pub fn update(&mut self, node: Option<&Value>, props: &[(&str, Prop)]) {
        if let Some(id) = node.and_then(id_of) {
            self.writer.update(id, props);
            self.touched = true;
        }
    }

    pub fn fill(&mut self, list: &Value, kept: Vec<i32>, rows: &[Node]) {
        let count = kept.len() + rows.len();
        self.fill_part(list, kept, rows, 0, count);
    }

    /// Fills a list with some of its rows, the first of them being the given one of all.
    fn fill_part(
        &mut self,
        list: &Value,
        kept: Vec<i32>,
        rows: &[Node],
        first: usize,
        count: usize,
    ) {
        let Some(id) = id_of(list) else {
            return;
        };

        let mut shown = kept;

        for row in rows {
            shown.push(self.writer.create(row));
        }

        self.writer.children(id, &shown);

        if list["kind"] == "list" {
            let number = |number| i32::try_from(number).unwrap_or_default();
            self.writer.update(
                id,
                &[
                    ("count", number(count).into()),
                    ("first", number(first).into()),
                ],
            );
        }

        self.touched = true;
    }

    pub fn messages(&self) -> Vec<Message> {
        let mut messages = self.snapshot.chat(&self.view.channel).to_vec();

        for sent in &self.view.sent {
            if sent.channel != self.view.channel {
                continue;
            }

            let reply = messages
                .iter()
                .find(|message| Some(&message.id) == sent.reply.as_ref())
                .map(Message::quoted);

            messages.push(Message {
                id: sent.id.clone(),
                author: ME.to_owned(),
                content: sent.content.clone(),
                reply,
                ..Message::default()
            });
        }

        messages
    }

    fn myself(&mut self) {
        let Some(me) = &self.view.me else {
            return;
        };

        for (node, props) in myself::changes(self.tree, me) {
            self.update(Some(node), &props);
        }
    }

    fn badges(&mut self) {
        let tree = self.tree;
        let icon = self.snapshot.server.icon.clone();
        let shows_server = self.view.me.is_none();

        for image in of_kind(tree, "image") {
            let uri = prop(image, "uri");
            let earned = uri
                .strip_prefix(EARNED_BADGE)
                .and_then(|name| name.split('_').next());

            if let Some(name) = earned {
                let icon = format!("{BADGE_ICONS}{name}.png?v=2");
                self.update(Some(image), &[("uri", icon.into())]);
            } else if uri == myself::TAG_BADGE
                && shows_server
                && let Some(icon) = &icon
            {
                self.update(Some(image), &[("uri", icon.clone().into())]);
            }
        }
    }

    fn shown_person(&self) -> Option<&str> {
        self.view
            .person
            .as_deref()
            .or_else(|| self.pressed_author())
    }

    fn pressed_author(&self) -> Option<&str> {
        let pressed = self.view.pressed.as_ref()?;

        self.snapshot
            .messages
            .get(&self.view.channel)?
            .iter()
            .find(|message| message.id == *pressed)
            .map(|message| message.author.as_str())
    }

    fn someone(&mut self) {
        let tree = self.tree;
        let sheets = all(tree, &|node| node["kind"] == "sheet");
        let sheet = sheets
            .into_iter()
            .rfind(|sheet| named(sheet, "profile-scroll").is_some());

        let (Some(sheet), Some(author)) = (sheet, self.shown_person().map(str::to_owned)) else {
            return;
        };

        let clock = Clock {
            now_ms: self.view.now_ms,
            zone: &self.view.zone,
        };

        let person = self.writing().person(&author);
        let rewrite = profile::of(sheet, &author, &person, clock);

        for (node, props) in rewrite.props {
            self.update(Some(node), &props);
        }

        for (node, kept) in rewrite.kept {
            if let Some(id) = id_of(node) {
                let kept: Vec<i32> = kept.into_iter().filter_map(id_of).collect();
                self.writer.children(id, &kept);
                self.touched = true;
            }
        }
    }

    fn chat(&mut self) {
        let tree = self.tree;

        let Some(body) = named(tree, "chat-body") else {
            return;
        };

        let lists = of_kind(body, "list");

        let Some(list) = lists.first() else {
            return;
        };

        let writing = self.writing();
        let start = self
            .snapshot
            .channel(&self.view.channel)
            .filter(|channel| !self.snapshot.is_missing_older(&channel.id))
            .filter(|channel| {
                self.thread().is_some() || self.snapshot.complete.contains(&channel.id)
            })
            .map(|channel| {
                if let Some(thread) = self.thread() {
                    return thread_intro(thread, &writing);
                }

                if let Some(direct) = self.direct().filter(|direct| is_group(direct)) {
                    return group_beginning(direct, &writing);
                }

                self.direct()
                    .and_then(|direct| direct.people.first())
                    .map_or_else(|| intro(channel), |peer| beginning(&writing.contact(peer)))
            });
        let messages = self.messages();
        let post = self.thread().filter(|_| self.forum().is_some());
        let replying = self.view.replying.as_deref();
        let answered = messages
            .iter()
            .find(|message| Some(message.id.as_str()) == replying)
            .map(|message| writing.person(&message.author).name);

        let missing = if self.snapshot.is_missing_older(&self.view.channel) {
            loading::rows()
        } else {
            Vec::new()
        };

        let rows: Vec<Node> = missing
            .into_iter()
            .chain(start)
            .chain(rows(&messages, &writing, replying))
            .collect();

        let rows = match post {
            Some(post) => self.post_rows(post, &messages, replying),
            None => rows,
        };

        let chat = HeldRows::new(&rows, &self.view.in_view);
        let held = chat.held.clone();
        self.rows = Some(chat);
        let new_line = rows.iter().position(|row| key(row) == Some(NEW_LINE));
        let is_past_new = new_line.map_or(self.view.is_past_new, |line| {
            line < held.start || self.view.is_past_new
        });

        self.fill_part(
            list,
            Vec::new(),
            &rows[held.clone()],
            held.start,
            rows.len(),
        );
        self.ways_through(body, list, &messages, is_past_new);
        self.chat_header();
        self.input();
        self.suggestions();

        if self.view.editing {
            self.context_bar(&answer::editing());
        } else if let Some(name) = answered {
            self.context_bar(&answer::bar(&name, self.view.quiet_reply));
        }
    }

    fn ways_through(
        &mut self,
        body: &Value,
        list: &Value,
        messages: &[Message],
        is_past_new: bool,
    ) {
        let unseen = unread::unseen(messages, self.view.read_to.as_deref());
        let bar = is_past_new
            .then(|| unread::bar(unseen, self.writing().clock))
            .flatten();
        let has_list = |node: &Value| children(node).any(|child| child["id"] == list["id"]);

        if let Some(holder) = all(body, &has_list).first() {
            let kept = id_of(list).into_iter().collect();
            self.fill(holder, kept, &Vec::from_iter(bar));
        }

        let jump = self.view.is_away.then(unread::jump_to_present);
        self.replace(named(body, "floating-nav-slot"), &Vec::from_iter(jump));
    }

    fn suggestions(&mut self) {
        let Some(slot) = named(self.tree, "suggestions") else {
            return;
        };

        let (Some(id), Some(panel)) = (
            id_of(slot),
            suggest::panel(&self.view.suggested, self.snapshot),
        ) else {
            return;
        };

        let panel = self.writer.create(&panel);

        self.writer.children(id, &[panel]);
        self.update(Some(slot), &[("height", Prop::Unset)]);
    }

    fn search_pages(&mut self) {
        let tree = self.tree;

        let (Some(screen), Some(search), Some(channel)) = (
            named(tree, "search-screen"),
            &self.view.search,
            self.snapshot.channel(&self.view.channel),
        ) else {
            return;
        };

        let typed = !search.query.trim().is_empty();
        let shown = search::tabs(self.snapshot, &channel.id, &search.query);
        let picked = search.tab.min(shown.len().saturating_sub(1));
        let is_tab = |node: &Value| prop(node, "role") == "tab";
        let row = all(screen, &|node| children(node).any(is_tab))
            .last()
            .copied();
        let buttons = search::tab_row(&shown, picked, typed);
        self.replace(row, &buttons);

        let faded = all(screen, &|node| node["props"]["opacity"] == 0.0)
            .into_iter()
            .find(|node| !all(node, &is_tab).is_empty());
        self.update(faded, &[("opacity", 1.0.into())]);

        let people = self.everyone();
        let pages = search::pages(&self.writing(), channel, search, &people);
        let pager = named(screen, "search-pages");
        self.replace(pager.and_then(|pager| children(pager).next()), &pages);
        self.update(
            pager,
            &[(
                "page",
                Prop::Map(vec![
                    ("seq", i32::try_from(picked).unwrap_or_default().into()),
                    ("index", i32::try_from(picked).unwrap_or_default().into()),
                    ("animated", true.into()),
                ]),
            )],
        );
        let field = of_kind(screen, "input").first().copied();
        self.update(field, &[("value", search.query.clone().into())]);
    }

    fn preview(&mut self) {
        let tree = self.tree;

        let Some(jump) = named(tree, "search.preview.jump").and_then(id_of) else {
            return;
        };

        let holds_jump = |node: &Value| all(node, &|part| id_of(part) == Some(jump)).len() == 1;
        let pages = all(tree, &|node| {
            node["props"]["uikitPush"] == true && holds_jump(node)
        });

        let (Some(page), Some(channel)) = (
            pages.last().copied(),
            self.snapshot.channel(&self.view.channel),
        ) else {
            return;
        };

        let rows = rows(
            &self.messages(),
            &self.writing(),
            self.view.pressed.as_deref(),
        );

        if let Some(list) = of_kind(page, "list").first() {
            self.fill(list, Vec::new(), &rows);
        }

        self.update(
            of_kind(page, "image")
                .into_iter()
                .find(|image| prop(image, "uri").starts_with("res://ic_mana_text")),
            &[("uri", format!("res://{}", channel_icon(channel)).into())],
        );
        self.update(
            of_kind(page, "text")
                .into_iter()
                .find(|text| prop(text, "role") == "header"),
            &[
                ("text", channel.name.clone().into()),
                ("accessibilityLabel", channel.name.clone().into()),
            ],
        );
    }

    pub fn replace(&mut self, parent: Option<&Value>, shown: &[Node]) {
        let Some(id) = parent.and_then(id_of) else {
            return;
        };

        let shown: Vec<i32> = shown.iter().map(|node| self.writer.create(node)).collect();

        self.writer.children(id, &shown);
        self.touched = true;
    }

    pub fn everyone(&self) -> BTreeMap<String, Person> {
        let mut people = self.snapshot.people.clone();

        if let Some(me) = &self.view.me {
            people.insert(ME.to_owned(), me.person.clone());
        }

        people
    }

    fn context_bar(&mut self, bar: &[Node]) {
        let tree = self.tree;
        let holders = all(tree, &|node| {
            children(node).any(|child| prop(child, "accessibilityId") == "composer-controls-frame")
        });

        let Some((holder, id)) = holders.first().and_then(|node| Some((*node, id_of(node)?)))
        else {
            return;
        };

        let shown: Vec<i32> = bar
            .iter()
            .map(|part| self.writer.create(part))
            .chain(children(holder).filter_map(id_of))
            .collect();

        self.writer.children(id, &shown);
        self.touched = true;
    }

    fn chat_header(&mut self) {
        let tree = self.tree;

        let (Some(header), Some(channel)) = (
            named(tree, "dm.header"),
            self.snapshot.channel(&self.view.channel),
        ) else {
            return;
        };

        if let Some(direct) = self.direct() {
            self.direct_header(direct);
            return;
        }

        let texts = of_kind(header, "text");
        let images = of_kind(header, "image");

        self.update(
            Some(header),
            &[(
                "accessibilityLabel",
                format!("{}, Member List", channel.name).into(),
            )],
        );
        self.update(
            texts.first().copied(),
            &[
                ("text", channel.name.clone().into()),
                (
                    "accessibilityLabel",
                    format!("{} (channel)", channel.name).into(),
                ),
            ],
        );
        self.update(
            images.first().copied(),
            &[("uri", format!("res://{}", channel_icon(channel)).into())],
        );

        if let Some(parent) = channel
            .parent
            .as_deref()
            .filter(|_| self.thread().is_some())
            .and_then(|parent| self.snapshot.channel(parent))
        {
            self.update(
                texts.get(1).copied(),
                &[
                    ("text", parent.name.clone().into()),
                    (
                        "accessibilityLabel",
                        format!("parent channel {}", parent.name).into(),
                    ),
                ],
            );
            return;
        }

        self.update(
            texts.get(1).copied(),
            &[(
                "text",
                format!("{} Online", grouped(self.snapshot.server.online)).into(),
            )],
        );
    }

    fn input(&mut self) {
        let Some(channel) = self.snapshot.channel(&self.view.channel) else {
            return;
        };

        if !channel.writable {
            let card = self.guard(channel);
            self.replace_composer(card);
            return;
        }

        self.update(
            named(self.tree, "composer"),
            &[
                (
                    "placeholder",
                    if self.direct().is_some_and(is_group) {
                        format!("Message {}", channel.name).into()
                    } else if self.direct().is_some() {
                        format!("Message @{}", channel.name).into()
                    } else if self.thread().is_some() {
                        let lead = if self.forum().is_some() {
                            "Send a message in"
                        } else {
                            "Message"
                        };

                        format!("{lead} \"{}\"", channel.name).into()
                    } else {
                        format!("Message #{}", channel.name).into()
                    },
                ),
                (
                    "accessibilityLabel",
                    format!("Compose Message, Text Channel {}", channel.name).into(),
                ),
                ("markdownPreviewEnabled", true.into()),
            ],
        );

        if let Some(draft) = &self.view.draft {
            self.update(
                named(self.tree, "composer"),
                &[("value", draft.clone().into())],
            );
        }

        if self.view.drafting {
            self.send_button();
        }
    }

    fn guard(&self, channel: &Channel) -> Node {
        if channel.kind == "announcement" {
            return guard::follow();
        }

        let next = opening_channel(self.snapshot)
            .and_then(|id| self.snapshot.channel(id))
            .unwrap_or(channel);

        guard::done_reading(&next.id, &next.name)
    }

    fn replace_composer(&mut self, card: Node) {
        let floating = named(self.tree, "composer-floating");

        let Some(id) = floating.and_then(id_of) else {
            return;
        };

        let shown: Vec<i32> = guard::floating(card)
            .iter()
            .map(|part| self.writer.create(part))
            .collect();

        self.writer.children(id, &shown);
        self.update(floating, &[("padding", [0.0, 0.0, 0.0, 0.0].into())]);
    }

    fn send_button(&mut self) {
        let Some(button) = named(self.tree, VOICE_BUTTON) else {
            return;
        };

        self.update(
            Some(button),
            &[
                ("accessibilityId", SEND_BUTTON.into()),
                ("accessibilityLabel", "Send".into()),
                ("background", ink::BLURPLE.into()),
                ("width", SEND_SIZE.into()),
                ("height", SEND_SIZE.into()),
                ("radius", 8.0.into()),
                ("holdCancel", Prop::Unset),
                ("accessibilityDisabled", Prop::Unset),
                ("on", Prop::List(vec!["press".into()])),
            ],
        );
        self.update(
            of_kind(button, "image").first().copied(),
            &[
                ("uri", "res://ic_mana_send_message".into()),
                ("tint", ink::PRIMARY.into()),
            ],
        );
    }

    fn search_field(&mut self) {
        let tree = self.tree;

        let (Some(screen), Some(channel)) = (
            named(tree, "search-screen"),
            self.snapshot.channel(&self.view.channel),
        ) else {
            return;
        };

        let field = all(screen, &|node| {
            children(node).any(|child| child["kind"] == "input")
        })
        .first()
        .copied();
        let chip = field
            .and_then(|field| children(field).next())
            .filter(|chip| prop(chip, "role") == "button");
        let place = format!("in: {}", channel.name);

        self.update(
            chip,
            &[("accessibilityLabel", format!("{place}, remove").into())],
        );
        self.update(
            chip.and_then(|chip| children(chip).next()),
            &[("text", place.into())],
        );
    }

    fn member_sheet(&mut self) {
        if self.direct().is_some() {
            return;
        }

        let tree = self.tree;

        let (Some(sheet), Some(channel)) = (
            named(tree, "channel.details"),
            self.snapshot.channel(&self.view.channel),
        ) else {
            return;
        };

        if let Some(about) = named(sheet, "channel-details-information") {
            self.about_channel(about, channel);
        }

        self.details_pages(sheet);
    }

    fn about_channel(&mut self, about: &Value, channel: &Channel) {
        let texts = of_kind(about, "text");
        let body = children(about).next();

        self.update(
            of_kind(about, "image").first().copied(),
            &[("uri", format!("res://{}", channel_icon(channel)).into())],
        );
        self.update(
            texts.first().copied(),
            &[("text", channel.name.clone().into())],
        );
        self.update(
            texts.get(1).copied(),
            &[("text", member_list::kind(channel).into())],
        );

        let topic = channel.topic.as_deref().filter(|topic| !topic.is_empty());

        let (Some(topic), Some(body), Some(id)) = (topic, body, body.and_then(id_of)) else {
            return;
        };

        let line = self.writer.create(&member_list::topic(topic));
        let shown: Vec<i32> = children(body).filter_map(id_of).chain([line]).collect();

        self.writer.children(id, &shown);
        self.update(Some(about), &[("height", member_list::ABOUT_HEIGHT.into())]);
    }

    fn server_header(&mut self) {
        let tree = self.tree;
        let server = &self.snapshot.server;
        let members = members(server);

        for menu in all(tree, &|node| prop(node, "accessibilityId") == "guild.menu") {
            let texts = of_kind(menu, "text");

            self.update(
                Some(menu),
                &[(
                    "accessibilityLabel",
                    format!("{}, {members}, Community", server.name).into(),
                )],
            );
            self.update(
                texts.first().copied(),
                &[("text", server.name.clone().into())],
            );
            self.update(texts.get(1).copied(), &[("text", members.clone().into())]);
        }
    }

    fn channel_list(&mut self) {
        let tree = self.tree;

        let Some(list) = named(tree, "channel-list").filter(|_| !self.shows_favorites()) else {
            return;
        };

        let header = children(list)
            .find(|row| named(row, "guild.menu").is_some())
            .and_then(id_of);
        let divider = children(list)
            .find(|row| all(row, &|_| true).len() == 2 && of_kind(row, "text").is_empty())
            .filter(|_| self.snapshot.server.boost_tier.is_none())
            .and_then(id_of);
        let rows = channel_rows(self.snapshot, &self.view.channel, &self.view.collapsed);

        self.fill(list, header.into_iter().chain(divider).collect(), &rows);
    }

    fn rail(&mut self) {
        let tree = self.tree;
        let rails = all(tree, &|node| {
            node["kind"] == "list"
                && children(node).any(|row| {
                    matches!(
                        prop(row, "accessibilityId"),
                        "navigation.messages" | "navigation.add_server"
                    )
                })
        });

        let Some(rail) = rails.first() else {
            return;
        };

        let Some(id) = id_of(rail) else {
            return;
        };

        let elsewhere = children(rail).any(|row| {
            let leads_away = matches!(
                prop(row, "accessibilityId"),
                "navigation.messages" | "navigation.add_server"
            ) || prop(row, "accessibilityLabel") == "Favorites";

            leads_away && row["props"]["accessibilitySelected"] == true
        });
        let item = self
            .writer
            .create(&rail_item(&self.snapshot.server, !elsewhere));
        let mut shown = Vec::new();
        let mut placed = false;
        let is_scrolled =
            !children(rail).any(|row| prop(row, "accessibilityId") == "navigation.messages");

        if is_scrolled {
            shown.extend(rail_top().iter().map(|row| self.writer.create(row)));
        }

        for row in children(rail) {
            let is_divider = row["props"]["accessibilityLabel"].is_null();
            let name = prop(row, "accessibilityId");
            let kept = is_divider
                || name == "navigation.messages"
                || name == "navigation.add_server"
                || prop(row, "accessibilityLabel") == "Favorites";

            if !kept {
                continue;
            }

            if name == "navigation.add_server" && !placed {
                shown.push(item);
                placed = true;
            }

            shown.extend(id_of(row));
        }

        if !placed {
            shown.push(item);
            shown.push(self.writer.create(&add_server()));
        }

        self.writer.children(id, &shown);

        if is_scrolled {
            let count = i32::try_from(shown.len()).unwrap_or_default();
            self.writer
                .update(id, &[("count", count.into()), ("first", 0.into())]);
        }

        self.touched = true;

        for folders in all(tree, &|node| {
            node["props"]["listUnderlay"] == true && node["props"]["width"] == "fill"
        }) {
            self.fill(folders, Vec::new(), &[]);
        }
    }
}

pub fn opening_channel(snapshot: &Snapshot) -> Option<&str> {
    let readable = |id: &str| snapshot.messages.contains_key(id);
    let may_be_read = |id: &str| snapshot.loaded.is_some() || readable(id);

    snapshot
        .channels
        .iter()
        .find(|channel| channel.name == FALLBACK_CHANNEL && may_be_read(&channel.id))
        .or_else(|| {
            snapshot
                .channels
                .iter()
                .find(|channel| readable(&channel.id))
        })
        .map(|channel| channel.id.as_str())
}

pub fn link(snapshot: &Snapshot, view: &View, message: &Message, shown: &str) -> Option<Link> {
    Composer {
        writer: Writer::new(&[], FIRST_NODE),
        tree: &Value::Null,
        snapshot,
        view,
        touched: false,
        rows: None,
    }
    .writing()
    .link(message, shown)
}

pub fn compose(
    tree: &Value,
    names: &[Option<String>],
    snapshot: &Snapshot,
    view: &View,
) -> Option<Composed> {
    let mut composer = Composer {
        writer: Writer::new(names, FIRST_NODE),
        tree,
        snapshot,
        view,
        touched: false,
        rows: None,
    };

    if let Some(viewing) = &view.viewing {
        composer.viewer(viewing);

        return Some(Composed {
            batch: composer.writer.finish(),
            rows: None,
        });
    }

    composer.status();
    composer.account_sheet();
    composer.events_sheet();
    composer.invite_sheet();
    composer.bookmarks();
    composer.friend_request();
    composer.myself();
    composer.badges();
    composer.someone();
    composer.message_menu();
    composer.reactions_sheet();
    composer.chat();
    composer.forum_page();
    composer.messages_list();
    composer.new_message();
    composer.new_group();
    composer.friend_faces();
    composer.inbox();
    composer.direct_details();
    composer.thread_details();
    composer.search_field();
    composer.search_pages();
    composer.preview();
    composer.member_sheet();
    composer.forward_sheet();
    composer.thread_form();
    composer.bot_form();
    composer.picker();
    composer.channel_menu();
    composer.server_header();
    composer.server_pages();
    composer.channel_list();
    composer.rail();
    composer.add_server_page();
    composer.recorded_pages();
    composer.call_page();
    composer.call_overlay();

    let touched = composer.touched;
    let rows = composer.rows;
    let batch = composer.writer.finish();

    touched.then_some(Composed { batch, rows })
}
