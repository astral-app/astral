use std::collections::BTreeSet;
use std::sync::OnceLock;

use astral_lint::suggest;

use super::api::Outcome;
use crate::handle::Lua;
use crate::host::{self as host, Plugin};
use crate::plugins::api_signatures;
use crate::plugins::capability::{self, Capability};

const NIL_VALUE: &str = " a nil value (";
const NAMED: [&str; 2] = ["field '", "method '"];

fn api_names() -> &'static BTreeSet<&'static str> {
    static NAMES: OnceLock<BTreeSet<&'static str>> = OnceLock::new();

    NAMES.get_or_init(|| {
        api_signatures::library()
            .iter()
            .filter_map(|signature| signature.path.rsplit(['.', ':']).next())
            .collect()
    })
}

fn missing_name(message: &str) -> Option<&str> {
    let (_, detail) = message.split_once(NIL_VALUE)?;

    NAMED
        .iter()
        .find_map(|prefix| detail.strip_prefix(prefix))?
        .split('\'')
        .next()
}

pub fn with_api_hint(message: &str) -> String {
    let hint = missing_name(message)
        .filter(|name| !api_names().contains(name))
        .and_then(|name| suggest::closest(name, api_names().iter().copied()))
        .map(suggest::question)
        .unwrap_or_default();

    match message.split_once('\n') {
        Some((first, rest)) => format!("{first}{hint}\n{rest}"),
        None => format!("{message}{hint}"),
    }
}

pub fn permission_hint(declared: &[String], needed: Capability) -> String {
    declared
        .iter()
        .filter(|permission| !capability::is_known(permission))
        .find(|permission| {
            suggest::closest(permission, capability::names()) == Some(needed.value())
        })
        .map(|permission| {
            format!(
                "; it declares '{permission}'{}",
                suggest::question(needed.value())
            )
        })
        .unwrap_or_default()
}

fn warn(plugin: &Plugin, message: &str) {
    let line = format!("{} {message}", plugin.identifier());
    crate::support::log::log(crate::support::log::WARNING, "plugin", &line);
    host::developer_log(&line);
}

pub fn unknown_permissions(plugin: &Plugin) {
    if plugin.signed {
        return;
    }

    for problem in capability::problems(&plugin.package.permissions) {
        warn(plugin, &format!("manifest.toml: {problem}"));
    }
}

fn setting_names(plugin: &Plugin) -> Vec<&str> {
    let switches = plugin.switches.iter().map(|entry| entry.key.as_str());
    let texts = plugin.text_settings.iter().map(|entry| entry.key.as_str());

    switches.chain(texts).collect()
}

pub fn missing_setting(plugin: &mut Plugin, key: &str) {
    if plugin.signed || plugin.missed_settings.contains(key) {
        return;
    }

    let names = setting_names(plugin);

    if names.contains(&key) {
        return;
    }

    let meant = suggest::closest(key, names).map(suggest::question);
    plugin.missed_settings.insert(key.to_owned());

    if let Some(question) = meant {
        warn(plugin, &format!("no setting is called '{key}'{question}"));
    }
}

pub fn closest(lua: &mut Lua) -> Outcome {
    let wanted = lua.check_text(1)?;
    let names = lua.check_text(2)?;
    lua.push_str(&suggest::hint(&wanted, names.lines()));

    Ok(1)
}
