use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;

use serde::Deserialize;

use crate::flow::words::LIBRARY;
use crate::signatures;

const PERMISSIONS: &str = include_str!("../../../../packages/sdk/permissions.toml");
const NODE_PERMISSIONS: &str = include_str!("../../../../packages/sdk/node-permissions.toml");

const EVENTS: &str = "astral.Event.";

const RUNS_NOW: [&str; 4] = [
    "astral.async",
    "astral.await",
    "astral.scope",
    "astral.ui.mount",
];
const RUNS_NOW_PREFIX: &str = "astral.list.";

const LIBRARY_RUNS_NOW: [&str; 7] = [
    "pcall",
    "xpcall",
    "string.gsub",
    "coroutine.wrap",
    "coroutine.create",
    "coroutine.resume",
    "coroutine.close",
];

const TABLE_KEEPS: [&str; 6] = [
    "table.insert",
    "table.pack",
    "table.unpack",
    "table.concat",
    "table.contains",
    "table.freeze",
];

const LIBRARIES: [&str; 53] = [
    "_G",
    "_VERSION",
    "assert",
    "base32",
    "base58",
    "base64",
    "bigint",
    "buffer",
    "canvas",
    "compareversions",
    "coroutine",
    "crypto",
    "debug",
    "error",
    "exportvar",
    "getmetatable",
    "halt",
    "instanceof",
    "ipairs",
    "json",
    "math",
    "newuserdata",
    "next",
    "number",
    "os",
    "pairs",
    "pcall",
    "print",
    "range",
    "rawequal",
    "rawget",
    "rawlen",
    "rawset",
    "regex",
    "require",
    "scheduler",
    "select",
    "setmetatable",
    "string",
    "table",
    "tonumber",
    "tostring",
    "type",
    "url",
    "utf8",
    "vector3",
    "wcall",
    "warn",
    "xml",
    "xpcall",
    "Exception",
    "Map",
    "Set",
];

const TEXT_METHODS: [&str; 33] = [
    "byte",
    "capitalize",
    "casefold",
    "char",
    "contains",
    "endswith",
    "find",
    "format",
    "formatint",
    "gmatch",
    "gsub",
    "isalnum",
    "isalpha",
    "isascii",
    "islower",
    "isupper",
    "iswhitespace",
    "len",
    "lfind",
    "lower",
    "lstrip",
    "ltrim",
    "match",
    "partition",
    "rep",
    "replace",
    "reverse",
    "rfind",
    "rstrip",
    "split",
    "startswith",
    "strip",
    "upper",
];

const MORE_TEXT_METHODS: [&str; 3] = ["sub", "trim", "truncate"];

pub(crate) const DRAWS: [(&str, usize); 10] = [
    ("astral.ui.composer", 0),
    ("astral.ui.decorate", 1),
    ("astral.ui.image_rewrite", 1),
    ("astral.ui.insert", 1),
    ("astral.ui.message_background", 0),
    ("astral.ui.patch", 1),
    ("astral.ui.relabel", 1),
    ("astral.ui.style_sheets", 0),
    ("astral.ui.style_text", 0),
    ("astral.ui.text_transform", 0),
];

const SLOW_PREFIXES: [&str; 4] = [
    "astral.db.",
    "astral.files.",
    "astral.secrets.",
    "astral.storage.",
];

const SLOW: [&str; 5] = [
    "astral.discord.request",
    "astral.json.decode",
    "astral.json.encode",
    "astral.net.request",
    "astral.settings.set",
];

pub const NETWORK: &str = "network";
pub const STORAGE: &str = "storage";
pub const MESSAGE_TEXT: &str = "message text";
pub const SENDING: &str = "sending";
pub const REDRAW: &str = "redraw";

const NAMED: [(&str, &[&str]); 16] = [
    ("commands", &[SENDING]),
    ("discord.api", &[NETWORK, SENDING]),
    ("discord.messages", &[MESSAGE_TEXT]),
    ("discord.messages.content", &[MESSAGE_TEXT]),
    ("discord.messages.send", &[MESSAGE_TEXT, SENDING]),
    ("events.messages", &[MESSAGE_TEXT]),
    ("events.messages.filter", &[MESSAGE_TEXT]),
    ("gateway.send", &[SENDING]),
    ("messages.display", &[MESSAGE_TEXT]),
    ("messages.local", &[MESSAGE_TEXT, REDRAW]),
    ("net.discord", &[NETWORK]),
    ("network", &[NETWORK]),
    ("secrets", &[STORAGE]),
    ("storage", &[STORAGE]),
    ("ui.patch", &[REDRAW]),
    ("ui.web_auth", &[NETWORK]),
];

