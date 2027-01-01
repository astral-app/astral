use astral_icon_recipe::Recipe;
use serde::Deserialize;

pub mod apis;
pub mod bundle;

const MAX_DESCRIPTION: usize = 200;
const LOWERCASE_WORDS: [&str; 1] = ["astral"];
const PLUGIN_ID_PREFIX: &str = "astral.";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AddonKind {
    Plugin,
    Internal,
    Pack,
    Theme,
    Bundle,
}

#[derive(Deserialize)]
struct Manifest {
    id: Option<String>,
    name: Option<String>,
    description: Option<String>,
    platforms: Option<Vec<String>>,
    min_discord: Option<String>,
    activate_on: Option<Vec<String>>,
    start: Option<String>,
    permissions: Option<Vec<String>>,
    network_hosts: Option<Vec<String>>,
    synced_storage: Option<Vec<String>>,
}

pub const PLATFORMS: [&str; 2] = ["ios", "android"];

pub fn platform_problems(platforms: &[String]) -> Vec<String> {
    if platforms.is_empty() {
        return vec!["platforms is empty; leave it out to run everywhere".to_owned()];
    }

    platforms
        .iter()
        .filter(|platform| !PLATFORMS.contains(&platform.as_str()))
        .map(|platform| format!("platform \"{platform}\" should be one of {PLATFORMS:?}"))
        .collect()
}

pub fn network_host_problems(permissions: &[String], hosts: &[String]) -> Vec<String> {
    let networked = permissions.iter().any(|permission| permission == "network");

    if networked && hosts.is_empty() {
        return vec![
            "network_hosts is missing; list the hosts the plugin's requests reach, or [\"*\"] when users choose them"
                .to_owned(),
        ];
    }

    if hosts.len() > 1 && hosts.iter().any(|host| host == "*") {
        return vec!["network_hosts has \"*\" beside other hosts; keep only \"*\"".to_owned()];
    }

    hosts
        .iter()
        .filter(|host| host.contains('/') || host.contains(':'))
        .map(|host| {
            format!("network host \"{host}\" should be a host name without a scheme, port or path")
        })
        .collect()
}

pub fn synced_storage_problems(permissions: &[String], keys: &[String]) -> Vec<String> {
    let mut problems = Vec::new();

    if !permissions.iter().any(|permission| permission == "storage") {
        problems.push("synced_storage needs the storage permission".to_owned());
    }

    if keys.is_empty() {
        problems.push("synced_storage is empty; leave it out to sync nothing".to_owned());
    }

    problems
}

fn valid_activation(entry: &str) -> bool {
    let is_event = |name: &str| {
        !name.is_empty()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte == b'_')
    };

    let is_command = |name: &str| {
        !name.is_empty()
            && name.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
            })
    };

    if let Some(name) = entry.strip_prefix("event:") {
        return is_event(name);
    }

    if let Some(name) = entry.strip_prefix("command:") {
        return is_command(name.trim_start_matches('/'));
    }

    entry == "screen:settings"
}

pub fn activation_problems(activate_on: &[String], start: Option<&str>) -> Vec<String> {
    let mut problems: Vec<String> = activate_on
        .iter()
        .filter(|entry| !valid_activation(entry))
        .map(|entry| {
            format!(
                "activate_on entry \"{entry}\" should be \"event:EVENT_NAME\", \"command:/name\" or \"screen:settings\""
            )
        })
        .collect();

    if activate_on.is_empty() {
        problems.push("activate_on is empty; leave it out to start at launch".to_owned());
    }

    if start.is_some() {
        problems.push("start has no effect with activate_on; remove one of them".to_owned());
    }

    problems
}

