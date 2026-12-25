use crate::ME;
use crate::clock::sent_at;
use crate::compose::{Composer, all, children, id_of, named, of_kind, prop};
use crate::ink;
use crate::message::{avatar_uri, name_color, name_weight, picture};
use crate::node::{Node, Prop, node};
use crate::snapshot::{Direct, Person};
use crate::text::{Writing, label};
use crate::unread::badge;
use serde_json::Value;

const MESSAGES: &str = "Messages";
const FRIENDS: &str = "friends.root";
const PEER: &str = "dm.details.peer";
const MEMBERS: &str = "channel-details-pages";
const FACEPILE: &str = "you-friends-facepile";
const PILED: usize = 5;
const FACE: f64 = 32.0;
const BEGINNING_FACE: f64 = 80.0;
const PAIRED: f64 = 22.0;

fn circle(x: f64, y: f64, radius: f64) -> Prop {
    Prop::List(vec![Prop::List(vec![x.into(), y.into(), radius.into()])])
}

fn status_dot(status: &str) -> Node {
    node("view")
        .set("direction", "row")
        .set("absolute", true)
        .set("gravity", "bottom|end")
        .set("width", 16.0)
        .set("height", 16.0)
        .set("align", "center")
        .set("justify", "center")
        .with(picture(&status_uri(status), 10.0, 10.0, 0.0).set("scale", "stretch"))
}

pub fn status_uri(status: &str) -> String {
    let known = match status {
        "online" | "idle" | "dnd" => status,
        _ => "offline",
    };

    format!("res://rn_status_{known}")
}

fn status_name(status: &str) -> &'static str {
    match status {
        "online" => "Online",
        "idle" => "Idle",
        "dnd" => "Do Not Disturb",
        _ => "Offline",
    }
}

pub fn group_face(writing: &Writing, direct: &Direct, size: f64) -> Node {
    let scale = size / FACE;
    let paired = PAIRED * scale;
    let faces = direct.people.iter().take(2).enumerate().map(|(place, id)| {
        let face = picture(avatar_uri(&writing.contact(id)), paired, paired, 9999.0)
            .set("placeholder", "res://rn_default_avatar_0")
            .set("absolute", true);

        if place == 0 {
            face.set("gravity", "top|start").set(
                "clipOutline",
                Prop::Map(vec![
                    ("circle", true.into()),
                    ("holes", circle(21.0 * scale, 21.0 * scale, 13.0 * scale)),
                ]),
            )
        } else {
            face.set("gravity", "bottom|end")
        }
    });

    node("stack")
        .set("width", size)
        .set("height", size)
        .all(faces)
}

pub fn is_group(direct: &Direct) -> bool {
    direct.people.len() > 1
}

pub fn group_beginning(direct: &Direct, writing: &Writing) -> Node {
    let name = &direct.channel.name;
    let face = node("view")
        .set("width", "fill")
        .set("align", "start")
        .with(group_face(writing, direct, BEGINNING_FACE));

    node("view")
        .set("direction", "column")
        .set("padding", [16.0, 8.0, 16.0, 16.0])
        .set("width", "fill")
        .set("pressFeedback", "none")
        .set("align", "stretch")
        .with(face)
        .with(
            label(name.clone(), 24.0, 600, 32.0, ink::PRIMARY)
                .set("maxLines", Prop::Unset)
                .set("margin", [0.0, 12.0, 0.0, 0.0])
                .set("role", "header"),
        )
        .with(
            label(
                format!("Welcome to the beginning of the {name} group."),
                14.0,
                400,
                18.0,
                ink::SUBTLE,
            )
            .set("maxLines", Prop::Unset)
            .set("margin", [0.0, 12.0, 0.0, 0.0]),
        )
}

fn members(direct: &Direct) -> String {
    format!("{} Members", direct.people.len() + 1)
}

