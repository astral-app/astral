use std::collections::BTreeMap;
use std::sync::OnceLock;

use astral_mirror::SERVER_ID;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::client::Row;
use crate::described::{body_misfits, is_moment, is_snowflake};
use crate::ids;
use crate::previews::drop_unlinked;
use crate::rest::public;
use crate::state::{CATEGORY, World, is_private, is_thread, text};

const FIELDS: &str = include_str!("objects.toml");
const KEPT_BY_THE_SIMULATOR: &str = "The simulated Discord keeps this field itself.";
const LARGEST_COLOR: u64 = 0xFF_FF_FF;
const TITLE_LETTERS: usize = 40;
const MARK: char = '\u{2060}';
const MARKED_PICTURE: &str = "marked";

/// What kind of thing on Discord an object is.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ObjectKind {
    Message,
    User,
    Member,
    Role,
    Channel,
    Guild,
}

/// Where an object is: a message lies within a channel, and a member and a role within a server.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ObjectPlace {
    pub kind: ObjectKind,
    pub id: String,
    #[serde(default)]
    pub within: String,
}

/// What a field holds, which decides how it is edited.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Holds {
    Text,
    Number,
    Digits,
    Switch,
    Color,
    Moment,
    Object,
    List,
    Roles,
    Category,
    Channel,
    Person,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ObjectChoice {
    pub value: String,
    pub label: String,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ObjectField {
    pub name: String,
    pub holds: Holds,
    pub value: Value,
    pub present: bool,
    pub nullable: bool,
    pub optional: bool,
    pub locked: Option<String>,
    pub choices: Vec<ObjectChoice>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Object {
    pub place: ObjectPlace,
    pub title: String,
    pub fields: Vec<ObjectField>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "to", rename_all = "snake_case")]
pub enum FieldChange {
    Value { value: Value },
    Absent,
}

impl FieldChange {
    fn value(self) -> Option<Value> {
        match self {
            FieldChange::Value { value } => Some(value),
            FieldChange::Absent => None,
        }
    }
}

type Fields = Vec<(String, Option<Value>)>;

/// The fields an edit replaced, for undoing it.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectEdit {
    pub place: ObjectPlace,
    replaced: Fields,
}

impl ObjectEdit {
    pub fn is_empty(&self) -> bool {
        self.replaced.is_empty()
    }
}

#[derive(Debug, Deserialize)]
struct Known {
    name: String,
    kind: Holds,
    least: Option<u64>,
    most: Option<u64>,
    #[serde(default)]
    nullable: bool,
    #[serde(default)]
    optional: bool,
    like: Option<String>,
    only_in: Option<Vec<u64>>,
    locked: Option<String>,
}

fn known_fields(kind: ObjectKind) -> &'static [Known] {
    static READ: OnceLock<BTreeMap<String, Vec<Known>>> = OnceLock::new();

    let name = match kind {
        ObjectKind::Message => "message",
        ObjectKind::User => "user",
        ObjectKind::Member => "member",
        ObjectKind::Role => "role",
        ObjectKind::Channel => "channel",
        ObjectKind::Guild => "guild",
    };

    READ.get_or_init(|| toml::from_str(FIELDS).unwrap_or_default())
        .get(name)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

fn holds_of(value: &Value) -> Holds {
    match value {
        Value::Bool(_) => Holds::Switch,
        Value::Number(_) => Holds::Number,
        Value::Array(_) => Holds::List,
        Value::Object(_) => Holds::Object,
        Value::String(_) | Value::Null => Holds::Text,
    }
}

fn is_list_of_ids(value: &Value) -> bool {
    value.as_array().is_some_and(|items| {
        items
            .iter()
            .all(|item| item.as_str().is_some_and(is_snowflake))
    })
}

impl Known {
    fn is_on(&self, object: &Value) -> bool {
        self.only_in.as_ref().is_none_or(|kinds| {
            object["type"]
                .as_u64()
                .is_some_and(|kind| kinds.contains(&kind))
        })
    }

