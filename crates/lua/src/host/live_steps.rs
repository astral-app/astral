use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use serde_json::{Map, Value, json};
use sonic_rs::{JsonValueTrait, PointerTree};

use crate::enums::{LiveSource, Relationship};

const DIRECT: u64 = 1;
const GROUP: u64 = 3;

const RELATIONSHIP_FIELDS: [&str; 7] = [
    "id",
    "user_id",
    "type",
    "nickname",
    "since",
    "user_ignored",
    "user",
];

const SERVER_FIELDS: [&str; 5] = ["id", "name", "icon", "owner_id", "properties"];

const CHANNEL_FIELDS: [&str; 10] = [
    "id",
    "guild_id",
    "type",
    "name",
    "icon",
    "owner_id",
    "recipient_ids",
    "recipients",
    "is_message_request",
    "is_spam",
];

const USER_FIELDS: [&str; 5] = ["id", "username", "global_name", "avatar", "bot"];

pub type Fields = Map<String, Value>;

/// One thing Discord said about the rows of a source. A field that is null in a row is taken away.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Put(String, Fields),
    Remove(String, Fields),
    Joined(String, String),
    Left(String, String),
    /// Every row there is, unless `more` come in a later event.
    Everything {
        rows: Vec<(String, Fields)>,
        more: bool,
    },
    Rest(Vec<(String, Fields)>),
}

pub type Steps = Vec<(LiveSource, Step)>;

/// How a person is found when an event names only the id.
pub type FindPerson<'a> = &'a dyn Fn(&str) -> Option<Value>;

fn tree(fields: &[&'static str]) -> PointerTree {
    let mut tree = PointerTree::new();

    for field in fields {
        tree.add_path([*field]);
    }

    tree
}

/// Discord's store and its events say in different ways that something is not set.
pub fn unset(value: Value) -> Value {
    if value == "" { Value::Null } else { value }
}

/// Reads a few fields of an object that may hold a whole server beside them.
fn read(object: &str, names: &[&'static str], tree: &PointerTree) -> Option<Fields> {
    let found = sonic_rs::get_many(object, tree).ok()?;
    let mut fields = Fields::new();

    for (name, value) in names.iter().zip(found) {
        if let Some(value) = value {
            fields.insert(
                (*name).to_owned(),
                unset(serde_json::from_str(value.as_raw_str()).ok()?),
            );
        }
    }

    Some(fields)
}

fn text<'a>(fields: &'a Fields, name: &str) -> Option<&'a str> {
    fields.get(name).and_then(Value::as_str)
}

fn person(user: &Value) -> Value {
    USER_FIELDS
        .iter()
        .filter_map(|name| Some(((*name).to_owned(), unset(user.get(*name)?.clone()))))
        .map(|(name, value)| {
            let is_set = value != false;
            (name, if is_set { value } else { Value::Null })
        })
        .collect::<Fields>()
        .into()
}

fn relationship(object: &str, find: FindPerson) -> Option<(String, Fields)> {
    static TREE: LazyLock<PointerTree> = LazyLock::new(|| tree(&RELATIONSHIP_FIELDS));

    let mut fields = read(object, &RELATIONSHIP_FIELDS, &TREE)?;
    let id = text(&fields, "id")
        .or_else(|| text(&fields, "user_id"))
        .or_else(|| fields.get("user")?["id"].as_str())?
        .to_owned();
    fields.remove("user_id");
    fields.insert("id".to_owned(), json!(id));

    if let Some(kind) = fields.remove("type") {
        let kind = kind.as_i64().and_then(Relationship::from_discord);
        fields.insert("type".to_owned(), json!(kind.map(Relationship::value)));
    }

    match fields.remove("user").or_else(|| find(&id)) {
        Some(user) if user.is_object() => {
            fields.insert("user".to_owned(), person(&user));
        }
        _ => {}
    }

    Some((id, fields))
}

