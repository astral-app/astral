use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, SystemTime};

use serde_json::{Map, Value, json};

use astral_base::sqlite_api::{self as sqlite, Database};

use crate::guild_index::GuildIndex;
use crate::missing::Missing;
use crate::record_cache::RecordCache;

const MISS_RETRIES: u8 = 8;
const MISS_TRACKED: usize = 1024;

#[cfg_attr(target_os = "wasi", allow(dead_code))]
const MISS_RETRY_INTERVAL: Duration = Duration::from_millis(1500);

const ADMINISTRATOR: u64 = 1 << 3;
const ALL_PERMISSIONS: u64 = u64::MAX >> 11;
const RELATIONSHIP_BLOCKED: i64 = 2;
const TIMESTAMP_PREFIX: usize = 19;

#[derive(Default)]
struct State {
    data_directory: String,
    current_user_id: Option<String>,
    database: Option<Database>,
    cache: RecordCache,
    misses: HashMap<String, u8>,
    missing: Missing,
}

static RETRY_PENDING: AtomicBool = AtomicBool::new(false);

#[cfg_attr(target_os = "wasi", allow(dead_code))]
const MOST_DOUBLINGS: u32 = 4;

#[cfg_attr(target_os = "wasi", allow(dead_code))]
static RETRIES_IN_A_ROW: AtomicU32 = AtomicU32::new(0);

#[cfg_attr(target_os = "wasi", allow(dead_code))]
static RETRY_LOOP: OnceLock<std::thread::Thread> = OnceLock::new();

static RETRY: OnceLock<fn(&Missing)> = OnceLock::new();

pub fn on_retry(retry: fn(&Missing)) {
    let _ = RETRY.set(retry);
}

const PREFETCH_LIMIT: usize = 64;

const GUILD_LIST_QUERY: &str = "SELECT k, json_extract(v, '$.properties.name') FROM guilds \
     WHERE json_type(v, '$.properties') = 'object' ORDER BY k LIMIT 512";

const GUILD_FIELDS: [&str; 4] = ["properties", "roles", "emojis", "stickers"];

const MEMBER_FIELDS: [&str; 6] = [
    "roles",
    "nick",
    "joined_at",
    "avatar",
    "communication_disabled_until",
    "flags",
];

const USER_FIELDS: [&str; 6] = [
    "avatar",
    "username",
    "global_name",
    "avatar_decoration_data",
    "primary_guild",
    "premium_type",
];

fn request_miss_retry() {
    RETRY_PENDING.store(true, Ordering::Release);

    #[cfg(not(target_os = "wasi"))]
    RETRY_LOOP
        .get_or_init(|| {
            std::thread::spawn(|| {
                astral_base::thread_priority::lower_current(
                    astral_base::thread_priority::Priority::Utility,
                );
                retry_misses_when_pending();
            })
            .thread()
            .clone()
        })
        .unpark();
}

fn intervals_to_wait(retries: u32) -> u32 {
    1 << retries.min(MOST_DOUBLINGS)
}

/// Waits twice as long each time, as a retry draws parts of the screen again. Something newly missing starts over.
#[cfg(not(target_os = "wasi"))]
fn wait_for_retry() {
    let mut waited = 0;

    while waited < intervals_to_wait(RETRIES_IN_A_ROW.load(Ordering::Acquire)) {
        std::thread::sleep(MISS_RETRY_INTERVAL);
        waited += 1;
    }
}

