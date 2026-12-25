use std::collections::BTreeMap;
use std::fmt::Write as _;

use astral_core::plugins::package::ApiVersion;
use astral_tools_build::repo;

const LINE_LENGTH: usize = 120;
pub(crate) const FILE: &str = "packages/sdk/introduced.toml";

pub fn table(introduced: &BTreeMap<String, ApiVersion>) -> String {
    let mut versions: BTreeMap<ApiVersion, Vec<&str>> = BTreeMap::new();

    for (name, version) in introduced {
        if *version > ApiVersion::default()
            && (name.starts_with("astral.") || name.starts_with(':'))
        {
            versions.entry(*version).or_default().push(name);
        }
    }

    versions
        .iter()
        .rev()
        .fold(String::new(), |mut text, (version, names)| {
            let quoted: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
            let line = format!("\"{version}\" = [{}]", quoted.join(", "));

            if line.len() <= LINE_LENGTH {
                let _ = writeln!(text, "{line}");
            } else {
                let _ = writeln!(text, "\"{version}\" = [\n\t{},\n]", quoted.join(",\n\t"));
            }

            text
        })
}

pub fn run(check: bool) -> Result<(), String> {
    let path = repo::path(&[FILE]);
    let recorded = std::fs::read_to_string(&path).unwrap_or_default();
    let wanted = table(&keep_recorded(
        crate::api_floor::introduced_now()?,
        &recorded,
    ));

    if std::fs::read_to_string(&path).is_ok_and(|known| known == wanted) {
        return Ok(());
    }

    if check {
        return Err(format!("{FILE} is stale; run astral sdk introduced"));
    }

    std::fs::write(&path, wanted).map_err(|error| format!("{FILE}: {error}"))?;
    println!("wrote {FILE}");

    Ok(())
}

pub fn keep_recorded(
    mut found: BTreeMap<String, ApiVersion>,
    recorded: &str,
) -> BTreeMap<String, ApiVersion> {
    for (name, version) in recorded_versions(recorded) {
        if let Some(current) = found.get_mut(&name) {
            *current = version;
        }
    }

    found
}

pub fn no_later_than_recorded(
    mut found: BTreeMap<String, ApiVersion>,
    recorded: &str,
) -> BTreeMap<String, ApiVersion> {
    for (name, version) in recorded_versions(recorded) {
        if let Some(current) = found.get_mut(&name) {
            *current = (*current).min(version);
        }
    }

    found
}

fn recorded_versions(recorded: &str) -> Vec<(String, ApiVersion)> {
    toml::from_str::<BTreeMap<String, Vec<String>>>(recorded)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(version, names)| ApiVersion::parse(&version).map(|version| (version, names)))
        .flat_map(|(version, names)| names.into_iter().map(move |name| (name, version)))
        .collect()
}
