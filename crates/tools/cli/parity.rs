use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::e2e::{self, Device};
use crate::flags::Flags;
use crate::parity_page::{self, Pending, Scores};
use crate::plugin_walk::{self, Problems, Walk};
use crate::studio_phone::{Look, now_ms, start_phone};
use crate::{repo, side_by_side};

const SCENARIOS: &str = "packages/e2e";
const REFERENCES: &str = "packages/e2e/references";
const ANDROID_REFERENCES: &str = "packages/e2e/references/android";
const ACCEPTED: &str = "packages/e2e/accepted.toml";
const CONTROLS: &str = "packages/e2e/controls.toml";
const CAPTURES: &str = "apps/web/screens";
const PLUGINS: &str = "packages/addons/plugins";
const SCORES: &str = "packages/e2e/scores.toml";
const PENDING: &str = "packages/e2e/pending.toml";
const DEAD_ON: &str = " does nothing when pressed on ";
const RECORDED_TEXT: &str = "nice work";
const WALKED: &str = "packages/e2e/plugins.toml";

const UNSIMULATED: [&str; 5] = [
    "astral.ai.",
    "astral.intents.",
    "astral.speech.",
    "astral.ui.picture_in_picture",
    "astral.vision.",
];

const PAGE: &str = "docs/developer/studio-parity.mdx";
const FIRST_ASTRAL_NODE: i64 = 1_000_000_000;
const LONG_NUMBER: usize = 5;
pub const SETTLE_LIMIT: Duration = Duration::from_secs(4);
pub const SETTLE_POLL: Duration = Duration::from_millis(300);
const REPORTED: usize = 25;
const COUNTED: [&str; 3] = ["astral.overlay.", "astral.sheet.", "astral.slider."];
const IDENTIFIER: &str = "accessibilityId";

const PERSONAL: [&str; 5] = [
    "connection-",
    "expression.emoji:",
    "external-reports",
    "settings-build-overrides",
    "restore-subscription",
];

const DISCORD_MEDIA: &str = "https://cdn.discordapp.com/";
const DISCORDS_OWN: &str = ".discord";
const OUR_PLUGINS: [&str; 2] = ["astral.e2e-probe", "astral.e2e-poster"];
const VOLATILE: [&str; 4] = ["on", "offset", "contentOffset", "scrollTo"];

type Walked = BTreeMap<String, parity_page::Walked>;

#[derive(Clone, Copy, PartialEq)]
enum Platform {
    Iphone,
    Android,
}

impl Platform {
    fn of(device: Device) -> Platform {
        if device == Device::Avd {
            Platform::Android
        } else {
            Platform::Iphone
        }
    }