#[cfg(not(target_os = "wasi"))]
fn retry_misses_when_pending() {
    loop {
        while !RETRY_PENDING.load(Ordering::Acquire) {
            std::thread::park();
        }

        wait_for_retry();
        RETRIES_IN_A_ROW.fetch_add(1, Ordering::AcqRel);

        if RETRY_PENDING.swap(false, Ordering::AcqRel)
            && let Some(retry) = RETRY.get()
        {
            retry(&take_missing());
        }
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn locked() -> MutexGuard<'static, Option<State>> {
    STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn with<T>(work: impl FnOnce(&mut State) -> T) -> T {
    let mut guard = locked();

    work(guard.get_or_insert_with(State::default))
}

pub fn snowflake(value: &str) -> bool {
    (15..=20).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn key(id: &str) -> String {
    format!("{}{id}", "0".repeat(20 - id.len().min(20)))
}

pub(crate) fn unpadded(value: &str) -> String {
    let trimmed = value.trim_start_matches('0');

    if trimmed.is_empty() && !value.is_empty() {
        "0".into()
    } else {
        trimmed.into()
    }
}

const CHANNEL_KEYS: &str =
    "SELECT '00000000000000000000:' || ?1 UNION ALL SELECT k || ':' || ?1 FROM guilds";

fn channel_by_key(columns: &str) -> String {
    format!("SELECT {columns} FROM channels WHERE k IN ({CHANNEL_KEYS}) LIMIT 1")
}

fn channel_by_scan(columns: &str) -> String {
    format!("SELECT {columns} FROM channels WHERE k LIKE '%:' || ?1 LIMIT 1")
}

fn first_part(value: &str) -> &str {
    value.split(':').next().unwrap_or(value)
}

fn last_part(value: &str) -> &str {
    value.rsplit(':').next().unwrap_or(value)
}

fn fields_query(table: &str, filter: &str, fields: &[&str]) -> String {
    let pairs: Vec<String> = fields
        .iter()
        .map(|field| format!("'{field}', json_extract(v, '$.{field}')"))
        .collect();
    format!(
        "SELECT json_object({}) FROM {table} WHERE {filter}",
        pairs.join(", ")
    )
}

fn member_from(user_id: &str, record: &Value) -> Value {
    let roles: Vec<Value> = array(record, "roles")
        .iter()
        .filter(|role| role.is_string())
        .cloned()
        .collect();
    let mut found = Map::new();
    found.insert("user_id".into(), json!(user_id));
    found.insert("roles".into(), Value::Array(roles));
    found.insert("nick".into(), string_or(record, "nick", ""));
    copy_strings(
        record,
        &mut found,
        &["joined_at", "avatar", "communication_disabled_until"],
    );

    if let Some(flags) = record
        .get("flags")
        .filter(|flags| flags.is_i64() || flags.is_u64())
    {
        found.insert("flags".into(), flags.clone());
    }

    Value::Object(found)
}

fn user_from(user_id: &str, record: &Value) -> Value {
    let mut found = Map::new();
    found.insert("id".into(), json!(user_id));
    copy_strings(record, &mut found, &["avatar", "username", "global_name"]);

    for field in ["avatar_decoration_data", "primary_guild"] {
        if let Some(value) = record.get(field).filter(|value| value.is_object()) {
            found.insert(field.into(), value.clone());
        }
    }

    if let Some(premium) = record.get("premium_type").filter(|value| value.is_u64()) {
        found.insert("premium_type".into(), premium.clone());
    }

    Value::Object(found)
}

fn string_field(object: &Value, name: &str) -> Option<String> {
    object.get(name).and_then(Value::as_str).map(str::to_owned)
}

fn string_or(object: &Value, name: &str, fallback: &str) -> Value {
    Value::String(string_field(object, name).unwrap_or_else(|| fallback.to_owned()))
}

fn copy_strings(from: &Value, to: &mut Map<String, Value>, fields: &[&str]) {
    for field in fields {
        if let Some(value) = from.get(*field).filter(|value| value.is_string()) {
            to.insert((*field).to_owned(), value.clone());
        }
    }
}

fn array<'a>(object: &'a Value, name: &str) -> &'a [Value] {
    object
        .get(name)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

fn number_field(object: &Value, name: &str) -> Value {
    object
        .get(name)
        .filter(|value| value.is_number())
        .cloned()
        .unwrap_or(json!(0))
}

fn role_colors(role: &Value) -> Value {
    let mut stops = Map::new();

    if let Some(colors) = role.get("colors").filter(|colors| colors.is_object()) {
        for name in ["primary_color", "secondary_color", "tertiary_color"] {
            if let Some(value) = colors.get(name).filter(|value| value.is_number()) {
                stops.insert(name.into(), value.clone());
            }
        }
    }

    if !stops.contains_key("primary_color")
        && let Some(color) = role.get("color").filter(|value| value.is_number())
    {
        stops.insert("primary_color".into(), color.clone());
    }

    Value::Object(stops)
}

fn bits(value: Option<&Value>) -> u64 {
    let Some(text) = value.and_then(Value::as_str) else {
        return 0;
    };

    let text = text.trim_start();
    let end = text
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(text.len());

    text[..end].parse().unwrap_or(0)
}

pub(crate) fn parsed(text: Option<Vec<u8>>, object: bool) -> Option<Value> {
    let value: Value = serde_json::from_slice(&text?).ok()?;

    let shaped = if object {
        value.is_object()
    } else {
        value.is_array()
    };

    shaped.then_some(value)
}

fn newest_store(directory: &str) -> Option<PathBuf> {
    let mut newest: Option<(SystemTime, PathBuf)> = None;

    for account in std::fs::read_dir(PathBuf::from(directory).join("store"))
        .ok()?
        .flatten()
    {
        let path = account.path().join("cache.sqlite");

        let Ok(modified) = std::fs::metadata(&path).and_then(|metadata| metadata.modified()) else {
            continue;
        };

        if newest.as_ref().is_none_or(|(time, _)| modified > *time) {
            newest = Some((modified, path));
        }
    }

    newest.map(|(_, path)| path)
}

/// Whether Discord reads its store with the same copy of SQLite as astral. Two copies in one app do not see each
/// other's locks: the second takes the index both share for a leftover and empties it, and the first then crashes.
const SHARES_SQLITE: bool = cfg!(target_os = "ios");

pub(crate) fn open_read_only(path: &Path) -> Option<Database> {
    open_store(path, SHARES_SQLITE)
}

fn open_store(path: &Path, shares_sqlite: bool) -> Option<Database> {
    let index = if shares_sqlite { "" } else { "&readonly_shm=1" };
    let database = Database::open(
        &format!("file:{}?mode=ro{index}", path.display()),
        sqlite::OPEN_READONLY | sqlite::OPEN_URI | sqlite::OPEN_NOMUTEX,
    )?;
    database.busy_timeout(50);
    Some(database)
}

fn without_stored_extras(mut record: Value) -> Value {
    if let Some(author) = record.get_mut("author").and_then(Value::as_object_mut) {
        for field in [
            "email",
            "phone",
            "mfa_enabled",
            "verified",
            "personal_connection_id",
        ] {
            author.remove(field);
        }
    }

    if let Some(object) = record.as_object_mut() {
        for field in ["edit_history", "deleted", "first_edit_timestamp"] {
            object.remove(field);
        }
    }

    record
}

impl State {
    fn store_path(&self) -> Option<PathBuf> {
        match self.current_user_id.as_deref() {
            Some(user_id) => Some(
                PathBuf::from(&self.data_directory)
                    .join("store")
                    .join(user_id)
                    .join("cache.sqlite"),
            ),
            None => newest_store(&self.data_directory),
        }
    }

    fn database(&mut self) -> Option<&Database> {
        if self.database.is_none() {
            let path = self.store_path()?;

            let database = open_read_only(&path)?;
            self.cache.clear();
            self.database = Some(database);
        }

        self.database.as_ref()
    }

    fn remember(&mut self, key: String, value: Option<Value>) -> Option<Arc<Value>> {
        self.note_lookup(&key, value.is_some());
        let value = value.map(Arc::new);
        self.cache.insert(key, value.clone().unwrap_or_default());

        value
    }

    fn note_lookup(&mut self, key: &str, found: bool) {
        if found {
            self.misses.remove(key);
            return;
        }

        if self.misses.len() >= MISS_TRACKED && !self.misses.contains_key(key) {
            return;
        }

        let attempts = self.misses.entry(key.to_owned()).or_insert(0);

        if *attempts >= MISS_RETRIES {
            return;
        }

        if *attempts == 0 {
            RETRIES_IN_A_ROW.store(0, Ordering::Release);
        }

        *attempts += 1;
        let is_last_attempt = *attempts >= MISS_RETRIES;
        self.missing.note(key, is_last_attempt);
        request_miss_retry();
    }

    fn hit(&mut self, key: &str) -> Option<Option<Arc<Value>>> {
        let value = self.cache.read(key)?;

        if value.is_null() {
            if self
                .misses
                .get(key)
                .is_some_and(|attempts| *attempts < MISS_RETRIES)
            {
                self.missing.note(key, false);
                request_miss_retry();
            }

            return Some(None);
        }

        Some(Some(value))
    }

    fn text_hit(&mut self, key: &str) -> Option<Option<String>> {
        self.hit(key)
            .map(|hit| hit.and_then(|value| value.as_str().map(str::to_owned)))
    }

    fn remember_text(&mut self, key: String, value: Option<String>) -> Option<String> {
        self.remember(key, value.clone().map(Value::String));

        value
    }

    fn column(&mut self, sql: &str, values: &[&[u8]]) -> Option<Vec<u8>> {
        let mut statement = self.database()?.prepare(sql, values);

        if statement.step() != sqlite::ROW {
            return None;
        }

        Some(statement.blob(0)).filter(|blob| !blob.is_empty())
    }

    fn column_text(&mut self, sql: &str, argument: &str) -> Option<String> {
        self.column(sql, &[argument.as_bytes()])
            .map(|blob| String::from_utf8_lossy(&blob).into_owned())
    }

    fn record(&mut self, sql: &str, argument: &str, object: bool) -> Option<Value> {
        parsed(self.column(sql, &[argument.as_bytes()]), object)
    }

    fn keyed_then_scanned(
        &mut self,
        keyed: &str,
        scanned: &str,
        argument: &str,
    ) -> Option<Vec<u8>> {
        self.column(keyed, &[argument.as_bytes()])
            .or_else(|| self.column(scanned, &[argument.as_bytes()]))
    }

    fn channel_column(&mut self, columns: &str, channel_id: &str) -> Option<Vec<u8>> {
        self.keyed_then_scanned(
            &channel_by_key(columns),
            &channel_by_scan(columns),
            &key(channel_id),
        )
    }

    fn invalidate(&mut self) {
        self.database = None;
        self.cache.clear();
        self.misses.clear();
    }

    fn set_data_directory(&mut self, directory: &str) {
        if self.data_directory == directory {
            return;
        }

        self.data_directory = directory.to_owned();
        self.current_user_id = None;
        self.invalidate();
    }

    fn set_current_user(&mut self, user_id: &str) {
        if self.current_user_id.as_deref() == Some(user_id) {
            return;
        }

        self.current_user_id = Some(user_id.to_owned());
        self.invalidate();
    }

    fn guild(&mut self, guild_id: &str) -> Option<Arc<Value>> {
        if !snowflake(guild_id) {
            return None;
        }

        let cache_key = format!("guild:{guild_id}");

        if let Some(hit) = self.hit(&cache_key) {
            return hit;
        }

        let record = self.record(
            &fields_query("guilds", "k = ?", &GUILD_FIELDS),
            &key(guild_id),
            true,
        );

        let Some(properties) = record
            .as_ref()
            .and_then(|record| record.get("properties"))
            .filter(|value| value.is_object())
        else {
            return self.remember(cache_key, None);
        };

        let record = record.as_ref().unwrap_or(&Value::Null);
        let mut roles = Map::new();

        for role in array(record, "roles") {
            let Some(id) = role.get("id").and_then(Value::as_str) else {
                continue;
            };

            let mut entry = Map::new();
            entry.insert("id".into(), json!(id));
            entry.insert("name".into(), string_or(role, "name", ""));
            entry.insert("permissions".into(), string_or(role, "permissions", "0"));
            entry.insert("color".into(), number_field(role, "color"));
            entry.insert("position".into(), number_field(role, "position"));
            entry.insert(
                "hoist".into(),
                json!(role.get("hoist").and_then(Value::as_bool).unwrap_or(false)),
            );
            entry.insert("colors".into(), role_colors(role));
            copy_strings(role, &mut entry, &["icon", "unicode_emoji"]);
            roles.insert(id.to_owned(), Value::Object(entry));
        }

        let found = json!({
            "id": guild_id,
            "name": string_or(properties, "name", ""),
            "owner_id": string_or(properties, "owner_id", ""),
            "icon": string_or(properties, "icon", ""),
            "roles": roles,
            "emojis": self.emojis_of(guild_id, record),
            "stickers": self.stickers_of(guild_id, record),
        });

        self.remember(cache_key, Some(found))
    }

    fn emojis_of(&mut self, guild_id: &str, record: &Value) -> Value {
        let embedded = guild_emojis(record);

        if embedded.as_array().is_some_and(|emojis| !emojis.is_empty()) {
            return embedded;
        }

        let listed = self.record(
            "SELECT v FROM guild_emojis WHERE k = ?",
            &key(guild_id),
            false,
        );
        guild_emojis(&json!({ "emojis": listed.unwrap_or_default() }))
    }

    fn stickers_of(&mut self, guild_id: &str, record: &Value) -> Value {
        let embedded = guild_stickers(record);

        if embedded
            .as_array()
            .is_some_and(|stickers| !stickers.is_empty())
        {
            return embedded;
        }

        let listed = self.record(
            "SELECT v FROM guild_stickers WHERE k = ?",
            &key(guild_id),
            false,
        );
        guild_stickers(&json!({ "stickers": listed.unwrap_or_default() }))
    }

    fn member(&mut self, guild_id: &str, user_id: &str) -> Option<Arc<Value>> {
        if !snowflake(guild_id) || !snowflake(user_id) {
            return None;
        }

        let cache_key = format!("member:{guild_id}:{user_id}");

        if let Some(hit) = self.hit(&cache_key) {
            return hit;
        }

        let Some(record) = self.record(
            &fields_query("members", "k = ?", &MEMBER_FIELDS),
            &format!("{}:{}", key(guild_id), key(user_id)),
            true,
        ) else {
            return self.remember(cache_key, None);
        };

        self.remember(cache_key, Some(member_from(user_id, &record)))
    }

    fn rows_in(&mut self, table: &str, fields: &[&str], keys: &[String]) -> Vec<(String, Value)> {
        let Some(database) = self.database() else {
            return Vec::new();
        };

        let placeholders = vec!["?"; keys.len()].join(", ");
        let sql = fields_query(table, &format!("k IN ({placeholders})"), fields).replacen(
            "SELECT json_object(",
            "SELECT k, json_object(",
            1,
        );
        let values: Vec<&[u8]> = keys.iter().map(String::as_bytes).collect();
        let mut statement = database.prepare(&sql, &values);
        let mut rows = Vec::new();

        while statement.step() == sqlite::ROW {
            let found_key = String::from_utf8_lossy(&statement.text(0)).into_owned();

            if let Some(record) = parsed(Some(statement.blob(1)), true) {
                rows.push((found_key, record));
            }
        }

        rows
    }

    fn uncached<'a>(&self, prefix: &str, ids: &'a [String]) -> Vec<&'a String> {
        let mut wanted: Vec<&String> = ids
            .iter()
            .filter(|id| snowflake(id) && !self.cache.holds(&format!("{prefix}{id}")))
            .collect();
        wanted.sort();
        wanted.dedup();
        wanted.truncate(PREFETCH_LIMIT);
        wanted
    }

    fn prefetch_users(&mut self, ids: &[String]) {
        let wanted = self.uncached("user:", ids);

        if wanted.is_empty() {
            return;
        }

        let keys: Vec<String> = wanted.iter().map(|id| key(id)).collect();

        for (found_key, record) in self.rows_in("users", &USER_FIELDS, &keys) {
            let user_id = unpadded(&found_key);
            let found = user_from(&user_id, &record);
            self.remember(format!("user:{user_id}"), Some(found));
        }
    }

    fn prefetch_members(&mut self, guild_id: &str, ids: &[String]) {
        if !snowflake(guild_id) {
            return;
        }

        let wanted = self.uncached(&format!("member:{guild_id}:"), ids);

        if wanted.is_empty() {
            return;
        }

        let guild_key = key(guild_id);
        let keys: Vec<String> = wanted
            .iter()
            .map(|id| format!("{guild_key}:{}", key(id)))
            .collect();

        for (found_key, record) in self.rows_in("members", &MEMBER_FIELDS, &keys) {
            let user_id = unpadded(last_part(&found_key));
            let found = member_from(&user_id, &record);
            self.remember(format!("member:{guild_id}:{user_id}"), Some(found));
        }
    }

    fn member_where(&mut self, sql: &str, guild_key: &str, name: &str) -> Option<String> {
        let pattern = format!("{guild_key}:%");
        let mut statement = self
            .database()?
            .prepare(sql, &[pattern.as_bytes(), name.as_bytes()]);

        if statement.step() != sqlite::ROW {
            return None;
        }

        let found = String::from_utf8_lossy(&statement.text(0)).into_owned();

        Some(unpadded(last_part(&found))).filter(|user| snowflake(user))
    }

    fn member_named(&mut self, guild_id: &str, name: &str) -> Option<String> {
        if !snowflake(guild_id) || name.is_empty() {
            return None;
        }

        let cache_key = format!("member-named:{guild_id}:{name}");

        if let Some(hit) = self.text_hit(&cache_key) {
            return hit;
        }

        let guild_key = key(guild_id);
        let user = self
            .member_where(
                "SELECT k FROM members WHERE k LIKE ? AND json_extract(v, '$.nick') = ? LIMIT 1",
                &guild_key,
                name,
            )
            .or_else(|| {
                self.member_where(
                    "SELECT m.k FROM members m JOIN users u ON u.k = substr(m.k, 22) WHERE m.k LIKE ? AND \
                     (json_extract(u.v, '$.global_name') = ?2 OR json_extract(u.v, '$.username') = ?2) LIMIT 1",
                    &guild_key,
                    name,
                )
            });

        self.remember_text(cache_key, user)
    }

    fn dm_recipient_named(&mut self, channel_id: &str, name: &str) -> Option<String> {
        if !snowflake(channel_id) || name.is_empty() {
            return None;
        }

        let record = parsed(self.channel_column("v", channel_id), true)?;
        let listed = array(&record, "recipient_ids")
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned);
        let embedded = array(&record, "recipients")
            .iter()
            .filter_map(|recipient| recipient.get("id").and_then(Value::as_str))
            .map(str::to_owned);
        let recipients: Vec<String> = listed.chain(embedded).collect();

        recipients.into_iter().find(|id| {
            self.user(id).is_some_and(|user| {
                ["global_name", "username"]
                    .iter()
                    .any(|field| user.get(*field).and_then(Value::as_str) == Some(name))
            })
        })
    }

    fn owner_of(&mut self, cache_key: String, queries: &[&str], id: &str) -> Option<String> {
        if !snowflake(id) {
            return None;
        }

        if let Some(hit) = self.text_hit(&cache_key) {
            return hit;
        }

        let owner = queries
            .iter()
            .find_map(|sql| self.column(sql, &[key(id).as_bytes()]))
            .map(|row| unpadded(first_part(&String::from_utf8_lossy(&row))))
            .filter(|owner| snowflake(owner));

        self.remember_text(cache_key, owner)
    }

    fn channel_guild(&mut self, channel_id: &str) -> Option<String> {
        self.owner_of(
            format!("channel:{channel_id}"),
            &[&channel_by_key("k"), &channel_by_scan("k")],
            channel_id,
        )
    }

    fn channel_name(&mut self, channel_id: &str) -> Option<String> {
        if !snowflake(channel_id) {
            return None;
        }

        let cache_key = format!("channel-name:{channel_id}");

        if let Some(hit) = self.text_hit(&cache_key) {
            return hit;
        }

        let name = self
            .channel_column("json_extract(v, '$.name')", channel_id)
            .map(|blob| String::from_utf8_lossy(&blob).into_owned());

        self.remember_text(cache_key, name)
    }

    fn channel_parent(&mut self, channel_id: &str) -> Option<String> {
        if !snowflake(channel_id) {
            return None;
        }

        let cache_key = format!("channel-parent:{channel_id}");

        if let Some(hit) = self.text_hit(&cache_key) {
            return hit;
        }

        let parent = self
            .channel_column("json_extract(v, '$.parent_id')", channel_id)
            .map(|blob| String::from_utf8_lossy(&blob).into_owned())
            .filter(|parent| snowflake(parent));

        self.remember_text(cache_key, parent)
    }

    fn message_channel(&mut self, message_id: &str) -> Option<String> {
        self.owner_of(
            format!("message:{message_id}"),
            &["SELECT k FROM messages WHERE k LIKE '%:' || ?1 LIMIT 1"],
            message_id,
        )
    }

    fn user(&mut self, user_id: &str) -> Option<Arc<Value>> {
        if !snowflake(user_id) {
            return None;
        }

        let cache_key = format!("user:{user_id}");

        if let Some(hit) = self.hit(&cache_key) {
            return hit;
        }

        let Some(record) = self.record(
            &fields_query("users", "k = ?", &USER_FIELDS),
            &key(user_id),
            true,
        ) else {
            return self.remember(cache_key, None);
        };

        self.remember(cache_key, Some(user_from(user_id, &record)))
    }

    fn friend_nickname(&mut self, user_id: &str) -> Option<String> {
        if !snowflake(user_id) {
            return None;
        }

        let cache_key = format!("relationship:{user_id}");

        if let Some(hit) = self.text_hit(&cache_key) {
            return hit;
        }

        let nickname = self
            .column_text(
                "SELECT json_extract(v, '$.nickname') FROM relationships WHERE k = ?",
                &key(user_id),
            )
            .filter(|nickname| !nickname.is_empty());

        self.remember_text(cache_key, nickname)
    }

    fn relationship_type(&mut self, user_id: &str) -> Option<i64> {
        if !snowflake(user_id) {
            return None;
        }

        self.column_text(
            "SELECT json_extract(v, '$.type') FROM relationships WHERE k = ?",
            &key(user_id),
        )?
        .parse()
        .ok()
    }

    fn user_ignored(&mut self, user_id: &str) -> bool {
        if !snowflake(user_id) {
            return false;
        }

        self.column_text(
            &format!(
                "SELECT 1 FROM relationships WHERE k = ? AND json_type(v, '$.user_ignored') = 'true' \
                 AND coalesce(json_extract(v, '$.type'), -1) != {RELATIONSHIP_BLOCKED}"
            ),
            &key(user_id),
        )
        .is_some()
    }

    fn channel_muted(&mut self, channel_id: &str, now: &str) -> bool {
        if !snowflake(channel_id) {
            return false;
        }

        let guild = self
            .channel_guild(channel_id)
            .map_or_else(|| key(""), |guild| key(&guild));

        let Some(settings) = self.record(
            "SELECT v FROM user_guild_settings WHERE k = ?",
            &guild,
            true,
        ) else {
            return false;
        };

        muted_now(&settings, now)
            || array(&settings, "channel_overrides")
                .iter()
                .find(|entry| entry.get("channel_id").and_then(Value::as_str) == Some(channel_id))
                .is_some_and(|entry| muted_now(entry, now))
    }

    fn message_containing(&mut self, text: &str) -> Option<(String, String)> {
        if !(16..=4096).contains(&text.len()) {
            return None;
        }

        let row = self.column_text(
            "SELECT k FROM messages WHERE instr(v, ?) > 0 ORDER BY k DESC LIMIT 1",
            text,
        )?;
        let (channel, message) = row.split_once(':')?;
        let (channel, message) = (unpadded(channel), unpadded(message));

        (snowflake(&channel) && snowflake(&message)).then_some((channel, message))
    }

    fn message_record(&mut self, channel_id: &str, message_id: &str) -> Option<Value> {
        if !snowflake(channel_id) || !snowflake(message_id) {
            return None;
        }

        self.record(
            "SELECT v FROM messages WHERE k = ?",
            &format!("{}:{}", key(channel_id), key(message_id)),
            true,
        )
    }

    fn raw_message(&mut self, channel_id: &str, message_id: &str) -> Option<Value> {
        let Some(record) = self.message_record(channel_id, message_id) else {
            self.note_lookup(&format!("raw-message:{channel_id}:{message_id}"), false);
            return None;
        };

        Some(without_stored_extras(record))
    }

    fn emoji(&mut self, emoji_id: &str) -> Option<Arc<Value>> {
        if !snowflake(emoji_id) {
            return None;
        }

        let cache_key = format!("emoji:{emoji_id}");

        if let Some(hit) = self.hit(&cache_key) {
            return hit;
        }

        let described = self.emoji_in_guilds(emoji_id).or_else(|| {
            self.message_containing(emoji_id)
                .and_then(|(channel, message)| self.raw_message(&channel, &message))
                .and_then(|record| {
                    emoji_in_content(
                        record
                            .get("content")
                            .and_then(Value::as_str)
                            .unwrap_or_default(),
                        emoji_id,
                    )
                    .or_else(|| emoji_in_reactions(&record, emoji_id))
                })
        });

        self.remember(cache_key, described)
    }

    fn emoji_named(&mut self, name: &str, guild_id: Option<&str>) -> Option<Arc<Value>> {
        if !(2..=32).contains(&name.len())
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        {
            return None;
        }

        let cache_key = format!("emoji-name:{}:{name}", guild_id.unwrap_or_default());

        if let Some(hit) = self.hit(&cache_key) {
            return hit;
        }

        let local = guild_id
            .filter(|id| snowflake(id))
            .and_then(|id| self.guild(id))
            .and_then(|guild| {
                guild
                    .get("emojis")
                    .and_then(Value::as_array)
                    .and_then(|emojis| {
                        emojis
                            .iter()
                            .find(|emoji| emoji.get("name").and_then(Value::as_str) == Some(name))
                    })
                    .map(|emoji| {
                        with_guild(
                            emoji,
                            guild.get("id").and_then(Value::as_str).unwrap_or_default(),
                        )
                    })
            });
        let found = local.or_else(|| self.emoji_named_in_guilds(name));

        self.remember(cache_key, found)
    }

    fn guild_index(&self) -> Option<Arc<GuildIndex>> {
        crate::guild_index::current(&self.store_path()?)
    }

    fn emoji_named_in_guilds(&self, name: &str) -> Option<Value> {
        self.guild_index()?.emoji_names.get(name).cloned()
    }

    fn emoji_in_guilds(&self, emoji_id: &str) -> Option<Value> {
        self.guild_index()?.emoji_ids.get(emoji_id).cloned()
    }

    fn sticker(&self, sticker_id: &str) -> Option<Value> {
        if !snowflake(sticker_id) {
            return None;
        }

        self.guild_index()?.sticker_ids.get(sticker_id).cloned()
    }

    fn current_user(&self) -> Option<String> {
        if let Some(user_id) = &self.current_user_id {
            return Some(user_id.clone());
        }

        let path = newest_store(&self.data_directory)?;
        let account = path.parent()?.file_name()?.to_string_lossy().into_owned();

        snowflake(&account).then_some(account)
    }

    fn guilds(&mut self) -> Value {
        let mut list = Vec::new();

        if let Some(database) = self.database() {
            let mut statement = database.prepare(GUILD_LIST_QUERY, &[]);

            while statement.step() == sqlite::ROW {
                let id = unpadded(&String::from_utf8_lossy(&statement.text(0)));

                if snowflake(&id) {
                    let name = String::from_utf8_lossy(&statement.text(1)).into_owned();
                    list.push(json!({"id": id, "name": name}));
                }
            }
        }

        Value::Array(list)
    }

    fn message(&mut self, channel_id: &str, message_id: &str) -> Option<Arc<Value>> {
        if !snowflake(channel_id) || !snowflake(message_id) {
            return None;
        }

        let cache_key = format!("message-record:{channel_id}:{message_id}");

        if let Some(hit) = self.hit(&cache_key) {
            return hit;
        }

        let Some(record) = self.message_record(channel_id, message_id) else {
            return self.remember(cache_key, None);
        };

        let author = record
            .get("author")
            .filter(|author| author.is_object())
            .cloned()
            .unwrap_or_else(|| json!({}));
        let mut found = Map::new();
        found.insert("id".into(), json!(message_id));
        found.insert("channel_id".into(), json!(channel_id));
        copy_strings(&record, &mut found, &["content", "webhook_id"]);

        if let Some(nonce) = record
            .get("nonce")
            .filter(|nonce| nonce.is_string() || nonce.is_number())
        {
            found.insert(
                "nonce".into(),
                nonce.as_str().map_or_else(
                    || Value::String(nonce.to_string()),
                    |nonce| Value::String(nonce.to_owned()),
                ),
            );
        }

        let mut author_record = Map::new();
        author_record.insert("id".into(), string_or(&author, "id", ""));
        author_record.insert(
            "bot".into(),
            json!(author.get("bot").and_then(Value::as_bool).unwrap_or(false)),
        );
        copy_strings(&author, &mut author_record, &["username", "global_name"]);
        found.insert("author".into(), Value::Object(author_record));

        if let Some(kind) = record.get("type").filter(|kind| kind.is_number()) {
            found.insert("type".into(), kind.clone());
        }

        found.insert(
            "flags".into(),
            json!(record.get("flags").and_then(Value::as_u64).unwrap_or(0)),
        );
        found.insert("embeds".into(), json!(array(&record, "embeds").len()));
        found.insert(
            "reactions".into(),
            Value::Array(
                array(&record, "reactions")
                    .iter()
                    .filter_map(reaction_summary)
                    .collect(),
            ),
        );
        let mentions: Vec<Value> = array(&record, "mentions")
            .iter()
            .filter_map(|mentioned| {
                let id = mentioned.get("id").filter(|id| id.is_string())?;
                let mut entry = Map::new();
                entry.insert("id".into(), id.clone());
                copy_strings(
                    mentioned,
                    &mut entry,
                    &["username", "global_name", "avatar"],
                );

                if let Some(nick) = mentioned
                    .get("member")
                    .and_then(|member| member.get("nick"))
                    .filter(|nick| nick.is_string())
                {
                    entry.insert("nick".into(), nick.clone());
                }

                Some(Value::Object(entry))
            })
            .collect();
        found.insert("mentions".into(), Value::Array(mentions));
        let roles: Vec<Value> = array(&record, "mention_roles")
            .iter()
            .filter(|role| role.is_string())
            .cloned()
            .collect();
        found.insert("mention_roles".into(), Value::Array(roles));

        if let Some(reference) = record.get("message_reference")
            && let (Some(message), Some(channel)) = (
                reference.get("message_id").filter(|id| id.is_string()),
                reference.get("channel_id").filter(|id| id.is_string()),
            )
        {
            found.insert(
                "reference".into(),
                json!({"message_id": message, "channel_id": channel}),
            );
        }

        self.remember(cache_key, Some(Value::Object(found)))
    }

    fn overwrites(&mut self, guild_id: &str, channel_id: &str) -> Option<Arc<Value>> {
        let cache_key = format!("overwrites:{guild_id}:{channel_id}");

        if let Some(hit) = self.hit(&cache_key) {
            return hit;
        }

        let list = self.record(
            "SELECT v FROM channel_overwrites WHERE k = ?",
            &format!("{}:{}", key(guild_id), key(channel_id)),
            false,
        );

        self.remember(cache_key, list)
    }

    fn permissions(
        &mut self,
        guild_id: &str,
        user_id: &str,
        channel_id: Option<&str>,
    ) -> Option<u64> {
        let server = self.guild(guild_id);
        let membership = self.member(guild_id, user_id);
        let server = server?;

        if server["owner_id"].as_str() == Some(user_id) {
            return Some(ALL_PERMISSIONS);
        }

        let membership = membership?;
        let roles = &server["roles"];

        let role_permissions =
            |role: &str| bits(roles.get(role).and_then(|role| role.get("permissions")));

        let mut granted = role_permissions(guild_id);

        for role in array(&membership, "roles").iter().filter_map(Value::as_str) {
            granted |= role_permissions(role);
        }

        if granted & ADMINISTRATOR != 0 {
            return Some(ALL_PERMISSIONS);
        }

        if let Some(channel_id) = channel_id.filter(|channel| snowflake(channel))
            && let Some(list) = self.overwrites(guild_id, channel_id)
        {
            granted = apply_overwrites(granted, &list, guild_id, &membership, user_id);
        }

        Some(granted)
    }
}

