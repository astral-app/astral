use std::collections::BTreeMap;

use serde_json::Value;

use crate::plugins::listing_texts;

use super::{
    Page, ROW_INFO, ROW_LINK, ROW_SWITCH, Row, array, flag, page, permission_description,
    plugin_enabled, plugins, row, section, set_enabled, string, tr,
};

pub const ROUTE: &str = "permissions";
const GRANT_PREFIX: &str = "grant:";
const GRANT_SWITCH: &str = "switch.grant:";

struct Holder {
    identifier: String,
    name: String,
    granted: bool,
    undecided: bool,
}

fn revoked(plugin: &Value) -> Vec<String> {
    names(plugin, "revokedPermissions")
}

pub fn any_revoked(plugin: &Value) -> bool {
    !revoked(plugin).is_empty()
}

pub fn undecided(plugin: &Value) -> Vec<String> {
    names(plugin, "undecidedPermissions")
}

fn names(plugin: &Value, key: &str) -> Vec<String> {
    array(plugin, key)
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn holders_by_permission() -> BTreeMap<String, Vec<Holder>> {
    let mut holders: BTreeMap<String, Vec<Holder>> = BTreeMap::new();

    for plugin in plugins().iter().filter(|plugin| !flag(plugin, "internal")) {
        let revoked = revoked(plugin);
        let undecided = undecided(plugin);

        for permission in array(plugin, "permissions")
            .iter()
            .filter_map(Value::as_str)
        {
            holders
                .entry(permission.to_owned())
                .or_default()
                .push(Holder {
                    undecided: undecided.iter().any(|known| known == permission),
                    identifier: string(plugin, "id"),
                    name: listing_texts::name(plugin),
                    granted: !revoked.iter().any(|known| known == permission),
                });
        }
    }

    holders
}

fn holder_row(permission: &str, holder: &Holder, icon: &str) -> Row {
    let switch = row(
        &format!("{GRANT_PREFIX}{}/{permission}", holder.identifier),
        &holder.name,
        icon,
        ROW_SWITCH,
    )
    .on(holder.granted && !holder.undecided);

    if holder.undecided {
        switch.subtitle(tr("ASTRAL_PERMISSION_UNDECIDED"))
    } else {
        switch
    }
}

pub fn link_row() -> Row {
    let revoked: usize = plugins().iter().map(|plugin| revoked(plugin).len()).sum();
    let link = row(
        ROUTE,
        tr("ASTRAL_PLUGIN_PERMISSIONS"),
        "res://ic_mana_shield",
        ROW_LINK,
    );

    if revoked == 0 {
        link
    } else {
        link.detail(revoked.to_string())
    }
}

pub fn asks_first() -> bool {
    super::stored_value("ask-permissions")
        .and_then(|value| value.as_bool())
        .unwrap_or(true)
}

pub fn model() -> Page {
    let holders = holders_by_permission();

    if holders.is_empty() {
        return page(
            tr("ASTRAL_PLUGIN_PERMISSIONS"),
            vec![section(
                "",
                vec![row(
                    "permissions.none",
                    tr("ASTRAL_PERMISSIONS_NONE"),
                    "res://ic_mana_shield",
                    ROW_INFO,
                )],
            )],
        );
    }

    let mut sections = vec![section(
        "",
        vec![
            row(
                "ask-permissions",
                tr("ASTRAL_PERMISSION_UNDECIDED"),
                "res://ic_mana_shield",
                ROW_SWITCH,
            )
            .on(asks_first())
            .subtitle(tr("ASTRAL_PERMISSION_ASK_FIRST_SUBTITLE")),
        ],
    )];
    sections.extend(holders.iter().map(|(permission, holders)| {
        let (description, icon) = permission_description(permission);
        let rows = holders
            .iter()
            .map(|holder| holder_row(permission, holder, icon))
            .collect();
        section(&description, rows)
    }));

    page(tr("ASTRAL_PLUGIN_PERMISSIONS"), sections)
}

pub fn action(key: &str) -> Option<Option<String>> {
    let (identifier, permission) = key.strip_prefix(GRANT_SWITCH)?.split_once('/')?;
    let plugin = super::plugin_with_id(identifier)?;
    let off_now = revoked(&plugin)
        .iter()
        .chain(&undecided(&plugin))
        .any(|known| known == permission);
    crate::lua::host::set_permission_revoked(identifier, permission, !off_now);

    if plugin_enabled(&plugin) {
        set_enabled(identifier, true);
    }

    Some(None)
}

#[cfg(test)]
mod tests {
    use super::{GRANT_PREFIX, GRANT_SWITCH};

    #[test]
    fn switch_keys_carry_the_plugin_and_permission() {
        let key = format!("switch.{GRANT_PREFIX}astral.example/discord.messages");
        let (identifier, permission) = key
            .strip_prefix(GRANT_SWITCH)
            .and_then(|rest| rest.split_once('/'))
            .unwrap_or_default();

        assert_eq!(
            (identifier, permission),
            ("astral.example", "discord.messages")
        );
    }
}