pub fn min_discord_problems(min_discord: &str) -> Vec<String> {
    let mut parts = min_discord.split('.');

    let numeric = |part: Option<&str>| {
        part.is_some_and(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
    };

    let major = numeric(parts.next());
    let minor = parts.next().is_none_or(|minor| numeric(Some(minor)));

    if major && minor && parts.next().is_none() {
        return Vec::new();
    }

    vec![format!(
        "min_discord \"{min_discord}\" should be a Discord version such as \"358.0\""
    )]
}

pub fn expected_id(kind: AddonKind, folder: &str) -> String {
    match kind {
        AddonKind::Plugin | AddonKind::Internal => format!("{PLUGIN_ID_PREFIX}{folder}"),
        AddonKind::Pack | AddonKind::Theme | AddonKind::Bundle => folder.to_owned(),
    }
}

fn lowercase_brand(word: &str) -> bool {
    let base = word.split('\'').next().unwrap_or(word);

    LOWERCASE_WORDS.contains(&base)
}

fn title_word(word: &str) -> bool {
    lowercase_brand(word)
        || word
            .chars()
            .next()
            .is_some_and(|first| first.is_ascii_uppercase() || first.is_ascii_digit())
}

pub fn name_problems(kind: AddonKind, folder: &str, name: &str) -> Vec<String> {
    let mut problems = Vec::new();

    if name.trim() != name || name.contains("  ") || name.is_empty() {
        problems.push(format!(
            "name \"{name}\" needs single spaces between words and none around them"
        ));
    }

    if let Some(word) = name.split(' ').find(|word| !title_word(word)) {
        problems.push(format!(
            "name \"{name}\" is not Title Case: \"{word}\" starts lowercase"
        ));
    }

    let kebab = name.to_lowercase().replace(' ', "-");

    if kind == AddonKind::Plugin && kebab != folder {
        problems.push(format!(
            "name \"{name}\" does not match its folder {folder}; the name's words, lowercased and joined with -, are the folder"
        ));
    }

    problems
}

pub fn description_problems(description: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let first_upper = description.split(' ').next().is_some_and(|word| {
        lowercase_brand(word) || word.starts_with(|first: char| first.is_uppercase())
    });

    if !first_upper {
        problems.push("description must start with a capital letter".to_owned());
    }

    if !description.ends_with('.') {
        problems.push("description must end with a period".to_owned());
    }

    if description.trim() != description || description.contains("  ") || description.contains('\n')
    {
        problems.push("description must be one line with single spaces".to_owned());
    }

    if description.chars().count() > MAX_DESCRIPTION {
        problems.push(format!(
            "description is longer than {MAX_DESCRIPTION} characters"
        ));
    }

    problems
}

/// What is wrong with the recipe an icon pack redraws Discord's icons by.
fn recipe_problems(manifest: &toml::Table) -> Option<String> {
    let recipe = manifest.get("recipe")?.clone();

    recipe
        .try_into::<Recipe>()
        .map_err(|error| error.message().to_owned())
        .and_then(|recipe| recipe.check())
        .err()
        .map(|problem| format!("recipe: {problem}"))
}

pub fn manifest_problems(kind: AddonKind, folder: &str, text: &str) -> Vec<String> {
    let manifest: Manifest = match toml::from_str(text) {
        Ok(manifest) => manifest,
        Err(error) => return vec![format!("manifest does not parse: {}", error.message())],
    };

    let mut problems = Vec::new();
    let wanted = expected_id(kind, folder);

    match manifest.id.as_deref() {
        Some(id) if id == wanted => {}
        Some(id) => problems.push(format!("id \"{id}\" should be \"{wanted}\"")),
        None => problems.push(format!("id is missing; use \"{wanted}\"")),
    }

    match manifest.name.as_deref() {
        Some(name) => problems.extend(name_problems(kind, folder, name)),
        None => problems.push("name is missing".to_owned()),
    }

    match manifest.description.as_deref() {
        Some(description) => problems.extend(description_problems(description)),
        None => problems.push("description is missing".to_owned()),
    }

    if let Some(platforms) = &manifest.platforms {
        problems.extend(platform_problems(platforms));
    }

    if let Some(min_discord) = &manifest.min_discord {
        problems.extend(min_discord_problems(min_discord));
    }

    if let Some(activate_on) = &manifest.activate_on {
        problems.extend(activation_problems(activate_on, manifest.start.as_deref()));
    }

    problems.extend(network_host_problems(
        manifest.permissions.as_deref().unwrap_or_default(),
        manifest.network_hosts.as_deref().unwrap_or_default(),
    ));

    if let Some(synced_storage) = &manifest.synced_storage {
        problems.extend(synced_storage_problems(
            manifest.permissions.as_deref().unwrap_or_default(),
            synced_storage,
        ));
    }

    if let Ok(table) = toml::from_str::<toml::Table>(text) {
        problems.extend(apis::api_problems(&table));
        problems.extend(recipe_problems(&table));
    }

    problems
}