pub fn face(person: &Person, status: &str) -> Node {
    let outline = |holes: Prop, round: bool| {
        Prop::Map(if round {
            vec![("circle", true.into()), ("holes", holes)]
        } else {
            vec![("holes", holes)]
        })
    };

    let own = picture(avatar_uri(person), FACE, FACE, 9999.0)
        .set("placeholder", "res://rn_default_avatar_0")
        .set("clipOutline", outline(circle(27.0, 27.0, 8.0), true));

    let Some(worn) = &person.decoration else {
        return node("stack")
            .set("margin", [0.0, 0.0, 12.0, 0.0])
            .set("width", FACE)
            .set("height", FACE)
            .with(own)
            .with(status_dot(status).set("margin", [0.0, 0.0, -3.0, -3.0]));
    };

    node("view")
        .set("margin", [0.0, 0.0, 12.0, 0.0])
        .set("width", FACE)
        .set("height", FACE)
        .set("align", "stretch")
        .with(
            node("stack")
                .set("margin", [-3.0, -3.0, -3.0, -3.0])
                .set("width", 38.0)
                .set("height", 38.0)
                .with(
                    own.set("absolute", true)
                        .set("gravity", "top|start")
                        .set("margin", [3.0, 3.0, 0.0, 0.0]),
                )
                .with(
                    picture(worn, 38.0, 38.0, 0.0)
                        .set("absolute", true)
                        .set("clipOutline", outline(circle(30.0, 30.0, 8.0), false))
                        .set("scale", "fit"),
                )
                .with(status_dot(status)),
        )
}

pub fn tag(person: &Person) -> Option<Node> {
    let tag = person.tag.as_ref()?;

    Some(
        node("view")
            .set("direction", "row")
            .set("padding", [4.0, 1.0, 4.0, 1.0])
            .set("gap", 2.0)
            .set("align", "center")
            .set("background", ink::CHIP)
            .set("radius", 4.0)
            .maybe(
                tag.badge
                    .as_deref()
                    .map(|badge| picture(badge, 12.0, 12.0, 0.0)),
            )
            .with(label(tag.name.clone(), 12.0, 600, 16.0, ink::NORMAL)),
    )
}

struct Last {
    at: i64,
    words: String,
}

fn last(writing: &Writing, direct: &Direct) -> Last {
    let message = writing
        .snapshot
        .messages
        .get(&direct.channel.id)
        .and_then(|messages| messages.last());

    message.map_or_else(
        || Last {
            at: sent_at(&direct.channel.id),
            words: String::new(),
        },
        |message| {
            let words = writing.plain(&message.content);

            Last {
                at: sent_at(&message.id),
                words: if message.author == ME {
                    format!("You: {words}")
                } else {
                    words
                },
            }
        },
    )
}

