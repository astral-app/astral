use crate::compose::{Composer, all, children, id_of, of_kind, prop};
use crate::ink;
use crate::message::{avatar_uri, picture};
use crate::node::{Node, Prop, node};
use crate::server::{SERVER_ID, channel_icon, grouped};
use crate::snapshot::{Channel, Managing, Person, Role};
use crate::text::label;
use serde_json::Value;

const SHEET: &str = "guild-settings-icon-preload";
const PLACEHOLDER: &str = "/screens/placeholder.svg";
const SETUP: &str = "Resume your server setup";
const OWN_PROFILE: &str = "Edit Per-server Profile";
const PERMISSION: &str = "perm";
const MAX_DESCRIPTION: usize = 300;
const MAX_TOPIC: usize = 1024;
const UNCOLOURED: u32 = 0xff99_aab5;

const CREATE_INVITE: u64 = 1;
const KICK: u64 = 1 << 1;
const BAN: u64 = 1 << 2;
const MANAGE_CHANNELS: u64 = 1 << 4;
const MANAGE_GUILD: u64 = 1 << 5;
const VIEW_AUDIT_LOG: u64 = 1 << 7;
const VIEW_INSIGHTS: u64 = 1 << 19;
const MANAGE_ROLES: u64 = 1 << 28;
const MANAGE_WEBHOOKS: u64 = 1 << 29;
const MANAGE_EXPRESSIONS: u64 = 1 << 30;
const MANAGE_EVENTS: u64 = 1 << 33;
const CREATE_EVENTS: u64 = 1 << 44;

const ANY_SETTINGS: u64 = MANAGE_CHANNELS
    | MANAGE_GUILD
    | VIEW_AUDIT_LOG
    | VIEW_INSIGHTS
    | MANAGE_ROLES
    | MANAGE_WEBHOOKS
    | MANAGE_EXPRESSIONS
    | BAN
    | KICK;

const NEEDS: [(&str, u64); 25] = [
    ("Create Channel", MANAGE_CHANNELS),
    ("Create Category", MANAGE_CHANNELS),
    ("Create Event", CREATE_EVENTS | MANAGE_EVENTS),
    ("Report Raid", MANAGE_GUILD | KICK | BAN),
    ("Security Actions", MANAGE_GUILD),
    ("tab-invite", CREATE_INVITE),
    ("tab-settings", ANY_SETTINGS),
    ("Overview", MANAGE_GUILD),
    ("Channels", MANAGE_CHANNELS),
    ("Integrations", MANAGE_GUILD | MANAGE_WEBHOOKS),
    ("Server Tag", MANAGE_GUILD),
    ("Server Template", MANAGE_GUILD),
    ("Emoji", MANAGE_EXPRESSIONS),
    ("Stickers", MANAGE_EXPRESSIONS),
    ("Members", MANAGE_GUILD | MANAGE_ROLES | KICK | BAN),
    ("Roles", MANAGE_ROLES),
    ("Invites", MANAGE_GUILD),
    ("Moderation", MANAGE_GUILD),
    ("AutoMod", MANAGE_GUILD),
    ("Audit Log", VIEW_AUDIT_LOG),
    ("Bans", BAN),
    ("Security", MANAGE_GUILD),
    ("Community Settings", MANAGE_GUILD),
    ("Server Insights", VIEW_INSIGHTS),
    ("role-tab-links", MANAGE_ROLES),
];

const DESCRIPTIONS: [(&str, &str); 6] = [
    (
        "Use External Emoji",
        "Allows members to use emoji from other servers, if they’re a Discord Nitro member.",
    ),
    (
        "Use External Stickers",
        "Allows members to use stickers from other servers, if they’re a Discord Nitro member.",
    ),
    (
        "Mention @everyone, @here, and All Roles",
        "Allows members to use @everyone (everyone in the server) or @here (only online members in that channel). They can also @mention all roles, even if the role’s “Allow anyone to mention this role” permission is disabled.",
    ),
    (
        "Speak",
        "Allows members to talk in voice channels. If this permission is disabled, members are default muted until somebody with the “Mute Members” permission un-mutes them.",
    ),
    (
        "Deafen Members",
        "Allows members to deafen other members in voice channels, which means they won’t be able to speak or hear others.",
    ),
    (
        "Use Soundboard",
        "Allows members to send sounds from server soundboard. ",
    ),
];