    fn check_size(&self, size: u64, unit: &str) -> Result<(), String> {
        let Known { name, .. } = self;

        if let Some(least) = self.least.filter(|least| size < *least) {
            return Err(format!("{name} needs at least {least}{unit}"));
        }

        if let Some(most) = self.most.filter(|most| size > *most) {
            return Err(format!("{name} takes at most {most}{unit}"));
        }

        Ok(())
    }

    fn check(&self, value: Option<&Value>) -> Result<(), String> {
        let Known { name, .. } = self;

        if let Some(reason) = &self.locked {
            return Err(format!("{name} is locked. {reason}"));
        }

        let Some(value) = value else {
            return if self.optional {
                Ok(())
            } else {
                Err(format!("Discord always sends {name}"))
            };
        };

        if value.is_null() {
            return if self.nullable {
                Ok(())
            } else {
                Err(format!("Discord never sends null for {name}"))
            };
        }

        self.check_kind(value)?;

        let misfit = self
            .like
            .as_deref()
            .and_then(|like| like.split_once(' '))
            .and_then(|(method, path)| {
                body_misfits(method, path, &json!({ name: value }))
                    .into_iter()
                    .next()
            });

        misfit.map_or(Ok(()), |misfit| {
            Err(format!("{} {}", misfit.place, misfit.reason))
        })
    }

    fn check_kind(&self, value: &Value) -> Result<(), String> {
        let words = value.as_str();

        let (fits, wanted) = match self.kind {
            Holds::Text => (words.is_some(), "text"),
            Holds::Number => (value.is_u64(), "a whole number from 0"),
            Holds::Digits => (words.is_some_and(is_snowflake), "a number written as text"),
            Holds::Switch => (value.is_boolean(), "true or false"),
            Holds::Color => (
                value.as_u64().is_some_and(|color| color <= LARGEST_COLOR),
                "a colour",
            ),
            Holds::Moment => (words.is_some_and(is_moment), "a date and time"),
            Holds::Object => (value.is_object(), "an object"),
            Holds::List => (value.is_array(), "a list"),
            Holds::Roles => (is_list_of_ids(value), "a list of role IDs"),
            Holds::Category | Holds::Channel | Holds::Person => {
                (words.is_some_and(is_snowflake), "an ID")
            }
        };

        if !fits {
            return Err(format!("{} must be {wanted}", self.name));
        }

        match self.kind {
            Holds::Text => self.check_size(
                words.unwrap_or_default().chars().count() as u64,
                " characters",
            ),
            Holds::Number => self.check_size(value.as_u64().unwrap_or_default(), ""),
            _ => Ok(()),
        }
    }
}

fn set(object: &mut Value, name: &str, value: Option<Value>) {
    let Some(fields) = object.as_object_mut() else {
        return;
    };

    match value {
        Some(value) => fields.insert(name.to_owned(), value),
        None => fields.remove(name),
    };
}

fn replaced_by(before: &Value, after: &Value) -> Fields {
    let empty = Map::new();
    let before = before.as_object().unwrap_or(&empty);
    let after = after.as_object().unwrap_or(&empty);

    before
        .iter()
        .filter(|(name, value)| after.get(*name) != Some(value))
        .map(|(name, value)| (name.clone(), Some(value.clone())))
        .chain(
            after
                .keys()
                .filter(|name| !before.contains_key(*name))
                .map(|name| (name.clone(), None)),
        )
        .collect()
}

fn keep_colors_equal(role: &mut Value, changed: &str) {
    match changed {
        "color" if role["colors"].is_object() => {
            role["colors"]["primary_color"] = role["color"].clone();
        }
        "colors" if role["colors"]["primary_color"].is_u64() => {
            role["color"] = role["colors"]["primary_color"].clone();
        }
        _ => {}
    }
}

fn replace_person(object: &mut Value, list: &str, id: &str, user: &Value) {
    let people = object.get_mut(list).and_then(Value::as_array_mut);

    for person in people
        .into_iter()
        .flatten()
        .filter(|person| person["id"] == id)
    {
        *person = user.clone();
    }
}