fn row(writing: &Writing, direct: &Direct) -> Option<Node> {
    let peer = direct.people.first()?;
    let in_group = is_group(direct);

    let person = if in_group {
        Person {
            name: direct.channel.name.clone(),
            ..Person::default()
        }
    } else {
        writing.contact(peer)
    };

    let status = writing.snapshot.status(peer);
    let mut last = last(writing, direct);

    if in_group && last.words.is_empty() {
        last.words = members(direct);
    }

    let worn = person.nameplate.is_some();

    let color = if direct.unread || worn {
        ink::PRIMARY
    } else {
        ink::SUBTLE
    };

    let time = label(writing.clock.ago(last.at).0, 12.0, 500, 16.0, ink::SUBTLE)
        .set("margin", [8.0, 1.0, 4.0, 1.0]);
    let heading = node("view")
        .set("direction", "row")
        .set("width", "fill")
        .set("align", "center")
        .with(
            node("view")
                .set("direction", "row")
                .set("minWidth", 0.0)
                .set("gap", 4.0)
                .set("flex", 1.0)
                .set("align", "center")
                .with(
                    label(
                        person.name.clone(),
                        16.0,
                        if person.styled { 400 } else { 500 },
                        20.0,
                        color,
                    )
                    .set("shrink", true),
                )
                .maybe(tag(&person)),
        )
        .with(time);
    let words = node("view")
        .set("direction", "row")
        .set("minHeight", 16.0)
        .set("align", "center")
        .with(
            label(
                last.words,
                14.0,
                400,
                18.0,
                if direct.unread || worn {
                    ink::PRIMARY
                } else {
                    ink::MUTED
                },
            )
            .set("padding", [0.0, 0.0, 0.0, 2.0])
            .set("minWidth", 0.0)
            .set("shrink", true),
        )
        .all(
            badge(direct.channel.mentions)
                .into_iter()
                .flat_map(|badge| {
                    [
                        node("view").set("flex", 1.0).set("minWidth", 8.0),
                        badge.set("shrink", false),
                    ]
                }),
        );
    let body = node("view")
        .set("direction", "row")
        .set("padding", [8.0, 0.0, 8.0, 0.0])
        .set("margin", [8.0, 4.0, 8.0, 1.0])
        .set("width", "fill")
        .set("height", "fill")
        .set("align", "center")
        .set("radius", 12.0)
        .set("pressFeedback", "none")
        .set("role", "button")
        .set(
            "accessibilityLabel",
            format!(
                "{} ({} message)",
                person.name,
                if in_group { "group" } else { "direct" }
            ),
        )
        .set(
            "accessibilityHint",
            if in_group {
                members(direct)
            } else {
                status_name(status).to_owned()
            },
        )
        .set("accessibilityId", format!("dm.row:{}", direct.channel.id))
        .set("accessibilityKeepsChildren", true)
        .set("longPressDuration", 500)
        .on(&["press", "pressDown", "pressIn", "pressOut", "longPress"])
        .with(if in_group {
            group_face(writing, direct, FACE).set("margin", [0.0, 0.0, 12.0, 0.0])
        } else {
            face(&person, status)
        })
        .with(
            node("view")
                .set("direction", "column")
                .set("minWidth", 0.0)
                .set("flex", 1.0)
                .set("align", "stretch")
                .with(heading)
                .with(words),
        );
    let plate = person.nameplate.as_deref().map(|plate| {
        node("stack")
            .set("absolute", true)
            .set("gravity", "top|start")
            .set("margin", [8.0, 4.0, 8.0, 1.0])
            .set("width", "fill")
            .set("height", "fill")
            .set("radius", 12.0)
            .set("clip", true)
            .with(
                picture(plate, 256.0, 48.0, 0.0)
                    .set("absolute", true)
                    .set("gravity", "top|end")
                    .set("opacity", 0.8),
            )
    });

    Some(
        node("stack")
            .set("width", "fill")
            .set("height", 53.0)
            .set("clip", true)
            .maybe(plate)
            .with(body),
    )
}

pub fn recent<'a>(writing: &Writing<'a>) -> Vec<&'a Direct> {
    let mut directs: Vec<&Direct> = writing.snapshot.directs.iter().collect();
    directs.sort_by_key(|direct| std::cmp::Reverse(last(writing, direct).at));

    directs
}

fn round_button(id: String, name: String, image: &str) -> Node {
    node("view")
        .set("direction", "row")
        .set("padding", [7.0, 7.0, 7.0, 7.0])
        .set("gravity", "center")
        .set("minWidth", 32.0)
        .set("minHeight", 32.0)
        .set("align", "center")
        .set("justify", "center")
        .set("background", ink::TILE)
        .set("radius", 8.0)
        .set("borderColor", 0)
        .set("borderWidth", 1.0)
        .set("clip", true)
        .set("role", "button")
        .set("accessibilityLabel", name)
        .set("accessibilityId", id)
        .on(&["press"])
        .with(picture(image, 18.0, 18.0, 0.0).set("tint", ink::NORMAL))
}

fn header_button(id: &str, name: &str, image: &str) -> Node {
    node("view")
        .set("direction", "row")
        .set("width", 32.0)
        .set("height", 32.0)
        .set("align", "center")
        .set("justify", "center")
        .set("radius", 8.0)
        .set("pressFeedback", "none")
        .set("role", "button")
        .set("accessibilityLabel", name)
        .set("accessibilityId", id)
        .set("exactHitArea", true)
        .on(&["press"])
        .with(picture(image, 18.0, 18.0, 0.0).set("tint", ink::SUBTLE))
}

fn piled(place: usize, shown: usize, person: &Person) -> Node {
    let outline = Prop::Map(vec![
        ("circle", true.into()),
        ("holes", circle(28.0, 12.0, 12.0)),
    ]);
    let frame = node("view")
        .set(
            "margin",
            [if place == 0 { 0.0 } else { -4.0 }, 0.0, 0.0, 0.0],
        )
        .set("width", 24.0)
        .set("height", 24.0)
        .set("align", "stretch")
        .with(picture(avatar_uri(person), 24.0, 24.0, 9999.0));

    if place + 1 < shown {
        frame.set("clipOutline", outline)
    } else {
        frame
    }
}