fn server(object: &str) -> Option<(String, Fields)> {
    static TREE: LazyLock<PointerTree> = LazyLock::new(|| tree(&SERVER_FIELDS));

    let mut fields = read(object, &SERVER_FIELDS, &TREE)?;
    let id = text(&fields, "id")?.to_owned();

    if let Some(Value::Object(properties)) = fields.remove("properties") {
        for name in ["name", "icon", "owner_id"] {
            if let Some(value) = properties.get(name) {
                fields.insert(name.to_owned(), unset(value.clone()));
            }
        }
    }

    Some((id, fields))
}

fn channel(object: &str) -> Option<(String, Fields)> {
    static TREE: LazyLock<PointerTree> = LazyLock::new(|| tree(&CHANNEL_FIELDS));

    let mut fields = read(object, &CHANNEL_FIELDS, &TREE)?;
    let id = text(&fields, "id")?.to_owned();
    let is_private = matches!(
        fields.get("type").and_then(Value::as_u64),
        Some(DIRECT | GROUP)
    );

    if !is_private || text(&fields, "guild_id").is_some_and(|guild| guild != "0") {
        return None;
    }

    fields.remove("guild_id");

    if let Some(Value::Array(people)) = fields.remove("recipients") {
        let ids: Vec<&Value> = people
            .iter()
            .map(|person| person.get("id").unwrap_or(person))
            .collect();
        fields.insert("recipient_ids".to_owned(), json!(ids));
    }

    Some((id, fields))
}

fn each<'a>(
    list: Option<&'a str>,
    mut read: impl FnMut(&str) -> Option<(String, Fields)> + 'a,
) -> Vec<(String, Fields)> {
    sonic_rs::to_array_iter(list.unwrap_or("[]"))
        .filter_map(Result::ok)
        .filter_map(|object| read(object.as_raw_str()))
        .collect()
}

fn list<'a>(data: &'a str, name: &str) -> Option<&'a str> {
    let found = sonic_rs::get(data, [name]).ok()?;

    if !found.is_array() {
        return None;
    }

    let start = found.as_raw_str().as_ptr().addr() - data.as_ptr().addr();

    data.get(start..start + found.as_raw_str().len())
}

fn everything(data: &str) -> Steps {
    let people: BTreeMap<String, Value> =
        sonic_rs::to_array_iter(list(data, "users").unwrap_or("[]"))
            .filter_map(Result::ok)
            .filter_map(|user| {
                let user: Value = serde_json::from_str(user.as_raw_str()).ok()?;
                Some((user["id"].as_str()?.to_owned(), user))
            })
            .collect();
    let find = |id: &str| people.get(id).cloned();
    let mut steps = Steps::new();

    let mut add = |source, name, more, read: &dyn Fn(&str) -> Option<(String, Fields)>| {
        if let Some(found) = list(data, name) {
            let rows = each(Some(found), read);
            steps.push((source, Step::Everything { rows, more }));
        }
    };

    add(LiveSource::Relationships, "relationships", false, &|row| {
        relationship(row, &find)
    });
    add(LiveSource::Servers, "guilds", false, &server);
    add(
        LiveSource::PrivateChannels,
        "private_channels",
        true,
        &channel,
    );

    steps
}

fn gone_for_now(server: &str) -> bool {
    sonic_rs::get(server, ["unavailable"]).is_ok_and(|flag| flag.is_true())
}

fn named(object: &str, id: &str) -> Option<String> {
    sonic_rs::get(object, [id])
        .ok()?
        .as_str()
        .map(str::to_owned)
}

fn recipient(data: &str, step: fn(String, String) -> Step) -> Option<Step> {
    let person = sonic_rs::get(data, ["user", "id"])
        .ok()
        .and_then(|id| id.as_str().map(str::to_owned))
        .or_else(|| named(data, "user_id"))?;

    Some(step(named(data, "channel_id")?, person))
}

/// The server Discord opens in, which it sends before the list of the others.
pub fn read_first(message: &[u8]) -> Option<(String, Fields)> {
    let message = core::str::from_utf8(message).ok()?;

    server(sonic_rs::get(message, ["d"]).ok()?.as_raw_str())
}

