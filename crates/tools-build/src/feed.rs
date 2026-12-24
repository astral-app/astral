use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::flags::Flags;
use crate::ipa_archive::{Ipa, text};
use crate::macho;

const FIRST_PHOENIX_MAJOR: u64 = 357;
const PRIVACY_SUFFIX: &str = "UsageDescription";
const EXTENSION_FOLDER: &str = ".appex/";
const KEPT_VERSIONS: usize = 5;
const DAY_LENGTH: usize = "2026-12-23".len();
const USAGE: &str = "usage: astral feed app-sources --template <app-repo.toml> --site <directory> --date <ISO date> [--ipa <astral.ipa> --slim <astral-slim.ipa> --url <release download folder> [--description <text>]]";
const SOURCE_OWN_KEYS: [&str; 2] = ["apps", "news"];
const APP_OWN_KEYS: [&str; 2] = ["versions", "appPermissions"];

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Track {
    Every,
    Daily,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Feed {
    file: String,
    track: Track,
    slim: bool,
    name: String,
    identifier: String,
    subtitle: String,
}

struct Template {
    shared: Value,
    feeds: Vec<Feed>,
}

struct Release {
    full: Build,
    slim: Build,
    description: String,
}

struct Build {
    facts: IpaFacts,
    url: String,
}

#[derive(Debug, PartialEq)]
pub struct IpaFacts {
    pub version: String,
    pub build: String,
    pub minimum_os: String,
    pub size: u64,
    pub sha256: String,
    pub entitlements: BTreeSet<String>,
    pub privacy: BTreeMap<String, String>,
}

fn file_sha256(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;

    Ok(crate::hex::lower(&Sha256::digest(bytes)))
}

fn bundles(ipa: &mut Ipa, app: &str) -> Result<Vec<String>, String> {
    let extensions = ipa.ordered_names()?.into_iter().filter_map(|name| {
        name.strip_suffix("Info.plist")
            .filter(|bundle| bundle.starts_with(app) && bundle.ends_with(EXTENSION_FOLDER))
            .map(str::to_owned)
    });

    Ok(std::iter::once(app.to_owned()).chain(extensions).collect())
}

pub fn ipa_facts(path: &Path) -> Result<IpaFacts, String> {
    let size = std::fs::metadata(path)
        .map_err(|error| format!("{}: {error}", path.display()))?
        .len();
    let mut ipa = Ipa::open(path)?;
    let app = ipa.app()?;
    let info = ipa.info(&app)?;
    let mut entitlements = BTreeSet::new();
    let mut privacy = BTreeMap::new();

    for bundle in bundles(&mut ipa, &app)? {
        let info = ipa.info(&bundle)?;
        let executable = text(&info, "CFBundleExecutable");
        let binary = ipa.read(&format!("{bundle}{executable}"))?;
        entitlements.extend(
            macho::entitlement_dictionary(&binary)
                .into_iter()
                .flat_map(|values| values.keys().cloned().collect::<Vec<_>>()),
        );

        for (key, value) in info
            .iter()
            .filter(|(key, _)| key.ends_with(PRIVACY_SUFFIX))
            .filter_map(|(key, value)| Some((key, value.as_string()?)))
        {
            privacy
                .entry(key.clone())
                .or_insert_with(|| value.to_owned());
        }
    }

    Ok(IpaFacts {
        version: text(&info, "CFBundleShortVersionString"),
        build: text(&info, "CFBundleVersion"),
        minimum_os: text(&info, "MinimumOSVersion"),
        size,
        sha256: file_sha256(path)?,
        entitlements,
        privacy,
    })
}

type Permissions = (BTreeSet<String>, BTreeMap<String, String>);

fn listed_permissions(app: &Map<String, Value>) -> Permissions {
    let permissions = app.get("appPermissions").unwrap_or(&Value::Null);
    let entitlements = permissions["entitlements"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let privacy = permissions["privacy"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(key, value)| value.as_str().map(|text| (key.clone(), text.to_owned())))
        .collect();

    (entitlements, privacy)
}

fn add_permissions(app: &mut Map<String, Value>, (new_entitlements, new_privacy): Permissions) {
    let (mut entitlements, mut privacy) = listed_permissions(app);
    entitlements.extend(new_entitlements);
    privacy.extend(new_privacy);
    app.insert(
        "appPermissions".into(),
        json!({ "entitlements": entitlements, "privacy": privacy }),
    );
}

fn ships_phoenix(version: &str) -> bool {
    version
        .split('.')
        .next()
        .and_then(|major| major.parse::<u64>().ok())
        .is_some_and(|major| major >= FIRST_PHOENIX_MAJOR)
}

fn day(date: &str) -> &str {
    date.get(..DAY_LENGTH).unwrap_or(date)
}

fn first_app(source: &mut Value) -> Result<&mut Map<String, Value>, String> {
    source
        .get_mut("apps")
        .and_then(Value::as_array_mut)
        .and_then(|apps| apps.first_mut())
        .and_then(Value::as_object_mut)
        .ok_or_else(|| "the source has no apps".to_owned())
}

fn versions(app: &Map<String, Value>) -> &[Value] {
    app.get("versions")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

fn date(version: &Value) -> &str {
    version["date"].as_str().unwrap_or_default()
}

pub fn follow_daily(daily: &mut Value, every: &mut Value, now: &str) -> Result<bool, String> {
    let every = first_app(every)?;
    let daily = first_app(daily)?;
    add_permissions(daily, listed_permissions(every));
    let newest = versions(daily).first().map(date);
    let finished = versions(every).iter().find(|version| {
        day(date(version)) < day(now) && newest.is_none_or(|listed| date(version) > listed)
    });

    let offered = match (finished, newest) {
        (Some(version), _) => Some(version),
        (None, None) => versions(every).first(),
        (None, Some(_)) => None,
    };

    let Some(version) = offered else {
        return Ok(false);
    };

    let listed = std::iter::once(version)
        .chain(versions(daily))
        .take(KEPT_VERSIONS)
        .cloned()
        .collect();
    daily.insert("versions".into(), Value::Array(listed));

    Ok(true)
}

fn kept_versions(app: &Map<String, Value>, url: &str) -> Vec<Value> {
    versions(app)
        .iter()
        .filter(|entry| entry["downloadURL"] != url)
        .filter(|entry| entry["version"].as_str().is_some_and(ships_phoenix))
        .cloned()
        .collect()
}

pub fn add_version(
    source: &mut Value,
    facts: &IpaFacts,
    url: &str,
    date: &str,
    description: &str,
) -> Result<(), String> {
    if !ships_phoenix(&facts.version) {
        return Err(format!(
            "Discord {} does not ship Phoenix; astral needs {FIRST_PHOENIX_MAJOR} or newer",
            facts.version
        ));
    }

    let app = first_app(source)?;
    let mut versions = kept_versions(app, url);
    let mut entry = Map::new();
    entry.insert("version".into(), json!(facts.version));
    entry.insert("buildVersion".into(), json!(facts.build));
    entry.insert("date".into(), json!(date));
    entry.insert("size".into(), json!(facts.size));
    entry.insert("sha256".into(), json!(facts.sha256));
    entry.insert("downloadURL".into(), json!(url));
    entry.insert("localizedDescription".into(), json!(description));

    if !facts.minimum_os.is_empty() {
        entry.insert("minOSVersion".into(), json!(facts.minimum_os));
    }

    add_permissions(app, (facts.entitlements.clone(), facts.privacy.clone()));
    versions.insert(0, Value::Object(entry));
    versions.truncate(KEPT_VERSIONS);
    app.insert("versions".into(), Value::Array(versions));

    Ok(())
}

pub fn sync_metadata(source: &mut Value, template: &Value) -> Result<(), String> {
    let (Some(source_object), Some(template_object)) =
        (source.as_object_mut(), template.as_object())
    else {
        return Err("the source and template must be JSON objects".into());
    };

    for (key, value) in template_object
        .iter()
        .filter(|(key, _)| !SOURCE_OWN_KEYS.contains(&key.as_str()))
    {
        source_object.insert(key.clone(), value.clone());
    }

    let template_app = template
        .get("apps")
        .and_then(Value::as_array)
        .and_then(|apps| apps.first())
        .and_then(Value::as_object)
        .ok_or("the template has no apps")?;
    let app = first_app(source)?;

    for (key, value) in template_app
        .iter()
        .filter(|(key, _)| !APP_OWN_KEYS.contains(&key.as_str()))
    {
        app.insert(key.clone(), value.clone());
    }

    Ok(())
}

fn read_json(path: &str) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;

    serde_json::from_str(&text).map_err(|error| format!("{path}: {error}"))
}

fn read_template(path: &str) -> Result<Template, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let mut table: toml::Table =
        toml::from_str(&text).map_err(|error| format!("{path}: {error}"))?;
    let feeds = table
        .remove("feeds")
        .ok_or_else(|| format!("{path}: no feeds"))?
        .try_into()
        .map_err(|error| format!("{path}: {error}"))?;
    let shared = serde_json::to_value(table).map_err(|error| format!("{path}: {error}"))?;

    Ok(Template { shared, feeds })
}

fn feed_metadata(shared: &Value, feed: &Feed) -> Value {
    let mut metadata = shared.clone();
    metadata["name"] = json!(feed.name);
    metadata["identifier"] = json!(feed.identifier);
    metadata["subtitle"] = json!(feed.subtitle);

    metadata
}

fn read_feed(site: &Path, shared: &Value, feed: &Feed) -> Result<Value, String> {
    let path = site.join(&feed.file);
    let metadata = feed_metadata(shared, feed);

    let mut source = if path.exists() {
        read_json(&path.display().to_string())?
    } else {
        metadata.clone()
    };

    sync_metadata(&mut source, &metadata)?;

    Ok(source)
}

fn write_feed(site: &Path, feed: &Feed, source: &Value) -> Result<(), String> {
    let path = site.join(&feed.file);
    let rendered = serde_json::to_string_pretty(source).map_err(|error| error.to_string())?;

    path.parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&path, rendered + "\n"))
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn write_feeds(
    site: &Path,
    template: &Template,
    release: Option<&Release>,
    now: &str,
) -> Result<(), String> {
    let (every, daily): (Vec<&Feed>, Vec<&Feed>) = template
        .feeds
        .iter()
        .partition(|feed| feed.track == Track::Every);
    let mut sources = Vec::with_capacity(every.len());

    for feed in every {
        let mut source = read_feed(site, &template.shared, feed)?;

        if let Some(release) = release {
            let build = if feed.slim {
                &release.slim
            } else {
                &release.full
            };

            add_version(
                &mut source,
                &build.facts,
                &build.url,
                now,
                &release.description,
            )?;
            println!("{}: added {}", feed.file, build.facts.version);
        }

        write_feed(site, feed, &source)?;
        sources.push((feed.slim, source));
    }

    for feed in daily {
        let mut source = read_feed(site, &template.shared, feed)?;
        let (_, every) = sources
            .iter_mut()
            .find(|(slim, _)| *slim == feed.slim)
            .ok_or_else(|| format!("{}: no source with every build", feed.file))?;

        let verb = if follow_daily(&mut source, every, now)? {
            "now offers"
        } else {
            "still offers"
        };

        write_feed(site, feed, &source)?;
        println!(
            "{}: {verb} {}",
            feed.file, source["apps"][0]["versions"][0]["version"]
        );
    }

    Ok(())
}

