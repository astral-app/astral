#[derive(Debug, PartialEq, Eq)]
pub struct ApiName<'a> {
    pub name: &'a str,
    pub major: u64,
    pub minor: u64,
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'.'
        })
}

pub fn api_name(spec: &str) -> Option<ApiName<'_>> {
    let (name, version) = spec.split_once('@')?;
    let (major, minor) = version.split_once('.').unwrap_or((version, "0"));

    valid_name(name).then_some(ApiName {
        name,
        major: major.parse().ok()?,
        minor: minor.parse().ok()?,
    })
}

pub fn api_satisfies(provided: &str, wanted: &str) -> bool {
    match (api_name(provided), api_name(wanted)) {
        (Some(provided), Some(wanted)) => {
            provided.name == wanted.name
                && provided.major == wanted.major
                && provided.minor >= wanted.minor
        }
        _ => false,
    }
}

pub fn api_entries(manifest: &toml::Table, section: &str) -> Vec<String> {
    let entries = manifest
        .get(section)
        .and_then(toml::Value::as_table)
        .and_then(|table| table.get("api"));

    match entries {
        Some(toml::Value::String(single)) => vec![single.clone()],
        Some(toml::Value::Array(many)) => many
            .iter()
            .filter_map(toml::Value::as_str)
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

pub fn api_problems(manifest: &toml::Table) -> Vec<String> {
    ["provides", "uses"]
        .into_iter()
        .flat_map(|section| {
            api_entries(manifest, section)
                .into_iter()
                .filter(|spec| api_name(spec).is_none())
                .map(move |spec| {
                    format!(
                        "[{section}] api \"{spec}\" should look like \"name@1\" or \"name@1.2\" (lowercase name)"
                    )
                })
        })
        .collect()
}

pub fn unmet_uses<'a>(
    uses: &'a [String],
    provided: impl Iterator<Item = &'a String> + Clone,
) -> Vec<&'a String> {
    uses.iter()
        .filter(|wanted| {
            !provided
                .clone()
                .any(|provided| api_satisfies(provided, wanted))
        })
        .collect()
}