/// Adds the server Discord sent first to the list that leaves it out.
pub fn add_first(steps: &mut Steps, (id, fields): (String, Fields)) {
    for (source, step) in steps {
        if let (LiveSource::Servers, Step::Everything { rows, .. }) = (source, step)
            && rows.iter().all(|(listed, _)| *listed != id)
        {
            rows.push((id.clone(), fields.clone()));
        }
    }
}

/// What an event says about relationships, servers and private channels.
pub fn read_event(kind: &str, message: &[u8], find: FindPerson) -> Steps {
    let Some(data) = core::str::from_utf8(message)
        .ok()
        .and_then(|message| sonic_rs::get(message, ["d"]).ok())
    else {
        return Steps::new();
    };

    let data = data.as_raw_str();
    let put = |(id, fields)| Step::Put(id, fields);
    let remove = |(id, fields)| Step::Remove(id, fields);

    let step = match kind {
        "READY" => return everything(data),
        "READY_SUPPLEMENTAL" => Some((
            LiveSource::PrivateChannels,
            Step::Rest(each(list(data, "lazy_private_channels"), channel)),
        )),
        "RELATIONSHIP_ADD" | "RELATIONSHIP_UPDATE" => {
            relationship(data, find).map(|row| (LiveSource::Relationships, put(row)))
        }
        "RELATIONSHIP_REMOVE" => {
            relationship(data, find).map(|row| (LiveSource::Relationships, remove(row)))
        }
        "GUILD_CREATE" | "GUILD_UPDATE" => server(data).map(|row| (LiveSource::Servers, put(row))),
        "GUILD_DELETE" => server(data).map(|row| {
            let is_outage = gone_for_now(data);
            (
                LiveSource::Servers,
                if is_outage { put(row) } else { remove(row) },
            )
        }),
        "CHANNEL_CREATE" | "CHANNEL_UPDATE" => {
            channel(data).map(|row| (LiveSource::PrivateChannels, put(row)))
        }
        "CHANNEL_DELETE" => channel(data).map(|row| (LiveSource::PrivateChannels, remove(row))),
        "CHANNEL_RECIPIENT_ADD" => {
            recipient(data, Step::Joined).map(|step| (LiveSource::PrivateChannels, step))
        }
        "CHANNEL_RECIPIENT_REMOVE" => {
            recipient(data, Step::Left).map(|step| (LiveSource::PrivateChannels, step))
        }
        _ => None,
    };

    step.into_iter().collect()
}

/// Reads a record from Discord's own store.
pub fn read_stored(
    source: LiveSource,
    record: &Value,
    find: FindPerson,
) -> Option<(String, Fields)> {
    let record = record.to_string();

    match source {
        LiveSource::Relationships => relationship(&record, find),
        LiveSource::Servers => server(&record),
        LiveSource::PrivateChannels => channel(&record).map(|(id, mut fields)| {
            if fields.get("recipient_ids") == Some(&json!([])) {
                fields.remove("recipient_ids");
            }

            (id, fields)
        }),
    }
}

/// What happened to the rows someone sees.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub added: Vec<Value>,
    pub changed: Vec<Value>,
    pub removed: Vec<Value>,
    /// Whether it happened while astral did not listen.
    pub away: bool,
    /// Whether the rows started over, so that added holds all of them.
    pub fresh: bool,
    /// Whether rows came or went that only Discord's store had, which is no news.
    pub is_corrected: bool,
}

impl Change {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty()
            && self.changed.is_empty()
            && self.removed.is_empty()
            && !self.fresh
            && !self.is_corrected
    }
}

/// Where a row is known from. Discord's store can hold a server that was left long ago.
#[derive(Clone, Copy, PartialEq)]
enum Source {
    /// Discord named it in a list or an event.
    Named,
    /// Only the store had it, and it was among the first rows someone was told.
    Told,
    /// Only the store had it, and nobody was told.
    Untold,
}

struct Row {
    fields: Fields,
    is_shown: bool,
    source: Source,
}

/// Marks a remembered row that only Discord's store had.
const FROM_STORE: &str = "from_store";

/// Whether everything that was known still holds. Fields that nobody knew before do not count.
fn agrees(known: &Fields, now: &Fields) -> bool {
    known
        .iter()
        .all(|(name, value)| match (value, now.get(name)) {
            (Value::Object(known), Some(Value::Object(now))) => agrees(known, now),
            (value, now) => now == Some(value),
        })
}