fn apply_overwrites(
    mut permissions: u64,
    list: &Value,
    guild_id: &str,
    member: &Value,
    user_id: &str,
) -> u64 {
    let roles: BTreeSet<&str> = array(member, "roles")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let overwrites = list.as_array().map(Vec::as_slice).unwrap_or_default();
    let (mut role_allow, mut role_deny) = (0, 0);

    for overwrite in overwrites.iter().filter(|overwrite| overwrite.is_object()) {
        let id = overwrite
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default();

        if id == user_id {
            continue;
        }

        if id == guild_id {
            permissions =
                (permissions & !bits(overwrite.get("deny"))) | bits(overwrite.get("allow"));
        } else if roles.contains(id) {
            role_allow |= bits(overwrite.get("allow"));
            role_deny |= bits(overwrite.get("deny"));
        }
    }

    permissions = (permissions & !role_deny) | role_allow;

    for overwrite in overwrites
        .iter()
        .filter(|overwrite| overwrite.get("id").and_then(Value::as_str) == Some(user_id))
    {
        permissions = (permissions & !bits(overwrite.get("deny"))) | bits(overwrite.get("allow"));
    }

    permissions
}

fn muted_now(setting: &Value, now: &str) -> bool {
    if setting.get("muted").and_then(Value::as_bool) != Some(true) {
        return false;
    }

    let end = setting
        .get("mute_config")
        .and_then(|config| config.get("end_time"))
        .and_then(Value::as_str);

    end.is_none_or(|end| {
        end.get(..TIMESTAMP_PREFIX).unwrap_or(end) > now.get(..TIMESTAMP_PREFIX).unwrap_or(now)
    })
}