fn shortened(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default();

    if line.chars().count() <= TITLE_LETTERS {
        line.to_owned()
    } else {
        format!("{}…", line.chars().take(TITLE_LETTERS).collect::<String>())
    }
}

fn mark_text(object: &mut Value, name: &str) {
    if let Some(shown) = object[name].as_str().filter(|shown| !shown.is_empty()) {
        object[name] = json!(format!("{shown}{MARK}"));
    }
}

fn marked(kind: ObjectKind, object: &Value) -> Value {
    let mut object = object.clone();

    let names: &[&str] = match kind {
        ObjectKind::User => &["username", "global_name"],
        ObjectKind::Member => &["nick"],
        ObjectKind::Channel => &["name", "topic"],
        ObjectKind::Role => &["name"],
        ObjectKind::Guild => &["name", "description"],
        ObjectKind::Message => &["content"],
    };

    for name in names {
        mark_text(&mut object, name);
    }

    if kind == ObjectKind::User || (kind == ObjectKind::Guild && object["icon"].is_string()) {
        let picture = if kind == ObjectKind::User {
            "avatar"
        } else {
            "icon"
        };

        object[picture] = json!(MARKED_PICTURE);
    }

    if let Some(color) = object["color"].as_u64().filter(|color| *color > 0) {
        object["color"] = json!(if color == 1 { 2 } else { color ^ 1 });
    }

    object
}

impl ObjectPlace {
    pub fn new(kind: ObjectKind, id: &str, within: &str) -> ObjectPlace {
        ObjectPlace {
            kind,
            id: id.to_owned(),
            within: within.to_owned(),
        }
    }
}

impl World {
    fn stored(&self, place: &ObjectPlace) -> Option<&Value> {
        let ObjectPlace { kind, id, within } = place;

        match kind {
            ObjectKind::Message => self.message(within, id),
            ObjectKind::User => self.users.get(id),
            ObjectKind::Member => self.guilds.get(within)?.members.get(id),
            ObjectKind::Role => self.guilds.get(within)?.roles.get(id),
            ObjectKind::Channel => self.channels.get(id),
            ObjectKind::Guild => self.guilds.get(id).map(|guild| &guild.properties),
        }
    }

    fn stored_mut(&mut self, place: &ObjectPlace) -> Option<&mut Value> {
        let ObjectPlace { kind, id, within } = place;

        match kind {
            ObjectKind::Message => self.message_mut(within, id),
            ObjectKind::User => self.users.get_mut(id),
            ObjectKind::Member => self.guilds.get_mut(within)?.members.get_mut(id),
            ObjectKind::Role => self.guilds.get_mut(within)?.roles.get_mut(id),
            ObjectKind::Channel => self.channels.get_mut(id),
            ObjectKind::Guild => self.guilds.get_mut(id).map(|guild| &mut guild.properties),
        }
    }

    /// Everything an object holds, with the fields it could hold.
    pub fn object(&self, place: &ObjectPlace) -> Option<Object> {
        let stored = self.stored(place)?;

        let shown = if place.kind == ObjectKind::Message {
            public(stored)
        } else {
            stored.clone()
        };

        let known = known_fields(place.kind);
        let mut fields: Vec<ObjectField> = known
            .iter()
            .filter(|field| {
                shown.get(&field.name).is_some() || (field.locked.is_none() && field.is_on(&shown))
            })
            .map(|field| ObjectField {
                name: field.name.clone(),
                holds: field.kind,
                value: shown[&field.name].clone(),
                present: shown.get(&field.name).is_some(),
                nullable: field.nullable,
                optional: field.optional,
                locked: field.locked.clone().or_else(|| {
                    (!field.is_on(&shown))
                        .then(|| "Discord does not use this in a channel of this kind.".to_owned())
                }),
                choices: self.choices(field.kind, place, &shown),
            })
            .collect();

        fields.extend(
            shown
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(name, _)| !known.iter().any(|field| field.name == **name))
                .map(|(name, value)| ObjectField {
                    name: name.clone(),
                    holds: holds_of(value),
                    value: value.clone(),
                    present: true,
                    nullable: false,
                    optional: false,
                    locked: Some(KEPT_BY_THE_SIMULATOR.to_owned()),
                    choices: Vec::new(),
                }),
        );