/// Puts what is known now over what was known. A field that is null is taken away.
fn merge(into: &mut Fields, from: Fields) {
    for (name, value) in from {
        match (into.get_mut(&name), value) {
            (_, Value::Null) => {
                into.remove(&name);
            }
            (Some(Value::Object(known)), Value::Object(now)) => merge(known, now),
            (_, Value::Object(now)) => {
                let mut known = Fields::new();
                merge(&mut known, now);
                into.insert(name, known.into());
            }
            (_, value) => {
                into.insert(name, value);
            }
        }
    }
}

/// The rows of one source for one account, of which `shows` picks the ones someone sees.
#[derive(Default)]
pub struct Rows {
    account: String,
    known: BTreeMap<String, Row>,
    /// The ids Discord named since it began to list everything, until the list is complete.
    listed: Option<BTreeSet<String>>,
    is_fresh: bool,
    /// Whether changes are news about the time between two starts, so that a mistake of the store is not told.
    are_news: bool,
}

pub type Shows<'a> = &'a mut dyn FnMut(&Value) -> bool;

impl Rows {
    /// Starts from the rows someone saw last, or from nothing.
    pub fn new(account: &str, remembered: Option<&Value>) -> Self {
        let known = remembered
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(id, row)| {
                let mut fields = row.as_object()?.clone();
                let source = if fields.remove(FROM_STORE).is_some() {
                    Source::Told
                } else {
                    Source::Named
                };

                Some((
                    id.clone(),
                    Row {
                        fields,
                        is_shown: true,
                        source,
                    },
                ))
            })
            .collect();

