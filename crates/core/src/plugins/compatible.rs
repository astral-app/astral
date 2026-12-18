use serde_json::Value;

use crate::plugins::package::ApiVersion;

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

    if supported(&package, api, discord) {
        return Some(package);
    }

    if package.get("repository").is_some() {
        return None;
    }

    let previous = package
        .get("previous")
        .and_then(Value::as_array)?
        .iter()
        .find(|previous| supported(previous, api, discord))?
        .clone();
    let mut chosen = package;
    let object = chosen.as_object_mut()?;
    object.remove("previous");

    for field in PREVIOUS_FIELDS {
        object.insert(
            field.into(),
            previous.get(field).cloned().unwrap_or(Value::Null),
        );
    }

    Some(chosen)
}