pub(crate) fn guild_emojis(record: &Value) -> Value {
    let emojis: Vec<Value> = array(record, "emojis")
        .iter()
        .filter_map(|emoji| {
            let id = emoji
                .get("id")
                .and_then(Value::as_str)
                .filter(|id| snowflake(id))?;
            let name = emoji.get("name").and_then(Value::as_str)?;
            let animated = emoji
                .get("animated")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let available = emoji
                .get("available")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            Some(json!({"id": id, "name": name, "animated": animated, "available": available}))
        })
        .collect();

    Value::Array(emojis)
}

pub(crate) fn with_guild(item: &Value, guild_id: &str) -> Value {
    let mut item = item.clone();

    if let Some(object) = item.as_object_mut() {
        object.insert("guild_id".into(), json!(guild_id));
    }

    item
}

pub(crate) fn guild_stickers(record: &Value) -> Value {
    let stickers: Vec<Value> = array(record, "stickers")
        .iter()
        .filter_map(|sticker| {
            let id = sticker
                .get("id")
                .and_then(Value::as_str)
                .filter(|id| snowflake(id))?;
            let name = sticker.get("name").and_then(Value::as_str)?;
            let available = sticker
                .get("available")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            Some(json!({"id": id, "name": name, "available": available}))
        })
        .collect();

    Value::Array(stickers)
}