        Self {
            account: account.to_owned(),
            known,
            listed: None,
            is_fresh: remembered.is_none(),
            are_news: false,
        }
    }

    pub fn as_news(self, are_news: bool) -> Self {
        Self { are_news, ..self }
    }

    pub fn account(&self) -> &str {
        &self.account
    }

    pub fn count(&self) -> usize {
        self.known.values().filter(|row| row.is_shown).count()
    }

    pub fn row(&self, id: &str) -> Option<Value> {
        self.known
            .get(id)
            .filter(|row| row.is_shown)
            .map(|row| row.fields.clone().into())
    }

    pub fn all(&self) -> Vec<Value> {
        self.known
            .values()
            .filter(|row| row.is_shown)
            .map(|row| row.fields.clone().into())
            .collect()
    }

    pub fn to_remember(&self) -> Value {
        self.known
            .iter()
            .filter(|(_, row)| row.is_shown && row.source != Source::Untold)
            .map(|(id, row)| {
                let mut fields = row.fields.clone();

                if row.source == Source::Told {
                    fields.insert(FROM_STORE.to_owned(), json!(true));
                }

                (id.clone(), Value::Object(fields))
            })
            .collect::<Fields>()
            .into()
    }

    /// Fills the rows from Discord's own store, which can miss some and hold others that are gone.
    /// Nothing is taken away, and a row it adds to remembered ones is no news before Discord names it.
    pub fn fill(&mut self, rows: Vec<(String, Fields)>, shows: Shows) -> Change {
        let mut change = Change {
            away: true,
            ..Change::default()
        };
        let source = if self.is_fresh || !self.are_news {
            Source::Told
        } else {
            Source::Untold
        };

        for (id, fields) in rows {
            self.put_from(source, id, fields, shows, &mut change);
        }

        self.settle(&mut change);

        change
    }

    fn settle(&mut self, change: &mut Change) {
        change.fresh = core::mem::take(&mut self.is_fresh);
    }

    pub fn apply(&mut self, step: Step, shows: Shows) -> Change {
        let mut change = Change::default();

        match step {
            Step::Put(id, fields) => self.put(id, fields, shows, &mut change),
            Step::Remove(id, fields) => self.remove(&id, fields, &mut change),
            Step::Joined(channel, person) => {
                self.with_people(channel, shows, &mut change, |people| {
                    if !people.contains(&json!(person)) {
                        people.push(json!(person));
                    }
                });
            }
            Step::Left(channel, person) if person == self.account => {
                self.remove(&channel, Fields::new(), &mut change);
            }
            Step::Left(channel, person) => {
                self.with_people(channel, shows, &mut change, |people| {
                    people.retain(|known| *known != person);
                });
            }
            Step::Everything { rows, more } => {
                change.away = true;
                self.listed = Some(BTreeSet::new());

                for (id, fields) in rows {
                    self.put(id, fields, shows, &mut change);
                }

                if more {
                    self.settle(&mut change);
                } else {
                    self.finish(&mut change);
                }
            }
            Step::Rest(rows) => {
                change.away = true;

                for (id, fields) in rows {
                    self.put(id, fields, shows, &mut change);
                }

                self.finish(&mut change);
            }
        }

        change
    }

    fn finish(&mut self, change: &mut Change) {
        self.settle(change);

        let Some(listed) = self.listed.take() else {
            return;
        };

        let gone: Vec<String> = self
            .known
            .keys()
            .filter(|id| !listed.contains(*id))
            .cloned()
            .collect();

        for id in gone {
            self.take_away(&id, Fields::new(), false, change);
        }
    }

    fn with_people(
        &mut self,
        channel: String,
        shows: Shows,
        change: &mut Change,
        edit: impl FnOnce(&mut Vec<Value>),
    ) {
        let Some(row) = self.known.get(&channel) else {
            return;
        };

        let mut people = row
            .fields
            .get("recipient_ids")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        edit(&mut people);
        let fields = Fields::from_iter([("recipient_ids".to_owned(), json!(people))]);
        self.put(channel, fields, shows, change);
    }

    fn put(&mut self, id: String, fields: Fields, shows: Shows, change: &mut Change) {
        self.put_from(Source::Named, id, fields, shows, change);
    }

    fn put_from(
        &mut self,
        source: Source,
        id: String,
        fields: Fields,
        shows: Shows,
        change: &mut Change,
    ) {
        if let Some(listed) = &mut self.listed {
            listed.insert(id.clone());
        }

        let before = self.known.remove(&id);
        let source = match &before {
            Some(row) if source != Source::Named => row.source,
            _ => source,
        };
        let was_told = before
            .as_ref()
            .is_some_and(|row| row.is_shown && row.source != Source::Untold);
        let mut row = before
            .as_ref()
            .map(|row| row.fields.clone())
            .unwrap_or_default();
        merge(&mut row, fields);

        let is_same = before.as_ref().is_some_and(|before| before.fields == row);
        let only_adds = before
            .as_ref()
            .is_some_and(|before| before.source != Source::Named && agrees(&before.fields, &row));
        let shown = Value::Object(row);
        let is_shown = shows(&shown);

        match (was_told, is_shown) {
            (false, true) if source == Source::Untold => change.is_corrected |= !is_same,
            (false, true) => change.added.push(shown.clone()),
            (true, false) => change.removed.push(shown.clone()),
            (true, true) if only_adds => change.is_corrected |= !is_same,
            (true, true) if !is_same => change.changed.push(shown.clone()),
            _ => {}
        }

        if let Value::Object(fields) = shown {
            self.known.insert(
                id,
                Row {
                    fields,
                    is_shown,
                    source,
                },
            );
        }
    }

    fn remove(&mut self, id: &str, fields: Fields, change: &mut Change) {
        self.take_away(id, fields, true, change);
    }

    /// Takes a row away. One that only the store had goes quietly, unless an event says that it went.
    fn take_away(&mut self, id: &str, fields: Fields, was_named: bool, change: &mut Change) {
        if let Some(listed) = &mut self.listed {
            listed.remove(id);
        }

        let Some(row) = self.known.remove(id).filter(|row| row.is_shown) else {
            return;
        };

        if self.are_news && row.source != Source::Named && !was_named {
            change.is_corrected = true;
            return;
        }

        let mut last = row.fields;
        merge(
            &mut last,
            fields
                .into_iter()
                .filter(|(_, value)| !value.is_null())
                .collect(),
        );
        change.removed.push(last.into());
    }
}
