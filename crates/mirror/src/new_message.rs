use crate::compose::{Composer, all, children, id_of, named, of_kind, prop};
use crate::dms::{face, recent, tag};
use crate::forward::tick;
use crate::ink;
use crate::message::{avatar_uri, name_weight, picture};
use crate::node::{Node, node};
use crate::snapshot::Person;
use crate::text::{Writing, label};
use serde_json::Value;

const NEW_GROUP: &str = "new-group";
const GROUP_ROW: &str = "ng-user-";
const FRIEND_SEARCH: &str = "Search your friends";
const ADDRESSED: &str = "To:";
const GROUP_SEARCH: &str = "Search";
const GROUP_HEADING: &str = "New Group, ";
const SUGGESTED: &str = "Suggested";
const SUGGESTIONS: usize = 3;
const MEMBER_LIMIT: usize = 25;
const CORNER: f64 = 12.0;

#[derive(Clone, Copy)]
enum Offer {
    Message,
    Join(bool),
}

fn line() -> Node {
    node("stack")
        .set("absolute", true)
        .set("gravity", "bottom|start")
        .set("width", "fill")
        .with(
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
                ),
        )
}

fn row(writing: &Writing, id: &str, offer: Offer, first: bool, last: bool) -> Node {
    let person = writing.contact(id);
    let corner = |rounded: bool| if rounded { CORNER } else { 0.0 };
    let names = node("view")
        .set("direction", "column")
        .set("flex", 1.0)
        .set("align", "stretch")
        .with(
            node("view")
                .set("direction", "row")
                .set("gap", 4.0)
                .set("align", "center")
                .with(
                    label(
                        person.name.clone(),
                        16.0,
                        name_weight(&person),
                        20.0,
                        ink::PRIMARY,
                    )
                    .set("shrink", true),
                )
                .maybe(tag(&person)),
        )
        .with(label(person.username.clone(), 12.0, 500, 16.0, ink::MUTED));
    let body = node("view")
        .set("direction", "row")
        .set("padding", [12.0, 0.0, 12.0, 0.0])
        .set("width", "fill")
        .set("height", 56.0)
        .set("align", "center")
        .with(face(&person, writing.snapshot.status(id)))
        .with(names);
    let button = node("view")
        .set("direction", "column")
        .set("width", "fill")
        .set("background", ink::CARD_SHEEN)
        .set("radiusTopLeft", corner(first))
        .set("radiusTopRight", corner(first))
        .set("radiusBottomLeft", corner(last))
        .set("radiusBottomRight", corner(last))
        .set("pressFeedback", "none")
        .set("align", "stretch")
        .set("accessibilityLabel", person.name.clone())
        .set("pressDelay", 130);
    let button = match offer {
        Offer::Message => button
            .set("role", "button")
            .set("accessibilityId", format!("user-{id}"))
            .on(&["press", "longPress"])
            .with(body),
        Offer::Join(picked) => button
            .set("role", "switch")
            .set("accessibilitySelected", picked)
            .set("accessibilityChecked", picked)
            .set("accessibilityId", format!("{GROUP_ROW}{id}"))
            .on(&["press"])
            .with(body.with(tick(picked))),
    };

    node("stack")
        .set("width", "fill")
        .with(button)
        .maybe((!last).then(line))
}

fn rows(writing: &Writing, people: &[&str], offer: &dyn Fn(&str) -> Offer) -> Vec<Node> {
    people
        .iter()
        .enumerate()
        .map(|(place, id)| {
            row(
                writing,
                id,
                offer(id),
                place == 0,
                place + 1 == people.len(),
            )
        })
        .collect()
}

fn heading(words: String) -> Node {
    node("view")
        .set("width", "fill")
        .set("height", 50.0)
        .set("align", "stretch")
        .with(short_heading(words))
}