    fn references(self) -> &'static str {
        match self {
            Platform::Iphone => REFERENCES,
            Platform::Android => ANDROID_REFERENCES,
        }
    }

    fn look(self) -> Look {
        match self {
            Platform::Iphone => Look::default(),
            Platform::Android => Look {
                android: true,
                theme: "light".to_owned(),
                ..Look::default()
            },
        }
    }

    fn name(self) -> &'static str {
        match self {
            Platform::Iphone => "iphone",
            Platform::Android => "android",
        }
    }

    fn area(self, name: &str) -> String {
        match self {
            Platform::Iphone => name.to_owned(),
            Platform::Android => format!("{name}-android"),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Shown {
    pub step: usize,
    pub astral: Vec<Node>,
    pub discord: BTreeMap<String, Map<String, Value>>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Node {
    pub path: String,
    pub props: Map<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Reference {
    pub discord: String,
    #[serde(default)]
    pub astral: String,
    pub screens: Vec<Shown>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Accepted {
    #[serde(default)]
    pub difference: Vec<AcceptedDifference>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcceptedDifference {
    pub control: String,
    pub property: Option<String>,
    pub reason: String,
    pub recorded_before: Option<String>,
}

fn version_parts(version: &str) -> Vec<u32> {
    version
        .split('.')
        .filter_map(|part| part.parse().ok())
        .collect()
}

impl AcceptedDifference {
    fn names(&self, control: &str, property: &str) -> bool {
        let named = match self.control.strip_suffix('*') {
            Some(prefix) => control.starts_with(prefix),
            None => control == self.control,
        };

        named
            && self
                .property
                .as_deref()
                .is_none_or(|wanted| wanted == property)
    }

    fn covers_recording(&self, astral: &str) -> bool {
        self.recorded_before
            .as_deref()
            .is_none_or(|first| version_parts(astral) < version_parts(first))
    }

    fn label(&self) -> String {
        match &self.property {
            Some(property) => format!("{} {property}", self.control),
            None => self.control.clone(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Controls {
    pub named: Vec<String>,
    #[serde(default)]
    pub left_out: BTreeMap<String, String>,
    #[serde(default)]
    pub unanswered: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Score {
    pub same: usize,
    pub total: usize,
    pub accepted: usize,
    pub differences: Vec<String>,
    pub excused: BTreeSet<String>,
}

impl Score {
    pub fn percent(&self) -> f64 {
        if self.total == 0 {
            100.0
        } else {
            self.same as f64 * 100.0 / self.total as f64
        }
    }

    fn add(&mut self, other: Score) {
        self.same += other.same;
        self.total += other.total;
        self.accepted += other.accepted;
        self.differences.extend(other.differences);
        self.excused.extend(other.excused);
    }

    fn excuse(&mut self, accepted: &Accepted, control: &str, property: &str) -> bool {
        let excuses = accepted.excusing(control, property);

        if excuses.is_empty() {
            return false;
        }

        self.accepted += 1;
        self.excused.extend(excuses);
        true
    }
}

pub fn masked(identifier: &str) -> String {
    let mut masked = String::with_capacity(identifier.len());
    let mut digits = String::new();

    for character in identifier.chars().chain(['\0']) {
        if character.is_ascii_digit() {
            digits.push(character);
            continue;
        }

        if digits.len() >= LONG_NUMBER {
            masked.push('#');
        } else {
            masked.push_str(&digits);
        }

        digits.clear();

        if character != '\0' {
            masked.push(character);
        }
    }

    masked
}

fn named(identifier: &str) -> String {
    let counted = COUNTED
        .iter()
        .find_map(|prefix| Some((prefix, identifier.strip_prefix(prefix)?)));

    match counted {
        Some((prefix, rest)) => {
            let rest = rest.trim_start_matches(|character: char| character.is_ascii_digit());
            format!("{prefix}#{}", masked(rest))
        }
        None => masked(identifier),
    }
}

fn is_control_name(identifier: &str) -> bool {
    !identifier.is_empty()
        && !PERSONAL.iter().any(|prefix| identifier.starts_with(prefix))
        && identifier
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-:#".contains(&byte))
}

fn identifier(node: &Value) -> &str {
    node["props"][IDENTIFIER].as_str().unwrap_or_default()
}

fn is_layout(value: &Value) -> bool {
    match value {
        Value::Number(_) | Value::Bool(_) => true,
        Value::String(text) => matches!(
            text.as_str(),
            "fill" | "fit" | "auto" | "row" | "column" | "center" | "start" | "end" | "stretch"
        ),
        _ => false,
    }
}

fn children(node: &Value) -> impl Iterator<Item = &Value> {
    node["children"].as_array().into_iter().flatten()
}

fn named_addons<'a>(node: &'a Value, found: &mut BTreeSet<&'a str>) {
    let name = identifier(node);

    if let Some((_, addon)) = name
        .split_once(".plugin.")
        .or_else(|| name.split_once(".pack."))
    {
        found.insert(addon);
    }

    children(node).for_each(|child| named_addons(child, found));
}

fn shows_other_addon(node: &Value) -> bool {
    let mut addons = BTreeSet::new();
    named_addons(node, &mut addons);

    addons.len() == 1
        && !addons
            .iter()
            .any(|addon| OUR_PLUGINS.contains(addon) || addon.ends_with(DISCORDS_OWN))
}

fn astral_nodes(node: &Value, path: &str, found: &mut Vec<Node>) {
    let mut props = node["props"].as_object().cloned().unwrap_or_default();
    props.retain(|name, value| {
        !VOLATILE.contains(&name.as_str())
            && !value
                .as_str()
                .is_some_and(|text| text.starts_with(DISCORD_MEDIA))
    });

    let own = match identifier(node) {
        "" => String::new(),
        identifier => {
            let name = named(identifier);
            props.insert(IDENTIFIER.to_owned(), Value::String(name.clone()));
            name
        }
    };

    let path = match (path, own.as_str()) {
        ("", "") => "page".to_owned(),
        ("", own) => own.to_owned(),
        (path, "") => path.to_owned(),
        (path, own) => format!("{path}{own}"),
    };

    props.insert("kind".to_owned(), node["kind"].clone());
    found.push(Node {
        path: path.clone(),
        props,
    });

    for (index, child) in children(node)
        .filter(|child| !shows_other_addon(child))
        .enumerate()
    {
        astral_nodes(child, &format!("{path}/{index}:"), found);
    }
}

fn collect(node: &Value, shown: &mut Shown) {
    if node["id"]
        .as_i64()
        .is_some_and(|id| id >= FIRST_ASTRAL_NODE)
    {
        astral_nodes(node, "", &mut shown.astral);
        return;
    }

    let name = masked(identifier(node));

    if is_control_name(&name) {
        let props: Map<String, Value> = node["props"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(key, value)| !VOLATILE.contains(&key.as_str()) && is_layout(value))
            .map(|(key, value)| (key.clone(), value.clone()))
            .chain([("kind".to_owned(), node["kind"].clone())])
            .collect();
        shown.discord.entry(name).or_insert(props);
    }

    children(node).for_each(|child| collect(child, shown));
}

pub fn shown(step: usize, tree: &Value) -> Shown {
    let mut shown = Shown {
        step,
        ..Shown::default()
    };

    collect(tree, &mut shown);
    shown.astral.sort_by(|one, other| one.path.cmp(&other.path));
    shown
}

impl Accepted {
    pub fn for_recording(&self, astral: &str) -> Accepted {
        Accepted {
            difference: self
                .difference
                .iter()
                .filter(|accepted| accepted.covers_recording(astral))
                .cloned()
                .collect(),
        }
    }

    fn excusing(&self, control: &str, property: &str) -> BTreeSet<String> {
        self.difference
            .iter()
            .filter(|accepted| accepted.names(control, property))
            .map(AcceptedDifference::label)
            .collect()
    }

    pub fn unneeded<'a>(&self, scores: impl Iterator<Item = &'a Score>) -> Vec<String> {
        let needed: BTreeSet<&String> = scores.flat_map(|score| &score.excused).collect();

        self.difference
            .iter()
            .map(AcceptedDifference::label)
            .filter(|label| !needed.contains(label))
            .collect()
    }

    pub fn unexplained(&self) -> Option<&str> {
        self.difference
            .iter()
            .find(|accepted| accepted.reason.trim().is_empty())
            .map(|accepted| accepted.control.as_str())
    }
}

fn compare_props(
    control: &str,
    phone: &Map<String, Value>,
    studio: Option<&Map<String, Value>>,
    accepted: &Accepted,
) -> Score {
    let mut score = Score::default();

    let Some(studio) = studio else {
        if !score.excuse(accepted, control, "") {
            score.total = phone.len().max(1);
            score.differences.push(format!("{control} is missing"));
        }

        return score;
    };

    let names: BTreeSet<&String> = phone.keys().chain(studio.keys()).collect();

    for name in names {
        let (wanted, found) = (phone.get(name), studio.get(name));

        if wanted == found {
            score.same += 1;
            score.total += 1;
        } else if !score.excuse(accepted, control, name) {
            score.total += 1;
            let text = |value: Option<&Value>| value.map_or("unset".into(), Value::to_string);
            score.differences.push(format!(
                "{control} {name}: phone {}, studio {}",
                text(wanted),
                text(found)
            ));
        }
    }

    score
}

pub fn compare_discord(phone: &Shown, studio: &Shown, accepted: &Accepted) -> Score {
    let mut score = Score::default();

    for (control, props) in &phone.discord {
        score.add(compare_props(
            control,
            props,
            studio.discord.get(control),
            accepted,
        ));
    }

    score
}

fn said(node: &Node) -> String {
    ["text", "uri"]
        .iter()
        .find_map(|name| node.props.get(*name)?.as_str())
        .map(|words| format!(": {words}"))
        .unwrap_or_default()
}

pub fn compare_astral(phone: &Shown, studio: &Shown, accepted: &Accepted) -> Score {
    let mut score = Score::default();
    let mut remaining: BTreeMap<&str, Vec<&Node>> = BTreeMap::new();

    for node in studio.astral.iter().rev() {
        remaining.entry(&node.path).or_default().push(node);
    }

    for node in &phone.astral {
        let found = remaining.get_mut(node.path.as_str()).and_then(Vec::pop);
        score.add(compare_props(
            &node.path,
            &node.props,
            found.map(|found| &found.props),
            accepted,
        ));
    }

    for extra in remaining.into_values().flatten() {
        if !score.excuse(accepted, &extra.path, "") {
            score.total += 1;
            score.differences.push(format!(
                "{} is only on the studio{}",
                extra.path,
                said(extra)
            ));
        }
    }

    score
}

fn settled(device: Device) -> Result<Value, String> {
    let deadline = Instant::now() + SETTLE_LIMIT;

    let read = || -> Result<Value, String> {
        serde_json::from_str(&e2e::astral(device, &["dev", "screen", "--json"])?)
            .map_err(|error| format!("Failed to read the screen: {error}"))
    };

    let mut last = read()?;

    while Instant::now() < deadline {
        std::thread::sleep(SETTLE_POLL);
        let next = read()?;

        if next == last {
            break;
        }

        last = next;
    }

    Ok(last)
}

fn screens(device: Device, look: &Look, file: &Path) -> Result<Vec<Shown>, String> {
    let mut screens = Vec::new();
    e2e::play(device, look, file, &mut |index, step| {
        if step.settles() {
            screens.push(shown(index + 1, &settled(device)?));
        }

        Ok(())
    })?;
    Ok(screens)
}

fn stem(file: &Path) -> String {
    file.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn reference_path(platform: Platform, file: &Path) -> PathBuf {
    Path::new(platform.references()).join(format!("{}.toml", stem(file)))
}

fn scenarios(named: &[String]) -> Result<Vec<PathBuf>, String> {
    if !named.is_empty() {
        return Ok(named.iter().map(PathBuf::from).collect());
    }

    let mut files: Vec<PathBuf> = std::fs::read_dir(SCENARIOS)
        .map_err(|error| format!("{SCENARIOS}: {error}"))?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "toml")
                && path != Path::new(ACCEPTED)
                && path != Path::new(SCORES)
                && path != Path::new(CONTROLS)
                && path != Path::new(PENDING)
                && path != Path::new(WALKED)
        })
        .collect();
    files.sort();
    Ok(files)
}

fn other_plugins(device: Device) -> Result<Vec<String>, String> {
    let status: Value = serde_json::from_str(&e2e::astral(device, &["dev", "status"])?)
        .map_err(|error| format!("Failed to read the status: {error}"))?;

    Ok(status["plugins"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|plugin| {
            plugin["enabled"] == true
                && plugin["internal"] != true
                && !OUR_PLUGINS.iter().any(|ours| plugin["id"] == *ours)
        })
        .filter_map(|plugin| plugin["id"].as_str().map(str::to_owned))
        .collect())
}

fn record(device: Device, files: &[PathBuf]) -> Result<(), String> {
    let references = Platform::of(device).references();
    std::fs::create_dir_all(references).map_err(|error| format!("{references}: {error}"))?;
    let paused = other_plugins(device)?;
    println!("turning off for the recording: {}", paused.join(" "));
    let result = paused
        .iter()
        .try_for_each(|plugin| e2e::astral(device, &["dev", "disable", plugin]).map(|_| ()))
        .and_then(|()| e2e::astral(device, &["dev", "locale", "en-US"]).map(|_| ()))
        .and_then(|()| {
            files
                .iter()
                .try_for_each(|file| record_scenario(device, file))
        });

    for plugin in &paused {
        if let Err(error) = e2e::astral(device, &["dev", "enable", plugin]) {
            eprintln!("turn {plugin} back on by hand: {error}");
        }
    }

    e2e::astral(device, &["dev", "locale", "reset"])?;
    result
}

fn astral_version() -> Result<String, String> {
    std::fs::read_to_string(repo::path(&["version.txt"]))
        .map(|version| version.trim().to_owned())
        .map_err(|error| format!("version.txt: {error}"))
}

fn record_scenario(device: Device, file: &Path) -> Result<(), String> {
    let reference = Reference {
        discord: String::new(),
        astral: astral_version()?,
        screens: screens(device, &Look::default(), file)?,
    };

    let path = reference_path(Platform::of(device), file);
    let text = toml::to_string(&reference).map_err(|error| error.to_string())?;
    std::fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))?;
    println!("wrote {}", path.display());
    Ok(())
}

fn read_toml<T: for<'de> Deserialize<'de> + Default>(path: &str) -> Result<T, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text).map_err(|error| format!("{path}: {error}")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(error) => Err(format!("{path}: {error}")),
    }
}

fn recorded_on(file: &Path) -> Result<Vec<Platform>, String> {
    let platforms: Vec<Platform> = [Platform::Iphone, Platform::Android]
        .into_iter()
        .filter(|platform| reference_path(*platform, file).is_file())
        .collect();

    if platforms.is_empty() {
        return Err(format!("{}: record it on a phone", file.display()));
    }

    Ok(platforms)
}

fn compare_scenario(
    platform: Platform,
    file: &Path,
    accepted: &Accepted,
) -> Result<[Score; 2], String> {
    let path = reference_path(platform, file);
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("{}: {error}; record it on a phone", path.display()))?;
    let reference: Reference =
        toml::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    let accepted = &accepted.for_recording(&reference.astral);
    let studio = screens(Device::Studio, &platform.look(), file)?;
    let mut scores = [Score::default(), Score::default()];

    for phone in &reference.screens {
        let empty = Shown::default();
        let found = studio
            .iter()
            .find(|screen| screen.step == phone.step)
            .unwrap_or(&empty);
        scores[0].add(compare_astral(phone, found, accepted));
        scores[1].add(compare_discord(phone, found, accepted));
    }

    Ok(scores)
}

pub fn unstarted_plugins(status: &Value) -> Vec<String> {
    status["plugins"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|plugin| plugin["running"] != true || plugin["failed"] == true)
        .map(|plugin| {
            format!(
                "{} does not start: {}",
                plugin["id"].as_str().unwrap_or_default(),
                plugin["error"].as_str().unwrap_or_default()
            )
        })
        .collect()
}

#[derive(Default, Deserialize)]
struct Manifest {
    id: String,
    name: String,
}

pub fn plugin_folders() -> Result<Vec<String>, String> {
    let mut folders: Vec<String> = std::fs::read_dir(PLUGINS)
        .map_err(|error| format!("{PLUGINS}: {error}"))?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.join("manifest.toml").is_file())
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    folders.sort();

    Ok(folders)
}

fn plugin_names() -> Result<BTreeMap<String, String>, String> {
    plugin_folders()?
        .iter()
        .map(|folder| {
            let manifest: Manifest = read_toml(&format!("{folder}/manifest.toml"))?;
            Ok((manifest.id, manifest.name))
        })
        .collect()
}

fn walk_every_plugin(platform: Platform) -> Result<Walk, String> {
    let names = plugin_names()?;
    let Walk {
        mut problems,
        shown,
    } = plugin_walk::walk(&plugin_folders()?, &platform.look())?;
    problems.retain(|id, _| names.contains_key(id));

    if problems.len() < names.len() {
        return Err(format!(
            "{} of {} plugins are installed",
            problems.len(),
            names.len()
        ));
    }

    Ok(Walk { problems, shown })
}

fn walk_score(problems: &Problems) -> Score {
    Score {
        same: problems.values().filter(|found| found.is_empty()).count(),
        total: problems.len(),
        accepted: 0,
        excused: BTreeSet::new(),
        differences: problems
            .iter()
            .flat_map(|(id, found)| found.iter().map(move |line| format!("{id}: {line}")))
            .collect(),
    }
}

fn count_walked(walks: &[(Platform, Walk)]) -> Result<Walked, String> {
    let mut walked = Walked::new();
    let calls = unsimulated_calls()?;

    for (platform, walk) in walks {
        for (id, found) in &walk.problems {
            let counted = walked.entry(id.clone()).or_default();
            counted.shows |= walk.shown.contains(id);
            counted.unsimulated = calls.get(id).cloned().unwrap_or_default();
            counted
                .errors
                .insert(platform.name().to_owned(), found.len());
        }
    }

    Ok(walked)
}

fn unsimulated_calls() -> Result<BTreeMap<String, Vec<String>>, String> {
    let mut calls = BTreeMap::new();

    for folder in plugin_folders()? {
        let folder = Path::new(&folder);
        let manifest: Manifest = read_toml(&folder.join("manifest.toml").to_string_lossy())?;
        let source = std::fs::read_to_string(folder.join("main.lua")).unwrap_or_default();
        let used = UNSIMULATED
            .iter()
            .filter(|call| source.contains(**call))
            .map(|call| call.trim_end_matches('.').to_owned())
            .collect();
        calls.insert(manifest.id, used);
    }

    Ok(calls)
}

fn current_page() -> Result<String, String> {
    Ok(parity_page::page(
        &read_toml(SCORES)?,
        &read_toml(WALKED)?,
        &plugin_names()?,
        &read_toml(ACCEPTED)?,
        &read_toml(CONTROLS)?,
        &read_toml(PENDING)?,
    ))
}

fn write(path: &str, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|error| format!("{path}: {error}"))
}

