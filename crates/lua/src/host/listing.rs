use serde_json::{Value, json};

use super::{
    ComposerButton, Plugin, SettingsButton, SettingsNotice, Switch, TextSetting, composer_in_pill,
    conflicts, exceptions, kept_secrets, lock, older, permission_prompt, plugins,
    revoked_permissions, stepped_number, stored_bool, stored_number, stored_string,
};

/// What the settings show of a plugin, copied so that other plugins can go on while the page is written.
struct Listed {
    identifier: String,
    name: String,
    version: String,
    min_api_version: String,
    description: String,
    icon: String,
    icon_svg: String,
    directory: String,
    authors: Vec<(String, String)>,
    permissions: Vec<String>,
    undecided: Vec<&'static str>,
    switches: Vec<Switch>,
    text_settings: Vec<TextSetting>,
    settings_buttons: Vec<SettingsButton>,
    settings_notices: Vec<SettingsNotice>,
    composer_buttons: Vec<ComposerButton>,
    conflicts: Vec<(String, Vec<String>)>,
    error: String,
    enabled: bool,
    has_state: bool,
    running: bool,
    failed: bool,
    signed: bool,
    internal: bool,
    library: bool,
}

fn key_of(identifier: &str, key: &str) -> String {
    format!("{identifier}.setting.{key}")
}

impl Listed {
    fn of(plugin: &Plugin) -> Self {
        let package = &plugin.package;
        let running = plugin.running();

        Self {
            identifier: plugin.identifier().to_owned(),
            name: package.name.clone(),
            version: package.version.clone(),
            min_api_version: package.min_api_version.to_string(),
            description: package.description.clone(),
            icon: package.icon.clone(),
            icon_svg: package.icon_svg.clone(),
            directory: package.directory.clone(),
            authors: package.authors.clone(),
            permissions: package
                .permissions
                .iter()
                .filter(|permission| crate::plugins::capability::is_known(permission))
                .cloned()
                .collect(),
            undecided: permission_prompt::undecided_names(plugin),
            switches: plugin.switches.clone(),
            text_settings: plugin.text_settings.clone(),
            settings_buttons: plugin.settings_buttons.clone(),
            settings_notices: plugin.settings_notices.clone(),
            composer_buttons: plugin.composer_buttons.clone(),
            conflicts: if running {
                conflicts::of(plugin.identifier())
            } else {
                Vec::new()
            },
            error: plugin.last_error.clone(),
            enabled: plugin.enabled,
            has_state: plugin.state.is_some(),
            running,
            failed: plugin.failed,
            signed: plugin.signed,
            internal: plugin.internal,
            library: package.library,
        }
    }

    fn conflicts_json(&self, all: &[Self]) -> Vec<Value> {
        self.conflicts
            .iter()
            .filter_map(|(other, targets)| {
                let other = all
                    .iter()
                    .find(|candidate| candidate.running && candidate.identifier == *other)?;

                Some(json!({"id": other.identifier, "name": other.name, "on": targets}))
            })
            .collect()
    }