fn emoji_in_content(content: &str, emoji_id: &str) -> Option<Value> {
    let end = content.find(&format!(":{emoji_id}>"))?;
    let open = content[..end].rfind('<')?;
    let inner = &content[open + 1..end];
    let animated = inner.starts_with("a:");
    let name = inner.split_once(':').map_or(inner, |(_, name)| name);
    let valid = (2..=32).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');

    valid.then(|| json!({"id": emoji_id, "name": name, "animated": animated}))
}

fn emoji_in_reactions(record: &Value, emoji_id: &str) -> Option<Value> {
    let emoji = array(record, "reactions")
        .iter()
        .filter_map(|reaction| reaction.get("emoji").filter(|emoji| emoji.is_object()))
        .find(|emoji| emoji.get("id").and_then(Value::as_str) == Some(emoji_id))?;
    let name = string_field(emoji, "name").filter(|name| !name.is_empty())?;

    Some(
        json!({"id": emoji_id, "name": name, "animated": emoji.get("animated").and_then(Value::as_bool).unwrap_or(false)}),
    )
}

pub fn set_data_directory(directory: &str) {
    with(|state| state.set_data_directory(directory));
}

/// Starts reading every server's emoji and stickers, so the first image that needs them doesn't wait.
pub fn warm_guild_index() {
    if let Some(store) = store_path() {
        crate::guild_index::warm(store);
    }
}