const WITHOUT_PERMISSION: [(&str, &[&str]); 6] = [
    ("astral.commands.list", &[]),
    ("astral.commands.register", &[]),
    ("astral.commands.unregister", &[]),
    ("astral.discord.authorize", &[NETWORK]),
    ("astral.settings.set", &[STORAGE]),
    ("astral.ui.refresh", &[REDRAW]),
];

const HANDLE_CALLS: [(&str, &str); 7] = [
    ("async", "astral.async"),
    ("discord", "astral.discord.request"),
    ("request", "astral.net.request"),
    ("scope", "astral.scope"),
    ("send", "astral.net.socket"),
    ("send_binary", "astral.net.socket"),
    ("tap", "astral.events.tap"),
];

#[derive(Deserialize)]
struct Permissions {
    permissions: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct NodePermissions {
    methods: BTreeMap<String, String>,
}

fn permissions() -> &'static BTreeMap<String, String> {
    static MAP: OnceLock<BTreeMap<String, String>> = OnceLock::new();

    MAP.get_or_init(|| {
        toml::from_str::<Permissions>(PERMISSIONS)
            .expect("permissions.toml")
            .permissions
    })
}

fn node_permissions() -> &'static BTreeMap<String, String> {
    static MAP: OnceLock<BTreeMap<String, String>> = OnceLock::new();

    MAP.get_or_init(|| {
        toml::from_str::<NodePermissions>(NODE_PERMISSIONS)
            .expect("node-permissions.toml")
            .methods
    })
}

fn named(permission: &str) -> Vec<String> {
    NAMED
        .iter()
        .find(|(known, _)| *known == permission)
        .map_or_else(
            || vec![format!("`{permission}`")],
            |(_, names)| names.iter().map(|name| (*name).to_owned()).collect(),
        )
}

pub(crate) fn effects(path: &str) -> Vec<String> {
    if let Some((_, names)) = WITHOUT_PERMISSION.iter().find(|(known, _)| *known == path) {
        return names.iter().map(|name| (*name).to_owned()).collect();
    }

    if let Some(method) = path.strip_prefix("node:") {
        return node_permissions()
            .get(method)
            .map(|permission| named(permission))
            .unwrap_or_default();
    }

    permissions()
        .get(path)
        .map(|permission| named(permission))
        .unwrap_or_default()
}

pub(crate) fn is_slow(path: &str) -> bool {
    SLOW.contains(&path) || SLOW_PREFIXES.iter().any(|prefix| path.starts_with(prefix))
}

pub(crate) fn is_event(path: &str) -> bool {
    path.starts_with(EVENTS)
}

pub(crate) fn runs_arguments_now(path: &str) -> bool {
    RUNS_NOW.contains(&path) || is_list_call(path)
}

pub(crate) fn is_list_call(path: &str) -> bool {
    path.starts_with(RUNS_NOW_PREFIX)
}

pub(crate) fn takes_function(path: &str, index: usize) -> bool {
    static TAKES: OnceLock<HashSet<(String, usize)>> = OnceLock::new();

    TAKES
        .get_or_init(|| {
            signatures::parse(LIBRARY)
                .into_iter()
                .flat_map(|signature| {
                    let path = format!("astral.{}", signature.path);
                    signature
                        .params
                        .into_iter()
                        .enumerate()
                        .filter(|(_, param)| {
                            param
                                .kinds
                                .as_ref()
                                .is_some_and(|kinds| kinds.contains("function"))
                        })
                        .map(move |(index, _)| (path.clone(), index))
                        .collect::<Vec<_>>()
                })
                .collect()
        })
        .contains(&(path.to_owned(), index))
}

pub(crate) fn is_library(name: &str) -> bool {
    LIBRARIES.contains(&name)
}

pub(crate) fn library_runs_arguments_now(path: &str) -> bool {
    LIBRARY_RUNS_NOW.contains(&path) || path.starts_with("table.") && !TABLE_KEEPS.contains(&path)
}

pub(crate) fn library_calls_its_first_argument(path: &str) -> bool {
    LIBRARY_RUNS_NOW.contains(&path) && path != "string.gsub"
}

pub(crate) fn text_method(name: &str) -> Option<String> {
    (TEXT_METHODS.contains(&name) || MORE_TEXT_METHODS.contains(&name))
        .then(|| format!("string.{name}"))
}

pub(crate) fn handle_call(method: &str) -> Option<String> {
    if node_permissions().contains_key(method) {
        return Some(format!("node:{method}"));
    }

    HANDLE_CALLS
        .iter()
        .find(|(known, _)| *known == method)
        .map(|(_, path)| (*path).to_owned())
}
