use crate::clock::{Clock, sent_at};
use crate::ink;
use crate::myself;
use crate::node::Prop;
use crate::snapshot::{Person, Profile};
use serde_json::Value;

const STATUS: &str = "Edit custom status";
const PRESENCE: &str = "res://rn_status_";
const BADGES: &str = "Badge Directory";
const BANNER: &str = "profile-banner-color";
const PAGES: &str = "profile-tab-pages";
const PAGE_HEIGHT: f64 = 300.0;
const MEMBER_SINCE: &str = "Member Since";
const JOINED_DISCORD: &str = "Joined Discord";

const BUTTONS: [(&str, &str, &str); 2] = [
    ("Edit Main Profile", "Message", "res://ic_mana_chat"),
    (
        "Edit Per-server Profile",
        "Call",
        "res://ic_mana_phone_call",
    ),
];

#[derive(Default)]
pub struct Rewrite<'a> {
    pub props: Vec<(&'a Value, Vec<(&'static str, Prop)>)>,
    pub kept: Vec<(&'a Value, Vec<&'a Value>)>,
}

fn text<'a>(node: &'a Value, name: &str) -> &'a str {
    node["props"][name].as_str().unwrap_or_default()
}

fn children(node: &Value) -> &[Value] {
    node["children"].as_array().map_or(&[], Vec::as_slice)
}

fn find<'a>(node: &'a Value, wanted: &dyn Fn(&Value) -> bool) -> Option<&'a Value> {
    if wanted(node) {
        return Some(node);
    }

    children(node).iter().find_map(|child| find(child, wanted))
}

fn labelled(node: &Value, label: &str) -> bool {
    text(node, "accessibilityLabel").starts_with(label)
}

fn holds(node: &Value, label: &str) -> bool {
    find(node, &|held| labelled(held, label)).is_some()
}

fn parent_of<'a>(tree: &'a Value, wanted: &dyn Fn(&Value) -> bool) -> Option<&'a Value> {
    find(tree, &|node| children(node).iter().any(wanted))
}

fn solid(color: u32) -> Prop {
    Prop::Map(vec![
        ("angle", 180.0.into()),
        ("colors", Prop::List(vec![Prop::Color(color); 2])),
        ("positions", Prop::List(vec![0.0.into(), 1.0.into()])),
    ])
}

impl<'a> Rewrite<'a> {
    fn set(&mut self, node: Option<&'a Value>, props: Vec<(&'static str, Prop)>) {
        if let Some(node) = node {
            self.props.push((node, props));
        }
    }

    fn keep(&mut self, node: Option<&'a Value>, wanted: &dyn Fn(&Value) -> bool) {
        if let Some(node) = node {
            let kept = children(node).iter().filter(|child| wanted(child));
            self.kept.push((node, kept.collect()));
        }
    }

    fn header(&mut self, sheet: &'a Value, person: &Person) {
        let color = ink::of(person.accent.as_deref()).unwrap_or(ink::BLURPLE);
        let banner = find(sheet, &|node| text(node, "accessibilityId") == BANNER);

        self.set(banner, vec![("background", color.into())]);

        if let (Some(banner), Some(uri)) = (banner, &person.banner) {
            let image = find(banner, &|node| node["kind"] == "image");
            let props = vec![("uri", uri.as_str().into()), ("scale", "cover".into())];
            self.set(image, props);
        }

        let avatar = find(sheet, &|node| {
            text(node, "accessibilityId") == "Avatar" && children(node).len() == 1
        });

        let shows_presence =
            |node: &Value| find(node, &|held| text(held, "uri").starts_with(PRESENCE)).is_some();

        self.keep(avatar.and_then(|node| children(node).first()), &|part| {
            !shows_presence(part)
        });

        let ring = parent_of(sheet, &|node| holds(node, "View Profile Picture"))
            .and_then(|stack| parent_of(stack, &|node| node["props"]["radius"] == 9999));

        self.set(
            ring.and_then(|stack| children(stack).first()),
            vec![("background", ink::SHEET.into())],
        );
        let bubble = parent_of(sheet, &|node| {
            holds(node, STATUS) && !holds(node, "View Profile Picture")
        })
        .and_then(|row| children(row).iter().find(|part| holds(part, STATUS)));

        self.set(bubble, vec![("opacity", 0.0.into())]);
    }

    fn names(&mut self, sheet: &'a Value, person: &Person, tagged: bool) {
        let line = parent_of(sheet, &|node| labelled(node, BADGES) || holds(node, BADGES))
            .filter(|node| node["kind"] == "flow")
            .or_else(|| {
                find(sheet, &|node| {
                    node["kind"] == "flow"
                        && children(node).iter().any(|child| holds(child, BADGES))
                })
            });

        let Some(line) = line else {
            return;
        };

        self.kept.push((
            line,
            children(line)
                .iter()
                .take(if tagged { 2 } else { 1 })
                .collect(),
        ));

        if let Some(names) = children(line).first() {
            let username = children(names).first();

            self.kept.push((names, username.into_iter().collect()));
            self.set(
                username.and_then(|name| children(name).first()),
                vec![("text", person.username.as_str().into())],
            );
        }
    }

    fn buttons(&mut self, sheet: &'a Value) {
        for (own, theirs, icon) in BUTTONS {
            let Some(button) = find(sheet, &|node| labelled(node, own)) else {
                continue;
            };

            self.set(
                Some(button),
                vec![
                    ("accessibilityLabel", theirs.into()),
                    ("background", ink::BLURPLE.into()),
                    ("borderColor", ink::BLURPLE.into()),
                ],
            );
            self.set(
                find(button, &|node| node["kind"] == "image"),
                vec![("uri", icon.into())],
            );
            self.set(
                find(button, &|node| node["kind"] == "text"),
                vec![("text", theirs.into())],
            );
        }
    }

    fn about(&mut self, sheet: &'a Value, created: String) {
        let since = |node: &Value| holds(node, MEMBER_SINCE);
        let mut node = find(sheet, &|node| text(node, "accessibilityId") == PAGES);

        self.set(node, vec![("height", PAGE_HEIGHT.into())]);

        while let Some(holder) = node.filter(|node| !holds_text(node, MEMBER_SINCE)) {
            if children(holder).len() > 1 {
                self.keep(Some(holder), &since);
            }

            node = children(holder).iter().find(|child| since(child));
        }

        let dates = node.and_then(|section| children(section).last());

        self.keep(dates, &|date| labelled(date, JOINED_DISCORD));
        self.set(
            dates
                .and_then(|dates| children(dates).first())
                .and_then(|date| find(date, &|node| node["kind"] == "text")),
            vec![("text", created.into())],
        );
    }
}

fn holds_text(node: &Value, shown: &str) -> bool {
    children(node)
        .iter()
        .any(|child| text(child, "text") == shown)
}

pub fn of<'a>(sheet: &'a Value, id: &str, person: &Person, clock: Clock<'_>) -> Rewrite<'a> {
    let shown = Profile {
        person: Person {
            color: None,
            ..person.clone()
        },
    };

    let mut rewrite = Rewrite {
        props: myself::changes(sheet, &shown),
        ..Rewrite::default()
    };

    rewrite.set(
        Some(sheet),
        vec![
            ("background", ink::SHEET.into()),
            ("backgroundGradient", solid(ink::SHEET)),
        ],
    );
    rewrite.header(sheet, person);
    rewrite.names(sheet, person, person.tag.is_some());
    rewrite.buttons(sheet);
    rewrite.about(sheet, clock.brief(sent_at(id)));
    rewrite
}
