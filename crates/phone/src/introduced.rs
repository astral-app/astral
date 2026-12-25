use std::collections::BTreeMap;

use astral_core::plugins::package::ApiVersion;

const INTRODUCED: &str = include_str!("../../../packages/sdk/introduced.toml");

pub fn after(version: ApiVersion) -> Vec<String> {
    toml::from_str::<BTreeMap<String, Vec<String>>>(INTRODUCED)
        .unwrap_or_default()
        .into_iter()
        .filter(|(introduced, _)| {
            ApiVersion::parse(introduced).is_some_and(|introduced| introduced > version)
        })
        .flat_map(|(_, names)| names)
        .filter(|name| name.starts_with("astral."))
        .collect()
}