fn read_build(ipa: &str, folder: &str) -> Result<Build, String> {
    let path = Path::new(ipa);
    let file = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("{ipa}: not a file"))?;

    Ok(Build {
        facts: ipa_facts(path)?,
        url: format!("{}/{file}", folder.trim_end_matches('/')),
    })
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let [command, rest @ ..] = arguments else {
        return Err(USAGE.into());
    };

    if command != "app-sources" {
        return Err(USAGE.into());
    }

    let flags = Flags::new("feed app-sources")
        .string("site", "")
        .string("template", "")
        .string("ipa", "")
        .string("slim", "")
        .string("url", "")
        .string("date", "")
        .string("description", "")
        .parse(rest)?;
    let (site, template) = (flags.get("site"), flags.get("template"));
    let build = ["ipa", "slim", "url"].map(|name| flags.get(name));
    let given = build.iter().filter(|value| !value.is_empty()).count();

    if [&site, &template, &flags.get("date")]
        .iter()
        .any(|value| value.is_empty())
        || ![0, build.len()].contains(&given)
    {
        return Err(USAGE.into());
    }

    let template = read_template(&template)?;

    let release = if given == 0 {
        None
    } else {
        let [ipa, slim, url] = &build;

        Some(Release {
            full: read_build(ipa, url)?,
            slim: read_build(slim, url)?,
            description: flags.get("description"),
        })
    };

    write_feeds(
        Path::new(&site),
        &template,
        release.as_ref(),
        &flags.get("date"),
    )
}

#[cfg(test)]
mod tests {
    use super::sync_metadata;
    use serde_json::json;

    #[test]
    fn template_metadata_replaces_the_live_source_but_keeps_its_versions() {
        let mut live = json!({
            "name": "old", "iconURL": "old.png", "news": ["kept"],
            "apps": [{"iconURL": "old.png", "versions": [{"version": "1"}], "appPermissions": {"privacy": {"a": "b"}}}],
        });
        let template = json!({
            "name": "new", "iconURL": "new.png", "news": [],
            "apps": [{"iconURL": "new.png", "versions": [], "appPermissions": {}}],
        });
        sync_metadata(&mut live, &template).unwrap();
        assert_eq!(live["name"], "new");
        assert_eq!(live["iconURL"], "new.png");
        assert_eq!(live["news"], json!(["kept"]));
        assert_eq!(live["apps"][0]["iconURL"], "new.png");
        assert_eq!(live["apps"][0]["versions"], json!([{"version": "1"}]));
        assert_eq!(
            live["apps"][0]["appPermissions"],
            json!({"privacy": {"a": "b"}})
        );
    }
}