const FILTERS_ABOUT: &str = "Choose if server members can share image-based media detected by Discord’s sensitive content filters. This setting will apply to channels that are not age-restricted. ";
const DESCRIPTION_ABOUT: &str = "Describe your community. This description will be displayed in external embeds of this server’s invite link.";

fn last<'a>(tree: &'a Value, id: &str) -> Option<&'a Value> {
    tree["children"]
        .as_array()
        .into_iter()
        .flatten()
        .rev()
        .find_map(|child| last(child, id))
        .or_else(|| (prop(tree, "accessibilityId") == id).then_some(tree))
}

fn holding<'a>(tree: &'a Value, child: &Value) -> Option<&'a Value> {
    all(tree, &|node| {
        children(node).any(|held| held["id"] == child["id"])
    })
    .first()
    .copied()
}

fn is_separator(node: &Value) -> bool {
    node["props"]["height"] == 1 || node["props"]["height"] == 1.0
}

fn members(count: usize) -> String {
    if count == 1 {
        "1 Member".to_owned()
    } else {
        format!("{} Members", grouped(count as u64))
    }
}

fn arrow() -> Node {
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

struct Place {
    first: bool,
    last: bool,
}

fn row(id: String, spoken: String, place: &Place, lead: Node, words: Node) -> Node {
    let top = if place.first { 12.0 } else { 0.0 };
    let bottom = if place.last { 12.0 } else { 0.0 };

    let rounded = |node: Node| {
        node.set("radiusTopLeft", top)
            .set("radiusTopRight", top)
            .set("radiusBottomLeft", bottom)
            .set("radiusBottomRight", bottom)
    };

    let pressed = rounded(node("view").set("direction", "column").set("width", "fill"))
        .set("background", ink::TILE_FAINT)
        .set("pressFeedback", "none")
        .set("align", "stretch")
        .set("accessibilityLabel", spoken)
        .set("accessibilityId", id)
        .set("role", "button")
        .set("pressDelay", 130)
        .with(
            node("view")
                .set("direction", "row")
                .set("padding", [12.0, 12.0, 12.0, 12.0])
                .set("width", "fill")
                .set("minHeight", 56.0)
                .set("align", "center")
                .with(
                    node("view")
                        .set("direction", "row")
                        .set("margin", [0.0, 0.0, 12.0, 0.0])
                        .set("minWidth", 32.0)
                        .set("align", "center")
                        .set("justify", "center")
                        .with(lead),
                )
                .with(words.set("flex", 1.0))
                .with(arrow()),
        );

    node("view")
        .set("padding", [12.0, 0.0, 12.0, 0.0])
        .set("width", "fill")
        .set("align", "stretch")
        .with(
            rounded(node("view").set("direction", "column").set("width", "fill"))
                .set("align", "stretch")
                .with(pressed)
                .maybe((!place.last).then(line)),
        )
}

fn places(count: usize) -> impl Iterator<Item = Place> {
    (0..count).map(move |at| Place {
        first: at == 0,
        last: at + 1 == count,
    })
}

fn role_row(id: &str, role: &Role, locked: bool, place: &Place) -> Node {
    let count = members(role.holders);
    let face = node("view")
        .set("direction", "row")
        .set("width", 32.0)
        .set("height", 32.0)
        .set("align", "center")
        .set("justify", "center")
        .set(
            "background",
            ink::of(role.color.as_deref()).unwrap_or(UNCOLOURED),
        )
        .set("radius", 9999.0)
        .with(picture("res://ic_mana_shield_user", 24.0, 24.0, 0.0).set("tint", ink::WHITE));
    let title = node("view")
        .set("direction", "row")
        .set("gap", 4.0)
        .set("align", "center")
        .with(label(role.name.clone(), 16.0, 600, 21.0, ink::PRIMARY))
        .maybe(
            locked.then(|| picture("res://ic_mana_lock", 10.0, 10.0, 0.0).set("tint", ink::SUBTLE)),
        );
    let words = node("view")
        .set("direction", "column")
        .set("align", "stretch")
        .with(title)
        .with(label(count.clone(), 12.0, 500, 16.0, ink::SUBTLE));

    row(
        format!("role-{id}"),
        format!("{}, {count}", role.name),
        place,
        face,
        words,
    )
}

fn member_row(id: &str, person: &Person, place: &Place) -> Node {
    let held = |text: Node| {
        node("view")
            .set("direction", "row")
            .set("align", "center")
            .with(text)
    };

    let words = node("view")
        .set("direction", "column")
        .set("align", "stretch")
        .with(
            node("view")
                .set("direction", "column")
                .set("align", "start")
                .with(held(label(
                    person.name.clone(),
                    16.0,
                    600,
                    20.0,
                    ink::PRIMARY,
                )))
                .with(held(label(
                    person.username.clone(),
                    12.0,
                    600,
                    20.0,
                    ink::SUBTLE,
                ))),
        );

    row(
        format!("member-{id}"),
        format!("{}, {}", person.name, person.username),
        place,
        picture(avatar_uri(person), 30.0, 30.0, 9999.0),
        words,
    )
}

fn channel_row(channel: &Channel) -> Node {
    node("view")
        .set("direction", "row")
        .set("padding", [16.0, 12.0, 16.0, 12.0])
        .set("margin", [0.0, -0.3333, 0.0, 0.0])
        .set("width", "fill")
        .set("align", "center")
        .set("pressFeedback", "none")
        .set("role", "button")
        .set("accessibilityLabel", channel.name.clone())
        .set("key", format!("server-channel:{}", channel.id))
        .on(&["press"])
        .with(
            node("view")
                .set("direction", "row")
                .set("margin", [0.0, 0.0, 16.0, 0.0])
                .set("align", "stretch")
                .with(
                    picture(&format!("res://{}", channel_icon(channel)), 18.0, 18.0, 0.0)
                        .set("tint", ink::SUBTLE),
                ),
        )
        .with(
            node("view")
                .set("minWidth", 0.0)
                .set("flex", 1.0)
                .set("align", "stretch")
                .with(
                    label(channel.name.clone(), 16.0, 600, 20.0, ink::PRIMARY)
                        .set("maxLines", Prop::Unset),
                ),
        )
}

fn category_row(category: &Channel) -> Node {
    node("view")
        .set("padding", [16.0, 36.0, 16.0, 8.0])
        .set("width", "fill")
        .set("align", "stretch")
        .set("role", "button")
        .set("accessibilityLabel", category.name.clone())
        .on(&["accessibilityAction"])
        .with(
            node("view")
                .set("direction", "row")
                .set("width", "fill")
                .set("align", "center")
                .with(
                    label(category.name.to_uppercase(), 12.0, 800, 16.0, ink::SUBTLE)
                        .set("letterSpacing", 0.016_666_7)
                        .set("flex", 1.0),
                )
                .with(
                    label("Edit".to_owned(), 14.0, 600, 18.0, ink::SUBTLE)
                        .set("role", "button")
                        .set("accessibilityLabel", "Edit")
                        .set("accessibilityId", "Edit")
                        .on(&["press"]),
                ),
        )
}

fn saving(height: f64) -> Node {
    node("view")
        .set("direction", "row")
        .set("margin", [0.0, 0.0, 10.0, 0.0])
        .set("height", height)
        .set("minWidth", 44.0)
        .set("align", "center")
        .set("justify", "center")
        .with(
            node("view")
                .set("direction", "row")
                .set("padding", [8.0, 4.0, 8.0, 4.0])
                .set("align", "center")
                .set("justify", "center")
                .set("radius", 12.0)
                .set("clip", true)
                .set("pressFeedback", "none")
                .set("role", "button")
                .set("accessibilityLabel", "Save")
                .set("accessibilityId", "Save")
                .on(&["press"])
                .with(label("Save".to_owned(), 16.0, 600, 20.0, ink::FOLLOWED)),
        )
}

pub fn cooldown_words(seconds: u64) -> String {
    let (count, unit) = match seconds {
        0 => return "Slowmode is off.".to_owned(),
        1..60 => (seconds, "second"),
        60..3600 => (seconds / 60, "minute"),
        _ => (seconds / 3600, "hour"),
    };

    if count == 1 {
        format!("1 {unit}")
    } else {
        format!("{count} {unit}s")
    }
}

impl<'a> Composer<'a> {
    fn managing(&self) -> &'a Managing {
        &self.view.managing
    }

    fn may(&self, name: &str) -> bool {
        NEEDS
            .iter()
            .find(|(row, _)| *row == name)
            .is_none_or(|(_, needed)| self.snapshot.server.allowed & needed != 0)
    }

    fn drop_node(&mut self, gone: &Value) {
        if let Some(parent) = holding(self.tree, gone) {
            let kept = children(parent)
                .filter(|child| child["id"] != gone["id"])
                .filter_map(id_of)
                .collect();
            self.fill(parent, kept, &[]);
        }
    }

    fn allowed_rows(&mut self, page: &Value) {
        let cards = all(page, &|node| {
            node["props"]["clip"] == true
                && node["props"]["radius"] == 12
                && children(node).any(is_separator)
        });

        for card in cards {
            let rows: Vec<&Value> = children(card).filter(|row| !is_separator(row)).collect();
            let shown: Vec<&Value> = rows
                .iter()
                .copied()
                .filter(|row| self.may(prop(row, "accessibilityId")))
                .collect();

            if shown.len() == rows.len() {
                continue;
            }

            if shown.is_empty() {
                let section = holding(page, card).filter(|section| {
                    children(section).next().is_some_and(|first| {
                        first["kind"] == "text" && prop(first, "role") == "header"
                    })
                });
                self.drop_node(section.unwrap_or(card));
                continue;
            }

            let lines: Vec<i32> = children(card)
                .filter(|row| is_separator(row))
                .filter_map(id_of)
                .collect();
            let mut kept = Vec::new();

            for (at, row) in shown.iter().enumerate() {
                if at > 0 {
                    kept.extend(lines.get(at - 1));
                }

                kept.extend(id_of(row));
            }

            let round = |on: bool| Prop::from(if on { 12.0 } else { 0.0 });

            for (at, row) in shown.iter().enumerate() {
                let (first, last) = (at == 0, at + 1 == shown.len());
                self.update(
                    Some(row),
                    &[
                        ("radiusTopLeft", round(first)),
                        ("radiusTopRight", round(first)),
                        ("radiusBottomLeft", round(last)),
                        ("radiusBottomRight", round(last)),
                    ],
                );
            }

            self.fill(card, kept, &[]);
        }
    }

    fn server_icons(&mut self, page: &Value) {
        let Some(icon) = self.snapshot.server.icon.clone() else {
            return;
        };

        for image in of_kind(page, "image") {
            if prop(image, "uri") == PLACEHOLDER {
                self.update(Some(image), &[("uri", icon.clone().into())]);
            }
        }
    }

    pub fn server_pages(&mut self) {
        if self.view.managing.values.is_null() {
            return;
        }

        self.server_sheet();
        self.settings_home();
        self.overview_page();
        self.channels_page();
        self.channel_page();
        self.roles_page();
        self.role_page();
        self.permissions_page();
        self.members_page();
        self.role_members();
        self.moderation_page();
    }

    fn server_sheet(&mut self) {
        let sheets = all(self.tree, &|node| {
            node["kind"] == "sheet" && last(node, SHEET).is_some()
        });

        let Some(sheet) = sheets.last().copied() else {
            return;
        };

        let server = &self.snapshot.server;
        let texts = of_kind(sheet, "text");
        self.server_icons(sheet);

        if let Some(at) = texts.iter().position(|text| prop(text, "role") == "header") {
            self.update(
                texts.get(at).copied(),
                &[("text", server.name.clone().into())],
            );

            match (&server.about, texts.get(at + 1).copied()) {
                (Some(about), text) => self.update(text, &[("text", about.clone().into())]),
                (None, Some(text)) => self.drop_node(text),
                (None, None) => {}
            }
        }

        for (ending, count) in [(" Online", server.online), (" Members", server.members)] {
            let text = texts
                .iter()
                .find(|text| prop(text, "text").ends_with(ending))
                .copied();
            self.update(
                text,
                &[("text", format!("{}{ending}", grouped(count)).into())],
            );
        }

        let buttons = all(sheet, &|node| prop(node, "role") == "button");

        let holds = |node: &Value, words: &str| {
            of_kind(node, "text")
                .iter()
                .any(|text| prop(text, "text") == words)
        };

        if let Some(setup) = buttons.iter().find(|button| holds(button, SETUP)) {
            self.drop_node(setup);
        }

        if !server.community
            && let Some(pill) = buttons
                .iter()
                .find(|button| holds(button, "Community Server"))
        {
            self.drop_node(pill);
        }

        if let Some(profile) = buttons.iter().find(|button| holds(button, OWN_PROFILE)) {
            let me = self.writing().person(crate::ME);
            self.update(
                Some(profile),
                &[(
                    "accessibilityLabel",
                    format!("{OWN_PROFILE}, {}", me.name).into(),
                )],
            );
            self.update(
                of_kind(profile, "text").get(1).copied(),
                &[("text", me.name.clone().into())],
            );
            self.update(
                of_kind(profile, "image").first().copied(),
                &[("uri", avatar_uri(&me).to_owned().into())],
            );
        }

        for tab in ["tab-invite", "tab-settings"] {
            if !self.may(tab)
                && let Some(tab) = last(sheet, tab)
            {
                self.drop_node(tab);
            }
        }

        self.allowed_rows(sheet);
    }

    fn settings_home(&mut self) {
        let pages = all(self.tree, &|node| {
            node["kind"] == "scroll"
                && last(node, "Audit Log").is_some()
                && last(node, "Overview").is_some()
        });

        let Some(page) = pages.last().copied() else {
            return;
        };

        self.server_icons(page);
        let name = of_kind(page, "text").first().copied();
        self.update(name, &[("text", self.snapshot.server.name.clone().into())]);
        self.allowed_rows(page);
    }

    pub fn page_body(&self, title: &str) -> Option<&'a Value> {
        let tree = self.tree;
        last(tree, title)?;

        all(tree, &|node| {
            let held: Vec<&Value> = children(node).collect();

            held.len() >= 2
                && last(held[0], title).is_some()
                && held.iter().skip(1).any(|body| {
                    !of_kind(body, "scroll").is_empty() || !of_kind(body, "list").is_empty()
                })
        })
        .last()
        .copied()
    }

    fn offer_saving(&mut self, title: &str) {
        if !self.managing().changed {
            return;
        }

        let rows = all(self.tree, &|node| {
            let held: Vec<&Value> = children(node).collect();

            held.len() == 3 && last(held[1], title).is_some()
        });

        if let Some(right) = rows.last().and_then(|row| children(row).nth(2)) {
            self.replace(Some(right), &[saving(58.0)]);
        }
    }

    fn value(&self, name: &str) -> &'a str {
        self.managing().values[name].as_str().unwrap_or_default()
    }

    fn field(&mut self, page: &Value, label: &str, name: &str, most: Option<usize>) {
        let text = self.value(name).to_owned();
        let left = most.map(|most| most.saturating_sub(text.chars().count()));
        let input = of_kind(page, "input")
            .into_iter()
            .find(|input| prop(input, "accessibilityLabel") == label)
            .or_else(|| {
                of_kind(page, "input")
                    .into_iter()
                    .find(|input| prop(input, "accessibilityLabel").is_empty())
            });
        self.update(input, &[("value", text.into())]);

        if let Some(left) = left {
            let counter = of_kind(page, "text").into_iter().find(|text| {
                prop(text, "accessibilityLabel").starts_with(&format!("{label}, character count"))
            });
            self.update(counter, &[("text", left.to_string().into())]);
        }
    }

    fn overview_page(&mut self) {
        let Some(page) = self.page_body("overview-title") else {
            return;
        };

        self.field(page, "Server Name", "name", None);
        self.field(
            page,
            "Server Description",
            "description",
            Some(MAX_DESCRIPTION),
        );
        let texts = of_kind(page, "text");
        self.update(texts.last().copied(), &[("text", DESCRIPTION_ABOUT.into())]);
        let welcome = self
            .snapshot
            .channel(self.value("system_channel_id"))
            .map_or_else(
                || "No System Messages".to_owned(),
                |channel| channel.name.clone(),
            );
        let row = last(page, "Channel");
        self.update(
            row,
            &[("accessibilityLabel", format!("Channel, {welcome}").into())],
        );
        self.update(
            row.and_then(|row| of_kind(row, "text").get(1).copied()),
            &[("text", welcome.into())],
        );
        let only =
            last(page, "Only @mentions").and_then(|row| of_kind(row, "text").first().copied());
        self.update(
            only,
            &[(
                "spans",
                Prop::List(vec![
                    Prop::Map(vec![("text", "Only ".into())]),
                    Prop::Map(vec![("text", "@mentions".into()), ("weight", 600.into())]),
                ]),
            )],
        );
        self.offer_saving("overview-title");
    }

    fn channels_page(&mut self) {
        let Some(page) = self.page_body("guild-channels-title") else {
            return;
        };

        let Some(column) = of_kind(page, "scroll")
            .first()
            .and_then(|scroll| children(scroll).next())
            .and_then(|column| children(column).next())
        else {
            return;
        };

        let spacer = children(column).next().and_then(id_of);
        let rows: Vec<Node> = self
            .snapshot
            .channels
            .iter()
            .map(|channel| {
                if channel.kind == "category" {
                    category_row(channel)
                } else {
                    channel_row(channel)
                }
            })
            .collect();
        self.fill(column, spacer.into_iter().collect(), &rows);
    }

    fn channel_page(&mut self) {
        let sheets = all(self.tree, &|node| {
            prop(node, "accessibilityId").starts_with("settings-channel-")
        });

        let Some(title) = sheets.last().copied() else {
            return;
        };

        let pages = all(self.tree, &|node| {
            last(node, prop(title, "accessibilityId")).is_some()
                && last(node, "channel-announcement-row").is_some()
        });

        let Some(page) = pages.last().copied() else {
            return;
        };

        let managing = self.managing();
        self.update(
            Some(title),
            &[(
                "accessibilityId",
                format!("settings-channel-{}-title", managing.channel).into(),
            )],
        );
        self.field(page, "Channel Name", "name", None);
        self.field(page, "Channel Topic", "topic", Some(MAX_TOPIC));
        let category = self
            .snapshot
            .channel(self.value("parent_id"))
            .map_or_else(|| "Uncategorized".to_owned(), |parent| parent.name.clone());
        let row = last(page, "Category");
        self.update(
            row,
            &[("accessibilityLabel", format!("Category, {category}").into())],
        );
        self.update(
            row.and_then(|row| of_kind(row, "text").get(1).copied()),
            &[("text", category.into())],
        );
        let cooldown = managing.values["rate_limit_per_user"]
            .as_u64()
            .unwrap_or_default();
        let words = of_kind(page, "text")
            .into_iter()
            .find(|text| prop(text, "text") == cooldown_words(0));
        self.update(words, &[("text", cooldown_words(cooldown).into())]);
        let step = COOLDOWNS
            .iter()
            .position(|known| *known >= cooldown)
            .unwrap_or_default();
        self.update(
            of_kind(page, "slider").first().copied(),
            &[("value", (step as f64).into())],
        );

        if managing.changed {
            self.update(
                last(page, "Save"),
                &[
                    ("opacity", 1.0.into()),
                    ("pointerEvents", "auto".into()),
                    ("accessibilityDisabled", false.into()),
                ],
            );
        }
    }

    fn matches(&self, name: &str) -> bool {
        name.to_lowercase()
            .contains(&self.managing().query.to_lowercase())
    }

    fn roles_page(&mut self) {
        let Some(page) = self.page_body("roles-title") else {
            return;
        };

        let lists = of_kind(page, "list");

        let Some(list) = lists.first().copied() else {
            return;
        };

        let mut roles: Vec<(&String, &Role)> = self
            .snapshot
            .roles
            .iter()
            .filter(|(id, _)| id.as_str() != SERVER_ID)
            .collect();
        roles.sort_by_key(|(id, role)| (std::cmp::Reverse(role.position), id.as_str()));
        let total = roles.len();
        roles.retain(|(_, role)| self.matches(&role.name));
        let highest = self.snapshot.server.rank;
        let heading = children(list).nth(2);
        self.update(
            heading.and_then(|heading| of_kind(heading, "text").first().copied()),
            &[("text", format!("Roles – {total}").into())],
        );
        let rows: Vec<Node> = roles
            .iter()
            .zip(places(roles.len()))
            .map(|((id, role), place)| role_row(id, role, role.position >= highest, &place))
            .collect();
        let kept = children(list).take(3).filter_map(id_of).collect();
        self.fill(list, kept, &rows);
    }

    fn role_page(&mut self) {
        let titles = all(self.tree, &|node| {
            prop(node, "accessibilityId") == "role-edit-title"
        });
        let name = self.value("name").to_owned();

        for title in titles {
            self.update(Some(title), &[("text", name.clone().into())]);
        }

        let pages = all(self.tree, &|node| {
            node["kind"] == "scroll" && last(node, "guild.role.name").is_some()
        });

        let Some(page) = pages.last().copied() else {
            return;
        };

        self.field(page, "Role name", "name", None);
        let color = self.managing().values["color"].as_u64().unwrap_or_default();

        let shown = if color == 0 {
            "#99aab5".to_owned()
        } else {
            format!("#{color:06x}")
        };

        let row = last(page, "role-color");
        self.update(
            row,
            &[("accessibilityLabel", format!("Role Color, {shown}").into())],
        );
        self.update(
            row.and_then(|row| of_kind(row, "text").get(1).copied()),
            &[("text", shown.clone().into())],
        );
        let swatch = row.and_then(|row| {
            all(row, &|node| node["props"]["radius"] == 3)
                .first()
                .copied()
        });
        self.update(
            swatch,
            &[(
                "background",
                ink::of(Some(&shown)).unwrap_or(UNCOLOURED).into(),
            )],
        );
        self.update(
            last(page, "role-mentionable"),
            &[(
                "accessibilityLabel",
                "Allow anyone to @mention this role, ".into(),
            )],
        );

        if self.managing().values["managed"] != true {
            let notices = all(page, &|node| {
                node["props"]["margin"] == serde_json::json!([16, 8, 16, 8])
            });

            if let Some(notice) = notices.first() {
                self.drop_node(notice);
            }
        }

        if last(self.tree, PERMISSION).is_none() {
            self.offer_saving("role-edit-title");
        }
    }

    fn permissions_page(&mut self) {
        let rows = all(self.tree, &|node| {
            prop(node, "accessibilityId") == PERMISSION
        });

        for row in &rows {
            let texts = of_kind(row, "text");
            let title = texts
                .first()
                .map(|text| prop(text, "text"))
                .unwrap_or_default();

            let Some((_, about)) = DESCRIPTIONS.iter().find(|(known, _)| *known == title) else {
                continue;
            };

            self.update(
                Some(row),
                &[(
                    "accessibilityLabel",
                    format!("{title}, {}", about.trim_end()).into(),
                )],
            );

            let Some(text) = texts.get(1).copied() else {
                continue;
            };

            if let Some(spans) = text["props"]["spans"].as_array() {
                let more = spans.last().cloned().unwrap_or_default();
                self.update(
                    Some(text),
                    &[(
                        "spans",
                        Prop::List(vec![
                            Prop::Map(vec![("text", (*about).into())]),
                            Prop::Map(vec![
                                ("text", prop_text(&more).into()),
                                ("weight", 500.into()),
                                ("color", ink::LINK.into()),
                                ("link", "0".into()),
                            ]),
                        ]),
                    )],
                );
            } else {
                self.update(Some(text), &[("text", about.trim_end().into())]);
            }
        }

        if !rows.is_empty() {
            self.offer_saving("role-edit-title");
        }
    }

    fn members_page(&mut self) {
        let Some(page) = self.page_body("members-title") else {
            return;
        };

        let lists = of_kind(page, "list");

        let Some(list) = lists.first().copied() else {
            return;
        };

        let mut people: Vec<(&String, &Person)> = self
            .snapshot
            .people
            .iter()
            .filter(|(_, person)| self.matches(&person.name) || self.matches(&person.username))
            .collect();
        people.sort_by_key(|(_, person)| person.name.to_lowercase());
        let rows: Vec<Node> = people
            .iter()
            .zip(places(people.len()))
            .map(|((id, person), place)| member_row(id, person, &place))
            .collect();
        self.fill(list, Vec::new(), &rows);
    }

    fn role_members(&mut self) {
        let is_row = |node: &Value| prop(node, "accessibilityId").starts_with("member-");
        let is_back = |node: &Value| prop(node, "accessibilityLabel") == "Roles, back";

        if !all(self.tree, &is_back)
            .iter()
            .any(|_| last(self.tree, "role-edit-title").is_some())
        {
            return;
        }

        let Some(list) = all(self.tree, &|node| children(node).any(is_row))
            .last()
            .copied()
        else {
            return;
        };

        let role = &self.view.managing.role;
        let mut people: Vec<(&String, &Person)> = self
            .snapshot
            .people
            .iter()
            .filter(|(_, person)| person.roles.contains(role))
            .filter(|(_, person)| self.matches(&person.name) || self.matches(&person.username))
            .collect();
        people.sort_by_key(|(_, person)| person.name.to_lowercase());
        let rows: Vec<Node> = people
            .iter()
            .zip(places(people.len()))
            .map(|((id, person), place)| member_row(id, person, &place))
            .collect();
        self.fill(list, Vec::new(), &rows);
    }

    fn moderation_page(&mut self) {
        let Some(page) = self.page_body("guild-moderation-title") else {
            return;
        };

        let about = of_kind(page, "text").into_iter().find(|text| {
            text["props"]["spans"]
                .as_array()
                .is_some_and(|spans| spans.iter().any(|span| span["text"] == "Learn more"))
        });
        self.update(
            about,
            &[(
                "spans",
                Prop::List(vec![
                    Prop::Map(vec![("text", FILTERS_ABOUT.into())]),
                    Prop::Map(vec![
                        ("text", "Learn more".into()),
                        ("weight", 500.into()),
                        ("color", ink::LINK.into()),
                        ("link", "0".into()),
                    ]),
                ]),
            )],
        );
        self.offer_saving("guild-moderation-title");
    }
}

fn prop_text(span: &Value) -> String {
    span["text"].as_str().unwrap_or_default().to_owned()
}

pub const COOLDOWNS: [u64; 14] = [
    0, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 21600,
];