fn letter(initial: char) -> Node {
    node("view")
        .set("padding", [16.0, 0.0, 16.0, 0.0])
        .set("width", "fill")
        .set("align", "stretch")
        .set("pressable", false)
        .with(
            node("view")
                .set("direction", "row")
                .set("padding", [0.0, 24.0, 0.0, 0.0])
                .set("width", "fill")
                .set("height", 50.0)
                .set("align", "start")
                .set("justify", "between")
                .set("translateY", -8.0)
                .set("accessibilityId", format!("letter-{initial}"))
                .with(
                    label(initial.to_string(), 16.0, 500, 20.0, ink::SUBTLE).set("role", "header"),
                ),
        )
}

fn friend(id: &str, person: &Person, first: bool, last: bool) -> Node {
    let name = label(
        person.name.clone(),
        16.0,
        name_weight(person),
        20.0,
        ink::PRIMARY,
    )
    .set("shrink", true);
    let buttons = node("view")
        .set("direction", "row")
        .set("margin", [18.0, 0.0, 0.0, 0.0])
        .set("gap", 12.0)
        .set("align", "center")
        .with(round_button(
            format!("call-{id}"),
            format!("Call {}", person.name),
            "res://ic_mana_phone_call",
        ))
        .with(round_button(
            format!("message-{id}"),
            format!("Message {}", person.name),
            "res://ic_mana_chat",
        ));
    let corner = |rounded: bool| if rounded { 12.0 } else { 0.0 };
    let body = node("view")
        .set("direction", "row")
        .set("padding", [12.0, 0.0, 12.0, 0.0])
        .set("width", "fill")
        .set("height", 56.0)
        .set("gap", 12.0)
        .set("align", "center")
        .set("background", ink::CARD_SHEEN)
        .set("radiusTopLeft", corner(first))
        .set("radiusTopRight", corner(first))
        .set("radiusBottomLeft", corner(last))
        .set("radiusBottomRight", corner(last))
        .set("role", "button")
        .set("accessibilityLabel", person.name.clone())
        .set("accessibilityId", format!("row-{id}"))
        .on(&["accessibilityAction"])
        .with(
            node("view").set("align", "stretch").with(
                picture(avatar_uri(person), FACE, FACE, 9999.0)
                    .set("placeholder", "res://rn_default_avatar_0"),
            ),
        )
        .with(
            node("view")
                .set("direction", "column")
                .set("flex", 1.0)
                .set("align", "start")
                .with(
                    node("view")
                        .set("direction", "row")
                        .set("gap", 4.0)
                        .set("align", "center")
                        .with(name)
                        .maybe(tag(person)),
                ),
        )
        .with(buttons);
    let line = (!last).then(|| {
        node("view")
            .set("padding", [56.0, 0.0, 0.0, 0.0])
            .set("margin", [0.0, -1.0, 0.0, 0.0])
            .set("width", "fill")
            .set("height", 1.0)
            .set("align", "stretch")
            .with(
                node("view")
                    .set("width", "fill")
                    .set("height", "fill")
                    .set("background", ink::LINE)
                    .set("align", "stretch"),
            )
    });

    node("view")
        .set("margin", [16.0, 0.0, 16.0, 0.0])
        .set("align", "stretch")
        .with(body)
        .maybe(line)
}

fn friends(writing: &Writing, query: &str) -> Vec<Node> {
    let query = query.trim().to_lowercase();
    let mut people: Vec<(String, &String, Person)> = writing
        .snapshot
        .friends
        .iter()
        .map(|friend| (&friend.id, writing.contact(&friend.id)))
        .filter(|(_, person)| {
            person.name.to_lowercase().contains(&query)
                || person.username.to_lowercase().contains(&query)
        })
        .map(|(id, person)| (person.name.to_lowercase(), id, person))
        .collect();
    people.sort_by(|left, right| (&left.0, left.1).cmp(&(&right.0, right.1)));

    let initial = |name: &str| {
        name.chars()
            .next()
            .unwrap_or('#')
            .to_uppercase()
            .next()
            .unwrap_or('#')
    };

    let mut rows = Vec::new();

    for (place, (name, id, person)) in people.iter().enumerate() {
        let own = initial(name);
        let first = place == 0 || initial(&people[place - 1].0) != own;
        let last = people
            .get(place + 1)
            .is_none_or(|(next, ..)| initial(next) != own);

        if first {
            rows.push(letter(own));
        }

        rows.push(friend(id, person, first, last));
    }

    rows
}