        Some(Object {
            place: place.clone(),
            title: self.object_title(place, stored),
            fields,
        })
    }

    fn object_title(&self, place: &ObjectPlace, stored: &Value) -> String {
        match place.kind {
            ObjectKind::Message => shortened(text(stored, "content")),
            ObjectKind::User | ObjectKind::Member => self.person(&place.id).name,
            ObjectKind::Role | ObjectKind::Channel | ObjectKind::Guild => {
                shortened(text(stored, "name"))
            }
        }
    }

    fn choices(&self, holds: Holds, place: &ObjectPlace, object: &Value) -> Vec<ObjectChoice> {
        let choice = |object: &Value| ObjectChoice {
            value: text(object, "id").to_owned(),
            label: text(object, "name").to_owned(),
        };

        let channels = |guild: &str, fits: &dyn Fn(&Value) -> bool| {
            self.channels
                .values()
                .filter(|channel| channel["guild_id"] == guild && fits(channel))
                .map(choice)
                .collect()
        };

        match holds {
            Holds::Roles => self
                .guilds
                .get(&place.within)
                .into_iter()
                .flat_map(|guild| guild.roles.values())
                .filter(|role| role["id"] != place.within.as_str())
                .map(choice)
                .collect(),
            Holds::Category => channels(text(object, "guild_id"), &|channel| {
                channel["type"] == CATEGORY
            }),
            Holds::Channel => channels(&place.id, &|channel| {
                channel["type"] != CATEGORY && !is_thread(channel)
            }),
            _ => Vec::new(),
        }
    }

    fn check_choice(
        &self,
        field: &Known,
        place: &ObjectPlace,
        value: &Value,
    ) -> Result<(), String> {
        let Some(object) = self.stored(place) else {
            return Ok(());
        };

        if field.kind == Holds::Person {
            let is_member = self
                .guilds
                .get(&place.id)
                .zip(value.as_str())
                .is_some_and(|(guild, user)| guild.members.contains_key(user));

            return if is_member {
                Ok(())
            } else {
                Err(format!("{} must be a member of this server", field.name))
            };
        }

        if !matches!(field.kind, Holds::Roles | Holds::Category | Holds::Channel) {
            return Ok(());
        }

        let choices = self.choices(field.kind, place, object);
        let single = std::slice::from_ref(value);
        let unknown = value
            .as_array()
            .map_or(single, Vec::as_slice)
            .iter()
            .find(|wanted| {
                !choices
                    .iter()
                    .any(|choice| **wanted == choice.value.as_str())
            });

        unknown.map_or(Ok(()), |unknown| {
            Err(format!(
                "{} names {unknown}, which this server doesn't have",
                field.name
            ))
        })
    }

    /// Changes one field of an object and tells the phone the way Discord would.
    ///
    /// # Errors
    ///
    /// Says why Discord could never send such an object.
    pub fn edit_object(
        &mut self,
        place: &ObjectPlace,
        name: &str,
        change: FieldChange,
    ) -> Result<ObjectEdit, String> {
        let before = self
            .stored(place)
            .cloned()
            .ok_or("This is no longer on the simulated Discord")?;
        let field = known_fields(place.kind)
            .iter()
            .find(|field| field.name == name && field.is_on(&before))
            .ok_or_else(|| format!("Discord has no {name} here to change"))?;
        let value = change.value();
        field.check(value.as_ref())?;

        if let Some(value) = &value
            && !value.is_null()
            && before.get(name) != Some(value)
        {
            self.check_choice(field, place, value)?;
        }

        let mut after = before.clone();
        set(&mut after, name, value);
        self.keep_consistent(place, name, &before, &mut after);

        let replaced = replaced_by(&before, &after);

        if !replaced.is_empty() {
            self.keep_object(place, after);
        }

        Ok(ObjectEdit {
            place: place.clone(),
            replaced,
        })
    }

    fn keep_consistent(
        &self,
        place: &ObjectPlace,
        changed: &str,
        before: &Value,
        after: &mut Value,
    ) {
        match place.kind {
            ObjectKind::Role => keep_colors_equal(after, changed),
            ObjectKind::Message if changed == "content" && before != after => {
                after["edited_timestamp"] = json!(ids::timestamp(self.now_ms));
                self.address_after_edit(after, before, &Value::Null);
                drop_unlinked(after, before);
            }
            _ => {}
        }
    }

    /// Puts back what an edit replaced, and answers whether the object still exists.
    pub fn undo_edit(&mut self, edit: &ObjectEdit) -> bool {
        let Some(mut object) = self.stored(&edit.place).cloned() else {
            return false;
        };

        for (name, value) in &edit.replaced {
            set(&mut object, name, value.clone());
        }

        self.keep_object(&edit.place, object);

        true
    }

    fn keep_object(&mut self, place: &ObjectPlace, object: Value) {
        let ObjectPlace { kind, id, within } = place;

        match kind {
            ObjectKind::Channel => {
                self.keep_channel(id, object);
                return;
            }
            ObjectKind::Role => {
                let _ = self.keep_role(within, "GUILD_ROLE_UPDATE", object);
                return;
            }
            _ => {}
        }

        let Some(stored) = self.stored_mut(place) else {
            return;
        };

        let was_pinned = stored["pinned"].clone();
        stored.clone_from(&object);

        match kind {
            ObjectKind::Message => {
                let event = self.delivered(&object);
                self.emit("MESSAGE_UPDATE", event);

                if was_pinned != object["pinned"] {
                    self.pins_changed(within);
                }

                self.await_preview(&object);
            }
            ObjectKind::User => self.user_changed(id, &object),
            ObjectKind::Member => {
                self.member_changed(within, id);
            }
            ObjectKind::Guild => self.emit("GUILD_UPDATE", object),
            ObjectKind::Channel | ObjectKind::Role => {}
        }
    }

    fn user_changed(&mut self, id: &str, user: &Value) {
        for message in self.messages.values_mut().flat_map(BTreeMap::values_mut) {
            if message["author"]["id"] == id {
                message["author"] = user.clone();
            }

            replace_person(message, "mentions", id, user);
        }

        for channel in self.channels.values_mut() {
            replace_person(channel, "recipients", id, user);
        }

        let guilds: Vec<String> = self
            .guilds
            .iter()
            .filter(|(_, guild)| guild.members.contains_key(id))
            .map(|(guild, _)| guild.clone())
            .collect();

        if id == self.me {
            self.emit("USER_UPDATE", user.clone());
        } else if guilds.is_empty() {
            let mut presence = self.presences.get(id).cloned().unwrap_or_else(
                || json!({ "status": "offline", "activities": [], "client_status": {} }),
            );
            presence["user"] = user.clone();
            self.emit("PRESENCE_UPDATE", presence);
        }

        for guild in guilds {
            self.member_changed(&guild, id);
        }
    }

    /// Drops what a message no longer holds, which an update can't tell, as loading the chat again would.
    pub fn forget_missing(&mut self, place: &ObjectPlace, truth: &World) -> Option<Row> {
        if place.kind != ObjectKind::Message {
            return None;
        }

        let kept = truth.stored(place)?.as_object()?;
        let message = self.stored_mut(place)?.as_object_mut()?;
        let before = message.len();
        message.retain(|name, _| kept.contains_key(name));

        (message.len() != before).then(|| self.message_row(&place.within, &place.id))
    }

    /// The objects an ID in the name of something on the screen belongs to, the closest first.
    pub fn objects_of(&self, id: &str, channel: &str) -> Vec<ObjectPlace> {
        let id = if id == astral_mirror::ME {
            &self.me
        } else {
            id
        };

        let place = |kind, id: &str, within: &str| ObjectPlace::new(kind, id, within);

        let within = std::iter::once(channel)
            .chain(self.messages.keys().map(String::as_str))
            .find(|channel| self.message(channel, id).is_some());

        if let Some((within, message)) =
            within.and_then(|within| Some((within, self.message(within, id)?)))
        {
            let guild = self.guild_of(within).unwrap_or_default();
            let mut found = vec![place(ObjectKind::Message, id, within)];
            found.extend(self.objects_of_person(text(&message["author"], "id"), &guild));
            found.extend(self.objects_of_channel(within));

            return found;
        }

        if self.users.contains_key(id) {
            let guild = self
                .guild_of(channel)
                .unwrap_or_else(|| SERVER_ID.to_owned());

            return self.objects_of_person(id, &guild);
        }

        if self.channels.contains_key(id) {
            return self.objects_of_channel(id);
        }

        if self.guilds.contains_key(id) {
            return vec![place(ObjectKind::Guild, id, "")];
        }

        self.guilds
            .iter()
            .find(|(_, guild)| guild.roles.contains_key(id))
            .map(|(guild, _)| {
                vec![
                    place(ObjectKind::Role, id, guild),
                    place(ObjectKind::Guild, guild, ""),
                ]
            })
            .unwrap_or_default()
    }

    fn objects_of_person(&self, user: &str, guild: &str) -> Vec<ObjectPlace> {
        let mut found = Vec::new();

        if self.users.contains_key(user) {
            found.push(ObjectPlace::new(ObjectKind::User, user, ""));
        }

        let member = self
            .guilds
            .get(guild)
            .and_then(|guild| guild.members.get(user));

        if let Some(member) = member {
            found.push(ObjectPlace::new(ObjectKind::Member, user, guild));
            found.extend(
                member["roles"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|role| ObjectPlace::new(ObjectKind::Role, role, guild)),
            );
        }

        found
    }

    pub fn objects_of_channel(&self, channel: &str) -> Vec<ObjectPlace> {
        let Some(found) = self.channels.get(channel) else {
            return Vec::new();
        };

        let guild = text(found, "guild_id");
        let mut objects = vec![ObjectPlace::new(ObjectKind::Channel, channel, "")];

        if self.guilds.contains_key(guild) {
            objects.push(ObjectPlace::new(ObjectKind::Guild, guild, ""));
        }

        objects
    }

    /// Changes everything a screen shows of an object without anyone seeing it, and answers what to put back.
    pub fn mark_object(&mut self, place: &ObjectPlace) -> Vec<(ObjectPlace, Value)> {
        let mut places = match place.kind {
            ObjectKind::User | ObjectKind::Member => {
                std::iter::once(ObjectPlace::new(ObjectKind::User, &place.id, ""))
                    .chain(
                        self.guilds
                            .keys()
                            .map(|guild| ObjectPlace::new(ObjectKind::Member, &place.id, guild)),
                    )
                    .collect()
            }
            _ => vec![place.clone()],
        };

        if let Some(direct) = self
            .channels
            .get(&place.id)
            .filter(|channel| is_private(channel) && text(channel, "name").is_empty())
        {
            places = direct["recipient_ids"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|person| ObjectPlace::new(ObjectKind::User, person, ""))
                .collect();
        }

        places
            .into_iter()
            .filter_map(|place| {
                let stored = self.stored_mut(&place)?;
                let marked = marked(place.kind, stored);

                Some((place, std::mem::replace(stored, marked)))
            })
            .collect()
    }

    pub fn unmark(&mut self, replaced: Vec<(ObjectPlace, Value)>) {
        for (place, before) in replaced {
            if let Some(stored) = self.stored_mut(&place) {
                *stored = before;
            }
        }
    }
}