fn take_missing() -> Missing {
    with(|state| core::mem::take(&mut state.missing))
}

/// Reads everything from Discord's store again, for a store that was put back to an earlier moment.
pub fn forget_read() {
    with(|state| {
        state.cache.clear();
        state.misses.clear();
    });
}

/// How many records are kept in memory and about how many bytes they take.
pub fn kept_stats() -> Value {
    with(|state| state.cache.stats())
}

/// The folder that holds one message store for each account.
pub fn stores_directory() -> Option<PathBuf> {
    with(|state| {
        (!state.data_directory.is_empty())
            .then(|| PathBuf::from(&state.data_directory).join("store"))
    })
}

pub fn store_path() -> Option<PathBuf> {
    with(|state| state.store_path())
}

pub fn set_current_user(user_id: &str) {
    if snowflake(user_id) {
        with(|state| state.set_current_user(user_id));
    }
}

pub fn guild(guild_id: &str) -> Option<Arc<Value>> {
    with(|state| state.guild(guild_id))
}

pub fn member(guild_id: &str, user_id: &str) -> Option<Arc<Value>> {
    with(|state| state.member(guild_id, user_id))
}

pub fn member_named(guild_id: &str, name: &str) -> Option<String> {
    with(|state| state.member_named(guild_id, name))
}

pub fn dm_recipient_named(channel_id: &str, name: &str) -> Option<String> {
    with(|state| state.dm_recipient_named(channel_id, name))
}

pub fn channel_name(channel_id: &str) -> Option<String> {
    with(|state| state.channel_name(channel_id))
}