fn short_heading(words: String) -> Node {
    node("view")
        .set("direction", "row")
        .set("padding", [0.0, 16.0, 0.0, 0.0])
        .set("width", "fill")
        .set("height", 42.0)
        .set("align", "start")
        .with(label(words, 16.0, 500, 20.0, ink::SUBTLE).set("role", "header"))
}

fn section(title: Option<&str>, rows: Vec<Node>) -> Node {
    let top = if title.is_some() { 0.0 } else { 24.0 };

    node("view")
        .set("direction", "column")
        .set("padding", [0.0, top, 0.0, 0.0])
        .set("width", "fill")
        .set("align", "start")
        .maybe(title.map(|title| short_heading(title.to_owned())))
        .with(
            node("view")
                .set("width", "fill")
                .set("align", "stretch")
                .with(
                    node("view")
                        .set("direction", "column")
                        .set("width", "fill")
                        .set("align", "start")
                        .set("radius", CORNER)
                        .set("clip", true)
                        .all(rows),
                ),
        )
}

fn chip(id: &str, person: &Person) -> Node {
    node("view")
        .set("direction", "row")
        .set("padding", [9.0, 5.0, 9.0, 5.0])
        .set("margin", [0.0, 0.0, 4.0, 0.0])
        .set("shrink", true)
        .set("align", "center")
        .set("background", ink::REACTION)
        .set("radius", 4.0)
        .set("borderColor", ink::LINE)
        .set("borderWidth", 1.0)
        .set("clip", true)
        .set("pressFeedback", "none")
        .set("role", "button")
        .set("accessibilityLabel", person.name.clone())
        .set("key", format!("group-pick:{id}"))
        .on(&["press"])
        .with(
            node("view")
                .set("padding", [0.0, 0.0, 4.0, 0.0])
                .set("align", "stretch")
                .with(picture(avatar_uri(person), 18.0, 18.0, 9999.0)),
        )
        .with(label(person.name.clone(), 14.0, 500, 18.0, ink::NORMAL).set("shrink", true))
}

fn is_hidden_word(node: &Value) -> bool {
    node["kind"] == "text" && node["props"]["accessibilityHidden"] == true
}

