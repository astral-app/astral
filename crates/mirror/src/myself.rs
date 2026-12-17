use crate::ink;
use crate::message::DEFAULT_AVATAR;
use crate::node::Prop;
use crate::snapshot::Profile;
use serde_json::Value;

pub const NAME: &str = "Nova";
const USERNAME: &str = "nova";
const DECORATION: &str = "/collectibles-shop/1346499610830573669/";
const NAMEPLATE: &str = "/collectibles-shop/1511110865053810779/";
pub const TAG_BADGE: &str = "/screens/placeholder.svg";
const MESSAGE_ROW: &str = "message-row";
const MESSAGE_AVATAR: f64 = 40.0;
const PEOPLE_ROWS: [&str; 4] = [
    MESSAGE_ROW,
    "dm.row:",
    "channel.details.member:",
    "navigation.channel:",
];
const OTHER_PEOPLE: &str = "you-friends-facepile";
const CONNECTION: &str = "connection-";

pub type Change<'a> = (&'a Value, Vec<(&'static str, Prop)>);

#[derive(Clone, Copy, Default)]
struct Place {
    someone_else: bool,
    in_message: bool,
    in_connection: bool,
}

struct Search<'a, 'm> {
    me: &'m Profile,
    changes: Vec<Change<'a>>,
}

fn text<'a>(node: &'a Value, name: &str) -> &'a str {
    node["props"][name].as_str().unwrap_or_default()
}

fn children(node: &Value) -> &[Value] {
    node["children"].as_array().map_or(&[], Vec::as_slice)
}

fn server_tag(node: &Value) -> Option<(&Value, &Value)> {
    match children(node) {
        [inner] => server_tag(inner),
        [badge, name] if text(badge, "uri") == TAG_BADGE && name["kind"] == "text" => {
            Some((badge, name))
        }
        _ => None,
    }
}

fn shows_me(node: &Value) -> bool {
    text(node, "text") == NAME || children(node).iter().any(shows_me)
}

fn is_mine(row: &Value) -> bool {
    match text(row, "accessibilityText") {
        "" => shows_me(row),
        author => author == NAME,
    }
}

impl Place {
    fn inside(self, node: &Value) -> Self {
        let id = text(node, "accessibilityId");
        let is_row = PEOPLE_ROWS.iter().any(|row| id.starts_with(row));

        Self {
            someone_else: self.someone_else || id == OTHER_PEOPLE || (is_row && !is_mine(node)),
            in_message: self.in_message || id == MESSAGE_ROW,
            in_connection: self.in_connection || id.starts_with(CONNECTION),
        }
    }
}

impl<'a> Search<'a, '_> {
    fn change(&mut self, node: &'a Value, props: Vec<(&'static str, Prop)>) {
        self.changes.push((node, props));
    }

    fn name(&mut self, node: &'a Value, place: Place) {
        let label = text(node, "accessibilityLabel");

        if label.contains(NAME) {
            let label = label.replace(NAME, &self.me.person.name);
            self.change(node, vec![("accessibilityLabel", label.into())]);
        }

        match text(node, "text") {
            NAME => {
                let color = ink::of(self.me.person.color.as_deref());

                self.change(
                    node,
                    vec![
                        ("text", self.me.person.name.clone().into()),
                        ("color", color.unwrap_or(ink::PRIMARY).into()),
                    ],
                );
            }
            USERNAME if !place.in_connection && !self.me.person.username.is_empty() => {
                self.change(node, vec![("text", self.me.person.username.clone().into())]);
            }
            _ => {}
        }
    }

    fn picture(&mut self, node: &'a Value, place: Place) {
        let uri = text(node, "uri");
        let quoted = place.in_message && node["props"]["width"].as_f64() != Some(MESSAGE_AVATAR);

        if uri == DEFAULT_AVATAR && !quoted {
            if let Some(avatar) = self.me.person.avatar.clone() {
                self.change(node, vec![("uri", avatar.into())]);
            }
        } else if uri.contains(DECORATION) {
            self.change(node, worn(self.me.person.decoration.as_deref()));
        }
    }

    fn nameplate(&mut self, node: &'a Value) {
        let Some(plate) = children(node)
            .iter()
            .find(|child| text(child, "uri").contains(NAMEPLATE))
        else {
            return;
        };

        match &self.me.person.nameplate {
            Some(nameplate) => self.change(plate, worn(Some(nameplate))),
            None => self.change(node, worn(None)),
        }
    }

    fn tag(&mut self, node: &'a Value) {
        let Some((badge, name)) = server_tag(node) else {
            return;
        };

        let Some(tag) = &self.me.person.tag else {
            self.change(
                node,
                vec![
                    ("opacity", 0.0.into()),
                    ("width", 0.0.into()),
                    ("margin", [0.0; 4].into()),
                    ("padding", [0.0; 4].into()),
                ],
            );
            return;
        };

        self.change(name, vec![("text", tag.name.clone().into())]);
        self.change(badge, worn(tag.badge.as_deref()));
    }

    fn visit(&mut self, node: &'a Value, outside: Place) {
        let place = outside.inside(node);

        if place.someone_else {
            return;
        }

        self.name(node, place);
        self.picture(node, place);
        self.nameplate(node);
        self.tag(node);

        for child in children(node) {
            self.visit(child, place);
        }
    }
}

fn worn(uri: Option<&str>) -> Vec<(&'static str, Prop)> {
    uri.map_or_else(
        || vec![("opacity", 0.0.into())],
        |uri| vec![("uri", uri.into())],
    )
}

pub fn changes<'a>(tree: &'a Value, me: &Profile) -> Vec<Change<'a>> {
    let mut search = Search {
        me,
        changes: Vec::new(),
    };

    search.visit(tree, Place::default());
    search.changes
}