fn member(writing: &Writing, id: &str, first: bool, last: bool) -> Node {
    let person = writing.contact(id);
    let status = writing.snapshot.status(id);
    let corner = |rounded: bool| if rounded { 12.0 } else { 0.0 };

    node("view")
        .set("margin", [16.0, 0.0, 16.0, 0.0])
        .set("align", "stretch")
        .with(
            node("view")
                .set("direction", "row")
                .set("padding", [12.0, 0.0, 12.0, 0.0])
                .set("width", "fill")
                .set("height", 56.0)
                .set("align", "center")
                .set("background", ink::TILE_FAINT)
                .set("radiusTopLeft", corner(first))
                .set("radiusTopRight", corner(first))
                .set("radiusBottomLeft", corner(last))
                .set("radiusBottomRight", corner(last))
                .set("role", "button")
                .set(
                    "accessibilityLabel",
                    format!("{}, {}", person.name, status_name(status)),
                )
                .set("accessibilityId", format!("channel.details.member:{id}"))
                .with(face(&person, status))
                .with(
                    label(
                        person.name.clone(),
                        16.0,
                        name_weight(&person),
                        20.0,
                        name_color(&person),
                    )
                    .set("shrink", true),
                )
                .maybe(tag(&person).map(|tag| tag.set("margin", [4.0, 0.0, 0.0, 0.0]))),
        )
}

