use serde_json::Value;

use crate::plugins::package::ApiVersion;

const WITHDRAWN_VERSIONS: &str = "withdrawn_versions";

const PREVIOUS_FIELDS: [&str; 5] = [
    "version",
    "min_api_version",
    "min_discord",
    "base",
    "permissions",
];

pub fn discord_release(version: &str) -> Option<(u32, u32)> {
    let numbers = version
        .trim_start()
        .split(|character: char| !character.is_ascii_digit() && character != '.');
    let mut parts = numbers.into_iter().next()?.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().map_or(Some(0), |minor| minor.parse().ok())?;

    Some((major, minor))
}

pub fn runs_on_discord(package: &Value, discord: &str) -> bool {
    let wanted = package
        .get("min_discord")
        .and_then(Value::as_str)
        .unwrap_or_default();

    if wanted.is_empty() {
        return true;
    }

    match (discord_release(wanted), discord_release(discord)) {
        (Some(wanted), Some(running)) => wanted <= running,
        _ => true,
    }
}

pub fn supported(package: &Value, api: ApiVersion, discord: &str) -> bool {
    let wanted = package
        .get("min_api_version")
        .and_then(Value::as_str)
        .unwrap_or_default();

    (wanted.is_empty() || ApiVersion::parse(wanted).is_some_and(|wanted| wanted <= api))
        && runs_on_discord(package, discord)
}

pub fn withdrawn(entry: &Value) -> bool {
    entry
        .get("withdrawn")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn listed_withdrawals<'a>(catalog: &'a Value, identifier: &str) -> impl Iterator<Item = &'a str> {
    catalog
        .get("withdrawn")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(move |entry| entry.get("id").and_then(Value::as_str) == Some(identifier))
        .filter_map(|entry| entry.get("versions").and_then(Value::as_array))
        .flatten()
        .filter_map(Value::as_str)
}

pub fn mark_withdrawn(packages: &mut Value, catalog: &Value) {
    for package in packages.as_array_mut().into_iter().flatten() {
        let identifier = package
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let versions: Vec<String> = listed_withdrawals(catalog, &identifier)
            .map(str::to_owned)
            .collect();

        if versions.is_empty() {
            continue;
        }

        let listed = |entry: &Value| {
            entry
                .get("version")
                .and_then(Value::as_str)
                .is_some_and(|version| versions.iter().any(|withdrawn| withdrawn == version))
        };

        if listed(package) {
            package["withdrawn"] = Value::Bool(true);
        }

        for previous in package
            .get_mut("previous")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            if listed(previous) {
                previous["withdrawn"] = Value::Bool(true);
            }
        }
    }
}

fn offered(entry: &Value, api: ApiVersion, discord: &str) -> bool {
    !withdrawn(entry) && supported(entry, api, discord)
}

pub fn withdrawn_versions(package: &Value) -> Vec<Value> {
    std::iter::once(package)
        .chain(
            package
                .get("previous")
                .and_then(Value::as_array)
                .into_iter()
                .flatten(),
        )
        .filter(|entry| withdrawn(entry))
        .filter_map(|entry| entry.get("version").cloned())
        .collect()
}

pub fn replaces_installed(
    package: &Value,
    installed: &str,
    newer: impl Fn(&str, &str) -> bool,
) -> bool {
    let version = package
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or_default();

    newer(version, installed)
        || package
            .get(WITHDRAWN_VERSIONS)
            .and_then(Value::as_array)
            .is_some_and(|versions| {
                version != installed
                    && versions
                        .iter()
                        .any(|listed| listed.as_str() == Some(installed))
            })
}

pub fn runs_on(package: &Value, platform: &str) -> bool {
    match package.get("platforms").and_then(Value::as_array) {
        Some(platforms) if !platforms.is_empty() => platforms
            .iter()
            .any(|listed| listed.as_str() == Some(platform)),
        _ => true,
    }
}

pub fn version_for(
    package: Value,
    api: ApiVersion,
    platform: &str,
    discord: &str,
) -> Option<Value> {
    if !runs_on(&package, platform) {
        return None;
    }

    let withdrawn = Value::Array(withdrawn_versions(&package));

    if offered(&package, api, discord) {
        let mut chosen = package;
        chosen
            .as_object_mut()?
            .insert(WITHDRAWN_VERSIONS.into(), withdrawn);
        return Some(chosen);
    }

    if package.get("repository").is_some() {
        return None;
    }

    let previous = package
        .get("previous")
        .and_then(Value::as_array)?
        .iter()
        .find(|previous| offered(previous, api, discord))?
        .clone();
    let mut chosen = package;
    let object = chosen.as_object_mut()?;
    object.remove("previous");
    object.remove("withdrawn");
    object.insert(WITHDRAWN_VERSIONS.into(), withdrawn);

    for field in PREVIOUS_FIELDS {
        object.insert(
            field.into(),
            previous.get(field).cloned().unwrap_or(Value::Null),
        );
    }

    Some(chosen)
}