pub fn channel_guild(channel_id: &str) -> Option<String> {
    with(|state| state.channel_guild(channel_id))
}

/// The channel a thread belongs to, or the category of any other channel.
pub fn channel_parent(channel_id: &str) -> Option<String> {
    with(|state| state.channel_parent(channel_id))
}

pub fn user(user_id: &str) -> Option<Arc<Value>> {
    with(|state| state.user(user_id))
}

pub fn prefetch_authors(guild_id: Option<&str>, user_ids: &[String]) {
    with(|state| {
        state.prefetch_users(user_ids);

        if let Some(guild_id) = guild_id {
            state.prefetch_members(guild_id, user_ids);
        }
    });
}

pub fn friend_nickname(user_id: &str) -> Option<String> {
    with(|state| state.friend_nickname(user_id))
}

pub fn user_ignored(user_id: &str) -> bool {
    with(|state| state.user_ignored(user_id))
}

pub fn channel_muted(channel_id: &str, now: &str) -> bool {
    with(|state| state.channel_muted(channel_id, now))
}

fn snowflake_number(value: Option<&Value>) -> u64 {
    value
        .and_then(Value::as_str)
        .and_then(|text| text.parse().ok())
        .unwrap_or_default()
}

pub fn read_state_summary(read_state: &Value, channel: Option<&Value>) -> Value {
    let acked = snowflake_number(read_state.get("ack_message_id"));
    let newest = snowflake_number(channel.and_then(|channel| channel.get("last_message_id")))
        .max(snowflake_number(read_state.get("last_message_id")));
    let count = |field: &str| read_state.get(field).and_then(Value::as_i64).unwrap_or(0);

    json!({
        "ack_message_id": read_state.get("ack_message_id").cloned().unwrap_or(Value::Null),
        "last_message_id": (newest > 0).then(|| newest.to_string()),
        "unread": newest > acked,
        "mention_count": count("mention_count"),
        "badge_count": count("badge_count"),
    })
}

pub fn read_state(channel_id: &str) -> Option<Value> {
    if channel_id.is_empty() || channel_id.len() > MAX_STORED_KEY {
        return None;
    }

    let read_state = with(|state| {
        state
            .column(
                "SELECT v FROM read_states WHERE k = ?1",
                &[padded_key(channel_id).as_bytes()],
            )
            .as_deref()
            .and_then(stored_value)
    })?;
    let channel = channel_guild(channel_id)
        .and_then(|guild| stored("channels", &format!("{guild}:{channel_id}")));

    Some(read_state_summary(&read_state, channel.as_ref()))
}

pub fn relationship_type(user_id: &str) -> Option<i64> {
    with(|state| state.relationship_type(user_id))
}

pub fn message_channel(message_id: &str) -> Option<String> {
    with(|state| state.message_channel(message_id))
}

pub fn message(channel_id: &str, message_id: &str) -> Option<Arc<Value>> {
    with(|state| state.message(channel_id, message_id))
}

pub fn message_containing(text: &str) -> Option<(String, String)> {
    with(|state| state.message_containing(text))
}

const AHEAD_FIELDS: [&str; 6] = [
    "id",
    "channel_id",
    "content",
    "embeds",
    "attachments",
    "message_reference",
];

const MAXIMUM_AHEAD: usize = 50;

pub fn messages_beside(
    channel_id: &str,
    message_id: &str,
    older: bool,
    limit: usize,
) -> Vec<Value> {
    rows_beside(channel_id, message_id, older, limit, |filter| {
        fields_query("messages", filter, &AHEAD_FIELDS)
    })
}

/// Whole messages as `raw_message` gives them, nearest first.
pub fn raw_messages_beside(
    channel_id: &str,
    message_id: &str,
    older: bool,
    limit: usize,
) -> Vec<Value> {
    rows_beside(channel_id, message_id, older, limit, |filter| {
        format!("SELECT v FROM messages WHERE {filter}")
    })
    .into_iter()
    .map(without_stored_extras)
    .collect()
}

const AUTHOR_FIELDS: [&str; 2] = ["id", "author"];

pub fn authors_beside(
    channel_id: &str,
    message_id: &str,
    older: bool,
    limit: usize,
) -> Vec<(String, String)> {
    rows_beside(channel_id, message_id, older, limit, |filter| {
        fields_query("messages", filter, &AUTHOR_FIELDS)
    })
    .iter()
    .filter_map(|row| {
        let message = row.get("id")?.as_str()?;
        let author = row.pointer("/author/id")?.as_str()?;

        (snowflake(message) && snowflake(author)).then(|| (message.to_owned(), author.to_owned()))
    })
    .collect()
}

fn rows_beside(
    channel_id: &str,
    message_id: &str,
    older: bool,
    limit: usize,
    query: impl Fn(&str) -> String,
) -> Vec<Value> {
    if !snowflake(channel_id) || !snowflake(message_id) {
        return Vec::new();
    }

    let limit = limit.clamp(1, MAXIMUM_AHEAD);
    let channel = key(channel_id);
    let anchor = format!("{channel}:{}", key(message_id));

    let (filter, bound) = if older {
        ("k >= ?1 AND k < ?2 ORDER BY k DESC", format!("{channel}:"))
    } else {
        ("k > ?2 AND k < ?1 ORDER BY k", format!("{channel};"))
    };

    let sql = format!("{} LIMIT {limit}", query(filter));

    with(|state| {
        let Some(database) = state.database() else {
            return Vec::new();
        };

        let mut statement = database.prepare(&sql, &[bound.as_bytes(), anchor.as_bytes()]);
        let mut rows = Vec::new();

        while statement.step() == sqlite::ROW {
            if let Some(record) = parsed(Some(statement.blob(0)), true) {
                rows.push(record);
            }
        }

        rows
    })
}

pub fn raw_message(channel_id: &str, message_id: &str) -> Option<Value> {
    with(|state| state.raw_message(channel_id, message_id))
}

pub fn emoji(emoji_id: &str) -> Option<Arc<Value>> {
    with(|state| state.emoji(emoji_id))
}

pub fn sticker(sticker_id: &str) -> Option<Value> {
    with(|state| state.sticker(sticker_id))
}

pub fn emoji_named(name: &str, guild_id: Option<&str>) -> Option<Arc<Value>> {
    with(|state| state.emoji_named(name, guild_id))
}

pub fn guilds() -> Value {
    with(State::guilds)
}

pub fn current_user() -> Option<String> {
    with(|state| state.current_user())
}

pub fn permissions(guild_id: &str, user_id: &str, channel_id: Option<&str>) -> Option<u64> {
    with(|state| state.permissions(guild_id, user_id, channel_id))
}

fn reaction_summary(reaction: &Value) -> Option<Value> {
    let emoji = reaction.get("emoji")?;
    let mut summary = Map::new();

    if let Some(id) = emoji.get("id").filter(|id| id.is_string()) {
        summary.insert("emoji_id".into(), id.clone());
    }

    if let Some(name) = emoji.get("name").filter(|name| name.is_string()) {
        summary.insert("emoji_name".into(), name.clone());
    }

    let details = reaction.get("count_details");
    let number = |value: Option<&Value>| value.and_then(Value::as_u64).unwrap_or(0);
    let normal = details
        .and_then(|details| details.get("normal"))
        .or_else(|| reaction.get("count"));
    summary.insert("count".into(), json!(number(normal)));
    summary.insert(
        "burst_count".into(),
        json!(number(details.and_then(|details| details.get("burst")))),
    );
    summary.insert(
        "me".into(),
        json!(reaction.get("me").and_then(Value::as_bool).unwrap_or(false)),
    );

    Some(Value::Object(summary))
}