impl<'a> Composer<'a> {
    pub fn direct(&self) -> Option<&'a Direct> {
        self.snapshot.direct(&self.view.channel)
    }

    pub fn messages_list(&mut self) {
        let tree = self.tree;
        let writing = self.writing();

        if let Some(list) = all(tree, &|node| {
            node["kind"] == "list" && prop(node, "accessibilityLabel") == MESSAGES
        })
        .last()
        {
            let rows: Vec<Node> = recent(&writing)
                .into_iter()
                .filter_map(|direct| row(&writing, direct))
                .collect();
            self.fill(list, Vec::new(), &rows);
        }

        if let Some(list) =
            named(tree, FRIENDS).and_then(|root| of_kind(root, "list").last().copied())
        {
            let query = self.view.friend_query.clone().unwrap_or_default();
            self.fill(list, Vec::new(), &friends(&writing, &query));
            self.drop_pinned_letters(list);
        }
    }

    pub fn friend_faces(&mut self) {
        let Some(pile) = named(self.tree, FACEPILE) else {
            return;
        };

        let writing = self.writing();
        let shown = self.snapshot.friends.len().min(PILED);
        let faces: Vec<Node> = self
            .snapshot
            .friends
            .iter()
            .take(shown)
            .enumerate()
            .map(|(place, friend)| piled(place, shown, &writing.contact(&friend.id)))
            .collect();
        self.fill(pile, Vec::new(), &faces);
    }

    pub fn drop_pinned_letters(&mut self, list: &Value) {
        let tree = self.tree;
        let holds = |node: &Value| children(node).any(|child| child["id"] == list["id"]);

        if let Some(page) = all(tree, &holds).first().copied() {
            let kept = children(page)
                .filter(|child| child["props"]["stickyHeader"] != true)
                .filter_map(id_of)
                .collect();
            self.fill(page, kept, &[]);
        }
    }

    pub fn direct_header(&mut self, direct: &Direct) {
        let tree = self.tree;

        let (Some(header), Some(peer)) = (named(tree, "dm.header"), direct.people.first()) else {
            return;
        };

        let writing = self.writing();
        let in_group = is_group(direct);

        let person = if in_group {
            Person {
                name: direct.channel.name.clone(),
                username: members(direct),
                ..Person::default()
            }
        } else {
            writing.contact(peer)
        };

        let status = self.snapshot.status(peer);

        let about = if in_group {
            person.username.clone()
        } else {
            status_name(status).to_owned()
        };

        self.update(
            Some(header),
            &[(
                "accessibilityLabel",
                format!("{}, {about}", person.name).into(),
            )],
        );
        let heading = node("view")
            .set("direction", "row")
            .set("align", "center")
            .with(
                label(person.name.clone(), 18.0, 600, 24.0, ink::PRIMARY)
                    .set("shrink", true)
                    .set("role", "header"),
            )
            .with(
                node("view")
                    .set("margin", [2.0, 2.0, 0.0, 0.0])
                    .set("align", "stretch")
                    .with(
                        picture("res://rn_channel_header_arrow_right", 16.0, 16.0, 0.0)
                            .set("tint", ink::SUBTLE)
                            .set("scale", "stretch"),
                    ),
            );
        let names = node("view")
            .set("direction", "column")
            .set("margin", [0.0, 4.0, 0.0, 0.0])
            .set("flex", 1.0)
            .set("align", "start")
            .set("justify", "center")
            .with(heading)
            .with(
                label(person.username.clone(), 12.0, 400, 16.0, ink::MUTED)
                    .set("margin", [0.0, 0.0, 0.0, 4.0])
                    .set("shrink", true),
            );
        let shown = [
            if in_group {
                group_face(&writing, direct, FACE).set("margin", [0.0, 0.0, 12.0, 0.0])
            } else {
                face(&person, status)
            }
            .set("margin", [0.0, 0.0, 0.0, 0.0]),
            names,
        ];
        self.fill(header, Vec::new(), &shown);

        if !person.bot {
            self.call_buttons(header);
        }
    }

    fn call_buttons(&mut self, header: &Value) {
        let tree = self.tree;
        let holds = |node: &Value| children(node).any(|child| child["id"] == header["id"]);
        let buttons = all(tree, &holds)
            .first()
            .and_then(|row| children(row).last());

        if let Some(buttons) = buttons {
            let shown = [
                header_button("dm.call", "Start Voice Call", "res://ic_mana_phone_call"),
                header_button("dm.video", "Start Video Call", "res://ic_mana_video"),
            ];
            self.fill(buttons, Vec::new(), &shown);
        }
    }

    fn person_card(&mut self, card: &Value, person: &Person, status: &str) {
        let images = of_kind(card, "image");
        let texts = of_kind(card, "text");
        self.update(
            images.first().copied(),
            &[("uri", avatar_uri(person).to_owned().into())],
        );
        self.update(
            images
                .iter()
                .copied()
                .find(|image| prop(image, "uri").starts_with("res://rn_status")),
            &[("uri", status_uri(status).into())],
        );
        self.update(
            texts.first().copied(),
            &[
                ("text", person.name.clone().into()),
                ("accessibilityLabel", person.name.clone().into()),
            ],
        );
        self.update(
            texts.get(1).copied(),
            &[("text", person.username.clone().into())],
        );
    }

    pub fn direct_details(&mut self) {
        let Some(direct) = self.direct() else {
            return;
        };

        let tree = self.tree;

        let Some(peer) = direct.people.first() else {
            return;
        };

        let person = if is_group(direct) {
            Person {
                name: direct.channel.name.clone(),
                username: members(direct),
                ..Person::default()
            }
        } else {
            self.writing().contact(peer)
        };

        let status = self.snapshot.status(peer);

        if let Some(card) = named(tree, PEER) {
            self.person_card(card, &person, status);
        }

        let pages = named(tree, MEMBERS);

        let Some(list) = pages.and_then(|pages| of_kind(pages, "list").first().copied()) else {
            return;
        };

        let writing = self.writing();
        let mut ids: Vec<&str> = std::iter::once(ME)
            .chain(direct.people.iter().map(String::as_str))
            .collect();
        ids.sort_by_key(|id| writing.contact(id).name.to_lowercase());
        let rows: Vec<Node> = ids
            .iter()
            .enumerate()
            .map(|(place, id)| member(&writing, id, place == 0, place + 1 == ids.len()))
            .collect();
        let heading = children(list).next();
        self.update(
            heading.and_then(|row| of_kind(row, "text").first().copied()),
            &[("text", format!("Members — {}", ids.len()).into())],
        );
        let kept = heading.and_then(id_of).into_iter().collect();
        self.fill(list, kept, &rows);
    }
}