impl Composer<'_> {
    fn friends_found(&self) -> Vec<&str> {
        let writing = self.writing();
        let query = self.view.gathering.query.trim().to_lowercase();
        let mut found: Vec<(String, &str)> = self
            .snapshot
            .friends
            .iter()
            .map(|friend| (writing.contact(&friend.id), friend.id.as_str()))
            .filter(|(person, _)| {
                person.name.to_lowercase().contains(&query)
                    || person.username.to_lowercase().contains(&query)
            })
            .map(|(person, id)| (person.name.to_lowercase(), id))
            .collect();
        found.sort();

        found.into_iter().map(|(_, id)| id).collect()
    }

    fn suggested_friends(&self) -> Vec<&str> {
        recent(&self.writing())
            .into_iter()
            .filter(|direct| direct.people.len() == 1)
            .filter_map(|direct| direct.people.first())
            .map(String::as_str)
            .filter(|id| !self.writing().contact(id).bot)
            .take(SUGGESTIONS)
            .collect()
    }

    fn grouped_by_letter(&self, people: &[&str]) -> Vec<Node> {
        let writing = self.writing();
        let initial = |id: &str| {
            writing
                .contact(id)
                .name
                .chars()
                .next()
                .map_or('#', |letter| letter.to_ascii_uppercase())
        };

        people
            .chunk_by(|left, right| initial(left) == initial(right))
            .flat_map(|held| {
                std::iter::once(heading(initial(held[0]).to_string())).chain(rows(
                    &writing,
                    held,
                    &|_| Offer::Message,
                ))
            })
            .collect()
    }

    pub fn new_message(&mut self) {
        let lists = all(self.tree, &|node| {
            node["kind"] == "list" && named(node, NEW_GROUP).is_some()
        });
        let Some(list) = lists.first().copied() else {
            return;
        };
        let searching = !self.view.gathering.query.is_empty();
        let found = self.friends_found();
        let shown = if searching {
            rows(&self.writing(), &found, &|_| Offer::Message)
        } else {
            let suggested = self.suggested_friends();
            let mut shown = Vec::new();

            if !suggested.is_empty() {
                shown.push(heading(SUGGESTED.to_owned()));
                shown.extend(rows(&self.writing(), &suggested, &|_| Offer::Message));
            }

            shown.extend(self.grouped_by_letter(&found));
            shown
        };
        let kept = children(list)
            .take(if searching { 1 } else { 2 })
            .filter_map(id_of)
            .collect();
        self.fill(list, kept, &shown);
        self.drop_pinned_letters(list);
        self.address();
    }

    fn address(&mut self) {
        let fields = all(self.tree, &|node| {
            node["kind"] == "view"
                && children(node).next().is_some_and(is_hidden_word)
                && of_kind(node, "input")
                    .iter()
                    .any(|field| prop(field, "placeholder") == FRIEND_SEARCH)
        });
        let word = fields.first().and_then(|field| children(field).next());
        self.update(word, &[("text", ADDRESSED.into())]);
    }

    pub fn new_group(&mut self) {
        let headers = all(self.tree, &|node| {
            prop(node, "accessibilityLabel").starts_with(GROUP_HEADING)
        });
        let Some(header) = headers.first().copied() else {
            return;
        };
        let picked = &self.view.gathering.picked;
        let limit = format!("{} / {MEMBER_LIMIT} member limit", picked.len() + 1);
        self.update(
            Some(header),
            &[(
                "accessibilityLabel",
                format!("{GROUP_HEADING}{limit}").into(),
            )],
        );
        self.update(
            of_kind(header, "text").get(1).copied(),
            &[("text", limit.into())],
        );
        self.group_field();
        self.group_people();
    }

    fn group_field(&mut self) {
        let flows = all(self.tree, &|node| {
            node["kind"] == "flow"
                && children(node).any(|field| {
                    field["kind"] == "input" && prop(field, "placeholder") == GROUP_SEARCH
                })
        });
        let Some(flow) = flows.last().copied() else {
            return;
        };
        let Some(field) = of_kind(flow, "input").first().copied() else {
            return;
        };
        let writing = self.writing();
        let picked = &self.view.gathering.picked;
        let chips: Vec<Node> = picked
            .iter()
            .map(|id| chip(id, &writing.contact(id)))
            .collect();
        let hint = if picked.is_empty() { GROUP_SEARCH } else { "" };
        self.update(
            Some(field),
            &[
                ("placeholder", hint.into()),
                ("value", self.view.gathering.query.clone().into()),
            ],
        );
        self.lead(flow, &chips, field);
    }

    fn group_people(&mut self) {
        let scrolls = all(self.tree, &|node| {
            node["kind"] == "scroll"
                && all(node, &|row| {
                    prop(row, "accessibilityId").starts_with(GROUP_ROW)
                })
                .first()
                .is_some()
        });
        let Some(column) = scrolls.last().and_then(|scroll| children(scroll).next()) else {
            return;
        };
        let picked = &self.view.gathering.picked;
        let offer = |id: &str| Offer::Join(picked.iter().any(|known| known == id));
        let found = self.friends_found();
        let suggested = if self.view.gathering.query.is_empty() {
            self.suggested_friends()
        } else {
            Vec::new()
        };
        let writing = self.writing();
        let mut sections = Vec::new();

        if !suggested.is_empty() {
            sections.push(section(Some(SUGGESTED), rows(&writing, &suggested, &offer)));
        }

        sections.push(section(None, rows(&writing, &found, &offer)));
        self.replace(Some(column), &sections);
    }

    fn lead(&mut self, parent: &Value, shown: &[Node], last: &Value) {
        let (Some(id), Some(last)) = (id_of(parent), id_of(last)) else {
            return;
        };
        let mut held: Vec<i32> = shown.iter().map(|node| self.writer.create(node)).collect();
        held.push(last);
        self.writer.children(id, &held);
    }
}