fn format_toml(path: &str) -> Result<(), String> {
    let formatted = std::process::Command::new("taplo")
        .args(["format", path])
        .output()
        .map_err(|error| format!("taplo: {error}"))?;

    if formatted.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&formatted.stderr).into_owned())
    }
}

fn check_page() -> Result<(), String> {
    let written = std::fs::read_to_string(PAGE).map_err(|error| format!("{PAGE}: {error}"))?;

    if written == current_page()? {
        Ok(())
    } else {
        Err(format!("{PAGE} is out of date: run astral parity --update"))
    }
}

pub fn controls_score(controls: &Controls, drawn: &[Vec<u8>]) -> Score {
    let mut score = Score::default();

    for name in &controls.named {
        if controls.left_out.contains_key(name) {
            score.accepted += 1;
            continue;
        }

        let found = drawn.iter().any(|batch| {
            batch
                .windows(name.len())
                .any(|part| part == name.as_bytes())
        });
        score.total += 1;

        if found {
            score.same += 1;
        } else {
            score.differences.push(format!("{name} is on no screen"));
        }
    }

    score
}

fn without_ids(name: &str) -> String {
    name.split([':', '-', '.', ' '])
        .map(|part| {
            let is_id = part.len() >= LONG_NUMBER && part.bytes().all(|byte| byte.is_ascii_digit());

            if is_id { "#" } else { part }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn answered_controls(asked: &Controls) -> Result<Score, String> {
    let state = repo::scratch()?;
    let mut phone = start_phone(&state.0, &Look::default(), &[])?;
    let mut controls: BTreeMap<String, (bool, &str)> = BTreeMap::new();

    for screen in astral_phone::SCREENS {
        phone.visit(screen.route);
        phone.tick(now_ms());

        for (name, answers) in phone.controls() {
            let name = without_ids(&name);

            if !name.starts_with("astral ") && !name.starts_with("settings row astral") {
                controls.entry(name).or_insert((false, screen.route)).0 |= answers;
            }
        }
    }

    let mut score = Score::default();

    for (name, (answers, route)) in controls {
        if !answers && asked.unanswered.contains_key(&name) {
            score.accepted += 1;
            continue;
        }

        score.total += 1;

        if answers {
            score.same += 1;
        } else {
            score.differences.push(format!("{name}{DEAD_ON}{route}"));
        }
    }

    Ok(score)
}

fn pending(areas: &[(String, String, Score)]) -> Pending {
    let mut pending = Pending::new();

    for (control, route) in areas
        .iter()
        .flat_map(|(_, _, score)| &score.differences)
        .filter(|line| !line.contains(RECORDED_TEXT))
        .filter_map(|line| line.split_once(DEAD_ON))
    {
        pending
            .entry(route.to_owned())
            .or_default()
            .push(control.to_owned());
    }

    pending
}

fn captured() -> Result<Vec<Vec<u8>>, String> {
    let mut batches = Vec::new();

    for entry in std::fs::read_dir(CAPTURES).map_err(|error| format!("{CAPTURES}: {error}"))? {
        let path = entry.map_err(|error| error.to_string())?.path();

        if path.extension().is_none_or(|extension| extension != "bin") {
            continue;
        }

        let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        batches.extend(astral_core::wire::capture::decode(&bytes)?.batches);
    }

    Ok(batches)
}

pub fn known_controls() -> Result<Vec<String>, String> {
    let controls: Controls = read_toml(CONTROLS)?;

    Ok(controls.named)
}

pub fn write_controls(data: &[u8]) -> Result<(), String> {
    let mut controls: Controls = read_toml(CONTROLS)?;
    controls.named = astral_tools_build::controls::named_controls(data);
    let text = toml::to_string_pretty(&controls)
        .map_err(|error| error.to_string())?
        .replace("\n    ", "\n\t");
    std::fs::write(CONTROLS, text).map_err(|error| format!("{CONTROLS}: {error}"))?;
    println!("{CONTROLS}: {} controls", controls.named.len());
    Ok(())
}

fn rounded(percent: f64) -> f64 {
    (percent * 100.0).floor() / 100.0
}

/// One part of the comparison, which a process of its own answers.
enum Part {
    Walk(Platform),
    Answered,
    Scenario(PathBuf, Platform),
}

impl Part {
    fn command(&self) -> Vec<String> {
        let words = match self {
            Part::Walk(platform) => vec!["walk", platform.name()],
            Part::Answered => vec!["answered"],
            Part::Scenario(file, platform) => {
                let mut command = Part::words(&["scenario", platform.name()]);
                command.push(file.to_string_lossy().into_owned());
                return command;
            }
        };

        Part::words(&words)
    }

    fn words(words: &[&str]) -> Vec<String> {
        ["parity"]
            .iter()
            .chain(words)
            .map(|word| (*word).to_owned())
            .collect()
    }
}

#[derive(Deserialize, Serialize)]
enum Answer {
    Walk(Walk),
    Answered(Score),
    Scenario([Score; 2]),
}

fn platform_named(name: &str) -> Result<Platform, String> {
    [Platform::Iphone, Platform::Android]
        .into_iter()
        .find(|known| known.name() == name)
        .ok_or_else(|| format!("{name} is not iphone or android"))
}

fn walked_areas(walks: &[(Platform, Walk)]) -> Vec<(String, String, Score)> {
    walks
        .iter()
        .map(|(platform, walk)| {
            (
                "plugins".into(),
                platform.area("walked"),
                walk_score(&walk.problems),
            )
        })
        .filter(|(_, _, score): &(_, _, Score)| score.total > 0)
        .collect()
}

type Compared = (Vec<(Platform, Walk)>, Vec<(String, String, Score)>);

/// Compares everything, the longest parts first so the short ones fill the gaps.
fn compared(files: &[PathBuf]) -> Result<Compared, String> {
    let mut parts = vec![
        Part::Walk(Platform::Iphone),
        Part::Walk(Platform::Android),
        Part::Answered,
    ];

    for file in files {
        for platform in recorded_on(file)? {
            parts.push(Part::Scenario(file.clone(), platform));
        }
    }

    let commands: Vec<_> = parts.iter().map(Part::command).collect();
    let controls: Controls = read_toml(CONTROLS)?;
    let mut walks = Vec::new();
    let mut areas = vec![(
        "controls".into(),
        "drawn".into(),
        controls_score(&controls, &captured()?),
    )];

    for (part, answer) in parts.into_iter().zip(side_by_side::answers(&commands)?) {
        match (part, answer) {
            (Part::Walk(platform), Answer::Walk(walk)) => walks.push((platform, walk)),
            (Part::Answered, Answer::Answered(score)) => {
                areas.push(("controls".into(), "answered".into(), score));
            }
            (Part::Scenario(file, platform), Answer::Scenario([astral, discord])) => {
                areas.push((stem(&file), platform.area("astral"), astral));
                areas.push((stem(&file), platform.area("discord"), discord));
            }
            _ => return Err("a part of the comparison answered for another".into()),
        }
    }

    areas.retain(|(_, _, score)| score.total > 0);
    areas.extend(walked_areas(&walks));
    Ok((walks, areas))
}

fn print_differences(name: &str, differences: &[String], all: bool) {
    let shown = if all { usize::MAX } else { REPORTED };
    differences
        .iter()
        .take(shown)
        .for_each(|line| println!("  {name} {line}"));
    let hidden = differences.len().saturating_sub(shown);

    if hidden > 0 {
        println!("  {name} and {hidden} more; --all lists them");
    }
}

fn compare(files: &[PathBuf], update: bool, all: bool) -> Result<(), String> {
    let accepted: Accepted = read_toml(ACCEPTED)?;

    if let Some(control) = accepted.unexplained() {
        return Err(format!("{ACCEPTED}: {control} needs a reason"));
    }

    let mut stored: Scores = read_toml(SCORES)?;
    let (walks, areas) = compared(files)?;
    let mut dropped = Vec::new();
    let pending = pending(&areas);
    let unneeded = if files.len() == scenarios(&[])?.len() {
        accepted.unneeded(areas.iter().map(|(_, _, score)| score))
    } else {
        Vec::new()
    };

    for (name, _, score) in &areas {
        print_differences(name, &score.differences, all);
    }

    for (name, area, score) in areas {
        let percent = rounded(score.percent());
        let previous = stored
            .entry(name.clone())
            .or_default()
            .insert(area.clone(), percent)
            .unwrap_or(0.0);

        if percent < previous {
            dropped.push(format!("{name} {area} from {previous} % to {percent} %"));
        }

        println!(
            "{name:<16} {area:<15} {percent:>6.2} %  {}/{}  {} accepted",
            score.same, score.total, score.accepted
        );
    }

    if !unneeded.is_empty() {
        return Err(format!(
            "{ACCEPTED}: nothing needs these any more, remove them: {}",
            unneeded.join(", ")
        ));
    }

    if update {
        let scores = toml::to_string(&stored).map_err(|error| error.to_string())?;
        let walked = toml::to_string(&count_walked(&walks)?).map_err(|error| error.to_string())?;
        write(SCORES, &scores)?;
        write(WALKED, &walked)?;
        format_toml(WALKED)?;
        let pending = toml::to_string(&pending).map_err(|error| error.to_string())?;
        write(PENDING, &pending)?;
        format_toml(PENDING)?;
        return write(PAGE, &current_page()?);
    }

    if dropped.is_empty() {
        check_page()
    } else {
        Err(format!("parity dropped: {}", dropped.join(", ")))
    }
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("parity")
        .string("device", "vphone")
        .boolean("update")
        .boolean("all")
        .parse(arguments)?;

    match flags.rest.split_first() {
        Some((command, files)) if command == "record" => {
            record(Device::parse(&flags.get("device"))?, &scenarios(files)?)
        }
        Some((command, [platform, found])) if command == "walk" => {
            let walk = walk_every_plugin(platform_named(platform)?)?;
            side_by_side::answer(&Answer::Walk(walk), found)
        }
        Some((command, [found])) if command == "answered" => {
            let score = answered_controls(&read_toml(CONTROLS)?)?;
            side_by_side::answer(&Answer::Answered(score), found)
        }
        Some((command, [platform, file, found])) if command == "scenario" => {
            let platform = platform_named(platform)?;
            let scores = compare_scenario(platform, Path::new(file), &read_toml(ACCEPTED)?)?;
            side_by_side::answer(&Answer::Scenario(scores), found)
        }
        Some((command, [])) if command == "languages" => crate::plugin_languages::check(),
        Some((command, [language])) if command == "language" => {
            crate::plugin_languages::start_in(language)
        }
        Some((command, [])) if command == "words" => crate::plugin_traces::check_words(),
        Some((command, [])) if command == "leftovers" => crate::plugin_traces::check_leftovers(),
        Some((command, [phone, started, found])) if command == "observe" => {
            crate::plugin_traces::observe_into(phone, started, found)
        }
        Some((command, [phoenix])) if command == "controls" => std::fs::read(phoenix)
            .map_err(|error| format!("{phoenix}: {error}"))
            .and_then(|data| write_controls(&data)),
        _ => compare(
            &scenarios(&flags.rest)?,
            flags.flag("update"),
            flags.flag("all"),
        ),
    }
}