    fn to_json(&self, all: &[Self]) -> Value {
        let plugin = self;
        let identifier = self.identifier.as_str();
        let conflicts = self.conflicts_json(all);
        let mut switches: Vec<Value> = plugin
            .switches
            .iter()
            .map(|entry| {
                let options: Vec<Value> = entry
                    .options
                    .iter()
                    .map(|option| json!({"value": option.value, "title": option.title, "subtitle": option.subtitle}))
                    .collect();
                let key = key_of(identifier, &entry.key);

                let value = if entry.number {
                    json!(stepped_number(entry, stored_number(&key, entry.fallback_number)))
                } else {
                    json!(stored_string(&key, &entry.fallback_choice))
                };

                json!({
                    "key": entry.key, "title": entry.title, "subtitle": entry.subtitle, "section": entry.section,
                    "on": stored_bool(&key, entry.fallback), "options": options, "value": value, "number": entry.number,
                    "min": entry.minimum, "max": entry.maximum, "step": entry.step, "icon": entry.icon, "order": entry.order,
                    "searchable": entry.searchable, "segmented": entry.segmented,
                })
            })
            .collect();
        let mut text_settings: Vec<Value> = plugin
            .text_settings
            .iter()
            .map(|entry| {
                let mut value = stored_string(&key_of(identifier, &entry.key), &entry.fallback);

                if value.len() > entry.maximum_length {
                    value = entry.fallback.clone();
                }

                json!({
                    "key": entry.key, "title": entry.title, "subtitle": entry.subtitle, "section": entry.section, "value": value,
                    "maxLength": entry.maximum_length, "color": entry.color, "entities": entry.entities, "icon": entry.icon,
                    "order": entry.order,
                })
            })
            .collect();
        let exceptions: Vec<Value> = switches
            .iter_mut()
            .chain(&mut text_settings)
            .flat_map(|entry| exceptions::listed(identifier, entry))
            .collect();
        let buttons: Vec<Value> = plugin
            .settings_buttons
            .iter()
            .map(|entry| {
                json!({
                    "key": entry.key, "title": entry.title, "subtitle": entry.subtitle, "section": entry.section,
                    "icon": entry.icon, "detail": entry.detail, "button": true, "order": entry.order,
                })
            })
            .collect();
        let notices: Vec<Value> = plugin
            .settings_notices
            .iter()
            .map(|entry| {
                json!({
                    "key": entry.key, "title": entry.title, "subtitle": entry.subtitle, "section": entry.section,
                    "notice": entry.tone.value(), "order": entry.order,
                })
            })
            .collect();
        let composer_buttons: Vec<Value> = plugin
            .composer_buttons
            .iter()
            .map(|entry| {
                json!({
                    "key": entry.key, "label": entry.label, "icon": entry.icon,
                    "pill": composer_in_pill(identifier, &entry.key),
                })
            })
            .collect();
        let authors: Vec<Value> = plugin
            .authors
            .iter()
            .map(|(name, id)| json!({"name": name, "id": id}))
            .collect();
        json!({
            "permissions": plugin.permissions,
            "revokedPermissions": revoked_permissions(identifier),
            "undecidedPermissions": plugin.undecided,
            "id": identifier,
            "name": plugin.name,
            "version": plugin.version,
            "minApiVersion": plugin.min_api_version,
            "apiVersion": older::api_version().to_string(),
            "enabled": plugin.enabled,
            "running": plugin.has_state,
            "failed": plugin.failed,
            "error": plugin.error,
            "lostSecrets": kept_secrets::is_lost(identifier),
            "switches": switches,
            "textSettings": text_settings,
            "exceptions": exceptions,
            "settingsButtons": buttons,
            "settingsNotices": notices,
            "composerButtons": composer_buttons,
            "description": plugin.description,
            "icon": plugin.icon,
            "iconSvg": plugin.icon_svg,
            "authors": authors,
            "directory": plugin.directory,
            "signed": plugin.signed,
            "internal": plugin.internal,
            "library": plugin.library,
            "conflicts": conflicts,
        })
    }
}

/// What [`plugins_json`] says of one plugin, without writing out the others.
pub fn plugin_json(identifier: &str) -> Option<Value> {
    let (plugin, others) = {
        let _held = lock();
        let all = plugins();
        let listed = |identifier: &str| {
            all.iter()
                .map(|plugin| unsafe { &**plugin })
                .find(|plugin| plugin.identifier() == identifier)
                .map(Listed::of)
        };
        let plugin = listed(identifier)?;
        let others: Vec<Listed> = plugin
            .conflicts
            .iter()
            .filter_map(|(other, _)| listed(other))
            .collect();

        (plugin, others)
    };

    Some(plugin.to_json(&others))
}

pub fn plugins_json() -> Value {
    let listed: Vec<Listed> = {
        let _held = lock();

        plugins()
            .into_iter()
            .map(|plugin| Listed::of(unsafe { &*plugin }))
            .collect()
    };

    Value::Array(
        listed
            .iter()
            .map(|plugin| plugin.to_json(&listed))
            .collect(),
    )
}
