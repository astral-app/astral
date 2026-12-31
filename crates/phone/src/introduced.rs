use std::collections::BTreeMap;

use astral_core::plugins::package::ApiVersion;
use astral_supply::INTRODUCED;

pub fn after(version: ApiVersion) -> Vec<String> {
    toml::from_str::<BTreeMap<String, Vec<String>>>(INTRODUCED.get())
        .unwrap_or_default()
        .into_iter()
        .filter(|(introduced, _)| {
            ApiVersion::parse(introduced).is_some_and(|introduced| introduced > version)
        })
        .flat_map(|(_, names)| names)
        .filter(|name| name.starts_with("astral."))
        .collect()
}
