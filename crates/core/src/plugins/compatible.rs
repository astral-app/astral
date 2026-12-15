use serde_json::Value;

use crate::plugins::package::ApiVersion;

const PREVIOUS_FIELDS: [&str; 4] = ["version", "min_api_version", "base", "permissions"];

pub fn supported(package: &Value, api: ApiVersion) -> bool {
    let wanted = package
        .get("min_api_version")
        .and_then(Value::as_str)
        .unwrap_or_default();

    wanted.is_empty() || ApiVersion::parse(wanted).is_some_and(|wanted| wanted <= api)
}

pub fn runs_on(package: &Value, platform: &str) -> bool {
    match package.get("platforms").and_then(Value::as_array) {
        Some(platforms) if !platforms.is_empty() => platforms
            .iter()
            .any(|listed| listed.as_str() == Some(platform)),
        _ => true,
    }
}

pub fn version_for(package: Value, api: ApiVersion, platform: &str) -> Option<Value> {
    if !runs_on(&package, platform) {
        return None;
    }

    if supported(&package, api) {
        return Some(package);
    }

    if package.get("repository").is_some() {
        return None;
    }

    let previous = package
        .get("previous")
        .and_then(Value::as_array)?
        .iter()
        .find(|previous| supported(previous, api))?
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