pub const STORED_TABLES: [&str; 12] = [
    "guilds",
    "channels",
    "channel_topics",
    "channel_overwrites",
    "channel_stubs",
    "guild_emojis",
    "guild_stickers",
    "members",
    "users",
    "relationships",
    "messages",
    "message_channels",
];

const MAX_STORED_SCAN: usize = 200;
const MAX_STORED_KEY: usize = 128;

fn stored_table(table: &str) -> Option<&'static str> {
    STORED_TABLES
        .iter()
        .copied()
        .find(|candidate| *candidate == table)
}

const STORED_ID_WIDTH: usize = 20;

fn padded_key(key: &str) -> String {
    key.split(':')
        .map(|segment| {
            if !segment.is_empty()
                && segment.len() < STORED_ID_WIDTH
                && segment.bytes().all(|byte| byte.is_ascii_digit())
            {
                format!("{segment:0>STORED_ID_WIDTH$}")
            } else {
                segment.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(":")
}

fn unpadded_key(key: &str) -> String {
    key.split(':')
        .map(|segment| {
            let trimmed = segment.trim_start_matches('0');

            if segment.bytes().all(|byte| byte.is_ascii_digit()) && !trimmed.is_empty() {
                trimmed
            } else {
                segment
            }
        })
        .collect::<Vec<_>>()
        .join(":")
}

fn stored_value(blob: &[u8]) -> Option<Value> {
    serde_json::from_slice(blob).ok()
}

const PRELOADED_SETTINGS: &str = "settings.preloaded";
pub const LOCALE_PATH: [u32; 3] = [12, 1, 1];

pub fn account_locale() -> Option<String> {
    let proto = with(|state| {
        state.column(
            "SELECT v FROM user_settings_proto WHERE k = ?1",
            &[PRELOADED_SETTINGS.as_bytes()],
        )
    })?;

    crate::protobuf::string_at_path(&proto, &LOCALE_PATH).filter(|locale| !locale.is_empty())
}

pub fn stored(table: &str, key: &str) -> Option<Value> {
    let table = stored_table(table)?;

    if key.is_empty() || key.len() > MAX_STORED_KEY {
        return None;
    }

    with(|state| {
        let sql = format!("SELECT v FROM {table} WHERE k = ?1");
        state
            .column(&sql, &[padded_key(key).as_bytes()])
            .as_deref()
            .and_then(stored_value)
    })
}

pub fn stored_matching(table: &str, needle: &str, limit: usize) -> Vec<(String, Value)> {
    let Some(table) = stored_table(table) else {
        return Vec::new();
    };

    let needle = needle.trim();

    if needle.is_empty() || needle.len() > MAX_STORED_KEY {
        return Vec::new();
    }

    let escaped: String = needle
        .chars()
        .flat_map(|character| match character {
            '%' | '_' | '\\' => vec!['\\', character],
            _ => vec![character],
        })
        .collect();
    let limit = limit.clamp(1, MAX_STORED_SCAN);
    with(|state| {
        let Some(database) = state.database() else {
            return Vec::new();
        };

        let sql = format!(
            "SELECT k, v FROM {table} WHERE v LIKE '%' || ?1 || '%' ESCAPE '\\' LIMIT {limit}"
        );
        let mut statement = database.prepare(&sql, &[escaped.as_bytes()]);
        let mut rows = Vec::new();

        while statement.step() == sqlite::ROW {
            let key = unpadded_key(&String::from_utf8_lossy(&statement.text(0)));

            if let Some(value) = stored_value(&statement.blob(1)) {
                rows.push((key, value));
            }
        }

        rows
    })
}

pub fn stored_scan(table: &str, prefix: &str, limit: usize, after: &str) -> Vec<(String, Value)> {
    let Some(table) = stored_table(table) else {
        return Vec::new();
    };

    if prefix.len() > MAX_STORED_KEY || after.len() > MAX_STORED_KEY {
        return Vec::new();
    }

    let limit = limit.clamp(1, MAX_STORED_SCAN);

    with(|state| {
        let Some(database) = state.database() else {
            return Vec::new();
        };

        let sql = format!(
            "SELECT k, v FROM {table} WHERE k >= ?1 AND substr(k, 1, length(?1)) = ?1 AND k > ?2 ORDER BY k LIMIT {limit}"
        );
        let prefix = padded_key(prefix);
        let after = padded_key(after);
        let mut statement = database.prepare(&sql, &[prefix.as_bytes(), after.as_bytes()]);
        let mut rows = Vec::new();

        while statement.step() == sqlite::ROW {
            let key = unpadded_key(&String::from_utf8_lossy(&statement.text(0)));

            if let Some(value) = stored_value(&statement.blob(1)) {
                rows.push((key, value));
            }
        }

        rows
    })
}

#[cfg(test)]
mod retry_tests {
    use super::*;

    #[test]
    fn a_lookup_that_keeps_missing_is_retried_ever_less_often() {
        let waits: Vec<u32> = (0..u32::from(MISS_RETRIES))
            .map(intervals_to_wait)
            .collect();

        assert_eq!(waits, [1, 2, 4, 8, 16, 16, 16, 16]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STORE: &str = "cache.sqlite";
    const INDEX: &str = "cache.sqlite-shm";

    /// A store whose owner still has it open, without its locks: how one copy of SQLite looks to another.
    fn store_in_use(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("astral-{name}-{}", std::process::id()));
        let owned = folder.join("owned");
        let copied = folder.join("copied");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&owned).expect("a folder");
        std::fs::create_dir_all(&copied).expect("a folder");
        let owner = Database::open(
            &owned.join(STORE).display().to_string(),
            sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE,
        )
        .expect("a store");
        owner.write_ahead();
        assert!(owner.execute("CREATE TABLE names(name); INSERT INTO names VALUES('astral')"));

        for file in [STORE, INDEX, "cache.sqlite-wal"] {
            std::fs::copy(owned.join(file), copied.join(file)).expect("a copy");
        }

        copied
    }

    #[test]
    fn reading_a_store_another_sqlite_uses_leaves_its_index_alone() {
        let folder = store_in_use("other-sqlite");
        let index = std::fs::read(folder.join(INDEX)).expect("the index");
        let store = open_store(&folder.join(STORE), false).expect("the store");
        let mut names = store.prepare("SELECT name FROM names", &[]);

        assert_eq!(names.step(), sqlite::ROW);
        assert_eq!(names.text(0), b"astral");
        assert_eq!(std::fs::read(folder.join(INDEX)).expect("the index"), index);
        drop(names);
        drop(store);
        let _ = std::fs::remove_dir_all(folder.parent().expect("a folder"));
    }
}
