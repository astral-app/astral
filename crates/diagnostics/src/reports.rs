use core::ffi::c_char;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Map, Value, json};

use crate::privacy::{mask_ids, sanitize};
use astral_base::bridge::path;
use astral_base::files::{read_toml, write_toml};

const MAX_CAUSE: usize = 90;
const MAX_REPORTS: usize = 20;
const REPORTS_KEY: &str = "reports";
const MAX_ISSUE_BODY: usize = 6000;
const ISSUE_URL: &str = "https://github.com/astral-app/astral/issues/new";
const KINDS: [&str; 3] = ["plugin", "crash", "hang"];

const ENVIRONMENT_KEYS: [&str; 13] = [
    "commit",
    "package_version",
    "binary_uuid",
    "phoenix_uuid",
    "device",
    "architecture",
    "abi",
    "system",
    "locale",
    "astral",
    "discord",
    "phoenix",
    "engine",
];

static FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

fn clean(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(|text| sanitize(text.as_bytes()))
}

pub fn fingerprint(key: &str) -> String {
    let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

fn environment(source: Option<&Value>) -> Value {
    let source = source.filter(|value| value.is_object());
    let field = |key: &str| source.and_then(|source| source.get(key));
    let mut result = Map::new();
    result.insert("schema".into(), json!(2));
    result.insert(
        "platform".into(),
        json!(clean(field("platform")).unwrap_or_else(|| "unknown".to_owned())),
    );
    result.insert(
        "install_mode".into(),
        json!(clean(field("install_mode")).unwrap_or_else(|| "unknown".to_owned())),
    );

    for key in ENVIRONMENT_KEYS {
        if let Some(value) = clean(field(key)) {
            result.insert(key.into(), json!(value));
        }
    }

    for key in ["plugins", "plugin_versions"] {
        if let Some(plugins) = field(key).and_then(Value::as_array) {
            result.insert(
                key.into(),
                Value::Array(
                    plugins
                        .iter()
                        .filter_map(|plugin| clean(Some(plugin)))
                        .map(Value::String)
                        .collect(),
                ),
            );
        }
    }

    Value::Object(result)
}

fn normalized(saved: &Value) -> Option<Value> {
    let kind = saved
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("plugin");

    if !KINDS.contains(&kind) {
        return None;
    }

    let detail = clean(saved.get("detail").or_else(|| saved.get("error"))).unwrap_or_default();
    let title = clean(saved.get("title"))
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| kind.to_owned());
    let mut report = Map::new();
    report.insert("schema".into(), json!(2));
    report.insert("kind".into(), json!(kind));
    report.insert(
        "fingerprint".into(),
        json!(
            clean(saved.get("fingerprint"))
                .unwrap_or_else(|| fingerprint(&format!("{title}{detail}")))
        ),
    );
    report.insert("title".into(), json!(title));
    report.insert("detail".into(), json!(detail));

    for key in ["id", "plugin", "exit", "hook", "frame"] {
        if let Some(value) = clean(saved.get(key)) {
            report.insert(key.into(), json!(value));
        }
    }

    if let Some(time) = saved.get("time").filter(|time| time.is_number()) {
        report.insert("time".into(), time.clone());
    }

    if let Some(reason) = saved.get("reason").filter(|reason| reason.is_i64()) {
        report.insert("reason".into(), reason.clone());
    }

    if saved.get("sent").and_then(Value::as_bool) == Some(true) {
        report.insert("sent".into(), json!(true));
    }

    if let Some(issue) = issue_link(saved.get("issue")) {
        report.insert("issue".into(), issue);
    }

    if let Some(fix) = fix_of(saved.get("fixed")) {
        report.insert("fixed".into(), fix);
    }

    report.insert("environment".into(), environment(saved.get("environment")));
    Some(Value::Object(report))
}

fn issue_link(value: Option<&Value>) -> Option<Value> {
    let value = value?;
    let number = value.get("number").and_then(Value::as_u64)?;
    let url = value
        .get("url")
        .and_then(Value::as_str)
        .filter(|url| url.starts_with("https://github.com/"))?;
    Some(json!({ "number": number, "url": url }))
}

fn fix_of(value: Option<&Value>) -> Option<Value> {
    let value = value?;
    let version = clean(value.get("version")).filter(|version| release(version).is_some())?;
    let mut fix = json!({ "version": version });

    if let Some(addon) = clean(value.get("addon")).filter(|addon| !addon.is_empty()) {
        fix["addon"] = json!(addon);
    }

    Some(fix)
}

fn release(version: &str) -> Option<Vec<u64>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

fn ran_version(environment: &Value, addon: Option<&str>) -> Option<String> {
    let Some(addon) = addon else {
        return environment.get("astral")?.as_str().map(str::to_owned);
    };

    environment
        .get("plugin_versions")?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .filter_map(|entry| entry.split_once('@'))
        .find(|(id, _)| *id == addon)
        .map(|(_, version)| version.to_owned())
}

/// A copy of a report that is fit to publish, without the Discord IDs the one on the phone keeps.
pub fn shareable(report: &Value) -> Value {
    match report {
        Value::String(text) => json!(mask_ids(text)),
        Value::Array(items) => items.iter().map(shareable).collect(),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, value)| (key.clone(), shareable(value)))
                .collect(),
        ),
        _ => report.clone(),
    }
}

/// Whether a version is the fixed one or a later one.
pub fn has_fix(version: &str, fix: &Value) -> bool {
    let fixed = fix.get("version").and_then(Value::as_str).and_then(release);

    release(version)
        .zip(fixed)
        .is_some_and(|(version, fixed)| version >= fixed)
}

/// Whether a crash happened on a version that already had the fix recorded for it.
pub fn happened_with_fix(environment: &Value, fix: &Value) -> bool {
    ran_version(environment, fix.get("addon").and_then(Value::as_str))
        .is_some_and(|version| has_fix(&version, fix))
}

fn save(file: &Path, reports: Vec<Value>) -> bool {
    let table = serde_json::Map::from_iter([(REPORTS_KEY.to_owned(), Value::Array(reports))]);
    write_toml(file, &Value::Object(table))
}

fn load(file: &Path) -> Vec<Value> {
    let saved = read_toml(file)
        .and_then(|table| table.get(REPORTS_KEY).cloned())
        .unwrap_or(Value::Null);
    let reports: Vec<Value> = saved
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(normalized)
        .take(MAX_REPORTS)
        .collect();

    if saved.as_array().is_some_and(|saved| *saved != reports) {
        save(file, reports.clone());
    }

    reports
}

pub fn list() -> Vec<Value> {
    let guard = FILE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.as_deref().map(load).unwrap_or_default()
}

pub fn mark_sent(fingerprint: &str, issue: Option<&Value>, fixed: Option<&Value>) -> bool {
    let guard = FILE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    let Some(file) = guard.as_ref() else {
        return false;
    };

    let mut reports = load(file);
    let mut found = false;

    for report in reports
        .iter_mut()
        .filter(|report| report.get("fingerprint").and_then(Value::as_str) == Some(fingerprint))
        .filter_map(Value::as_object_mut)
    {
        found = true;
        report.insert("sent".into(), json!(true));

        if let Some(issue) = issue_link(issue) {
            report.insert("issue".into(), issue);
        }

        match fix_of(fixed) {
            Some(fix) => report.insert("fixed".into(), fix),
            None => report.remove("fixed"),
        };
    }

    found && save(file, reports)
}

pub fn clear() -> bool {
    let guard = FILE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.as_ref().is_some_and(|file| save(file, Vec::new()))
}

pub fn add(report: &Value) -> bool {
    let Some(report) = normalized(report) else {
        return false;
    };

    let guard = FILE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    let Some(file) = guard.as_ref() else {
        return false;
    };

    let mut reports = load(file);

    let duplicate = |existing: &Value| match report.get("exit") {
        Some(exit) => existing.get("exit") == Some(exit),
        None => existing.get("fingerprint") == report.get("fingerprint"),
    };

    let came_back = |existing: &Value| {
        report.get("exit").is_none()
            && duplicate(existing)
            && existing
                .get("fixed")
                .is_some_and(|fix| happened_with_fix(&report["environment"], fix))
    };

    reports.retain(|existing| !came_back(existing));

    if reports.iter().any(duplicate) {
        return false;
    }

    reports.insert(0, report);
    reports.truncate(MAX_REPORTS);
    save(file, reports)
}

fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |elapsed| elapsed.as_secs_f64())
}

/// What went wrong, in one short line without where in the code it happened.
fn cause(error: &str, identifier: &str) -> String {
    let line = error.lines().next().unwrap_or_default();
    let line = line
        .rsplit_once(&format!("{identifier}:"))
        .map_or(line, |(_, after)| {
            after.trim_start_matches(|character: char| {
                character.is_ascii_digit() || character == ':'
            })
        });

    mask_ids(line.trim())
}

/// The function that failed, which stays the same when lines move between versions.
fn failing_function(trace: &str) -> &str {
    trace
        .lines()
        .find_map(|line| line.split_once(" in "))
        .map_or("", |(_, function)| {
            function.split(' ').next().unwrap_or_default()
        })
}

fn failure_title(name: &str, cause: &str) -> String {
    let name = sanitize(name.as_bytes());

    if cause.is_empty() {
        return format!("{name} stopped after errors");
    }

    let mut short: String = cause.chars().take(MAX_CAUSE).collect();

    if short.len() < cause.len() {
        short.push('…');
    }

    format!("{name} stopped: {short}")
}

pub fn plugin_failure(
    identifier: &str,
    name: &str,
    error: &str,
    trace: &str,
    environment: &Value,
) -> bool {
    let error = sanitize(error.as_bytes());
    let detail = format!("{error}\n\n{trace}");
    let cause = cause(&error, identifier);
    add(&json!({
        "kind": "plugin",
        "time": now(),
        "id": identifier,
        "plugin": identifier,
        "title": failure_title(name, &cause),
        "detail": if error.is_empty() { "Plugin failure" } else { detail.trim_end() },
        "fingerprint": fingerprint(&format!("{identifier}\n{cause}\n{}", failing_function(trace))),
        "environment": environment,
    }))
}

pub fn unexpected_exit(
    identifier: &str,
    stage: &str,
    mut environment: Value,
    running: Value,
) -> bool {
    environment["plugins"] = running;
    add(&json!({
        "hook": stage,
        "kind": "crash",
        "time": now(),
        "id": identifier,
        "plugin": identifier,
        "title": format!("Discord closed while {identifier} was running"),
        "detail": "Discord ended unexpectedly during a call into this plugin.",
        "fingerprint": fingerprint(&format!("exit:{identifier}")),
        "environment": environment,
    }))
}

const SIGNATURE_LINES: usize = 3;
const SAME_CRASH_SECONDS: i64 = 60;
const ASTRAL_FRAME_MARKERS: [&str; 3] = ["libastral", "app.astral", "astral_"];

fn prerelease_discord(environment: &Value) -> bool {
    ["discord", "phoenix"].iter().any(|key| {
        environment
            .get(key)
            .and_then(Value::as_str)
            .is_some_and(|version| version.to_ascii_lowercase().contains("alpha"))
    })
}

fn names_astral(detail: &str) -> bool {
    ASTRAL_FRAME_MARKERS
        .iter()
        .any(|marker| detail.contains(marker))
}

fn already_reported_crash(time: i64) -> bool {
    list().iter().any(|report| {
        report.get("kind").and_then(Value::as_str) == Some("crash")
            && report
                .get("time")
                .and_then(Value::as_i64)
                .is_some_and(|reported| (reported - time).abs() <= SAME_CRASH_SECONDS)
    })
}

pub fn first_frame(detail: &str) -> String {
    let frames = || {
        detail
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
    };

    frames()
        .find(|line| names_astral(line))
        .or_else(|| frames().next())
        .unwrap_or_default()
        .to_owned()
}

fn crash_signature(detail: &str) -> String {
    detail
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(SIGNATURE_LINES)
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn process_exit(
    kind: &str,
    time: i64,
    reason: i64,
    detail: &str,
    mut environment: Value,
    (active, stage): (&str, &str),
    running: Option<Value>,
) -> bool {
    if (kind != "crash" && kind != "hang") || time <= 0 || detail.trim().is_empty() {
        return false;
    }

    if kind == "crash" && already_reported_crash(time) {
        return false;
    }

    if active.is_empty() && prerelease_discord(&environment) && !names_astral(detail) {
        return false;
    }

    let mut title = if kind == "hang" {
        "Discord stopped responding".to_owned()
    } else {
        "Discord process crashed".to_owned()
    };

    if let Some(running) = running {
        environment["plugins"] = running;
    }

    let mut report = json!({
        "kind": kind,
        "time": time,
        "reason": reason,
        "detail": detail,
        "exit": format!("{kind}:{time}:{reason}"),
        "frame": first_frame(detail),
        "fingerprint": fingerprint(&format!("exit:{kind}:{}", mask_ids(&crash_signature(detail)))),
        "environment": environment,
    });

    if !active.is_empty() {
        report["plugin"] = json!(active);
        report["hook"] = json!(stage);
        title.push_str(&if kind == "hang" {
            format!(" while {active} was running")
        } else {
            format!(" in {active}")
        });
    }

    report["title"] = json!(title);
    add(&report)
}

fn cell(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or("").to_owned()
}

pub fn text(report: &Value) -> String {
    let environment = report.get("environment").cloned().unwrap_or(Value::Null);
    let field = |key: &str| cell(environment.get(key));
    let mut text = format!(
        "{}\n\n| | |\n| --- | --- |\n| Kind | {} |\n",
        cell(report.get("title")),
        cell(report.get("kind"))
    );

    for (label, key) in [
        ("Commit", "commit"),
        ("Package version", "package_version"),
        ("astral", "astral"),
        ("Discord", "discord"),
        ("Engine", "engine"),
        ("Phoenix", "phoenix"),
        ("astral binary UUID", "binary_uuid"),
        ("Phoenix UUID", "phoenix_uuid"),
        ("Device", "device"),
        ("Architecture", "architecture"),
        ("System", "system"),
        ("Locale", "locale"),
        ("Install mode", "install_mode"),
        ("Platform", "platform"),
        ("ABI", "abi"),
    ] {
        text.push_str(&format!("| {label} | {} |\n", field(key)));
    }

    if let Some(plugin) = report.get("plugin").and_then(Value::as_str) {
        text.push_str(&format!("| Plugin | {plugin} |\n"));
    }

    let running: Vec<&str> = environment
        .get("plugins")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();

    if !running.is_empty() {
        text.push_str(&format!("| Running plugins | {} |\n", running.join(", ")));
    }

    let versions: Vec<&str> = environment
        .get("plugin_versions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();

    if !versions.is_empty() {
        text.push_str(&format!("| Plugin versions | {} |\n", versions.join(", ")));
    }

    text.push_str(&format!("\n```text\n{}\n```\n", cell(report.get("detail"))));
    text
}

fn encode(component: &str) -> String {
    component
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                (byte as char).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

pub fn issue_url(report: &Value) -> String {
    let mut body = text(report);

    if body.chars().count() > MAX_ISSUE_BODY {
        body = body.chars().take(MAX_ISSUE_BODY).collect::<String>()
            + "\n```\n(truncated; the full report is on the clipboard)";
    }

    format!(
        "{ISSUE_URL}?title={}&body={}&labels={}",
        encode(&cell(report.get("title"))),
        encode(&body),
        encode(&cell(report.get("kind")))
    )
}

pub unsafe fn astral_reports_configure(directory: *const c_char, length: usize) {
    *FILE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) =
        Some(path(directory, length).join("reports.toml"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cause_leaves_out_the_line_and_ids() {
        let error = "start: astral.chat-bubbles:41: choice: option text exceeds its limit\nmore";
        assert_eq!(
            cause(error, "astral.chat-bubbles"),
            "choice: option text exceeds its limit"
        );
        assert!(!cause("no user 224617799434108928", "a").contains("224617799434108928"));
    }

    #[test]
    fn the_title_says_the_cause_in_one_short_line() {
        assert_eq!(failure_title("Names", "boom"), "Names stopped: boom");
        assert_eq!(failure_title("Names", ""), "Names stopped after errors");
        assert!(failure_title("Names", &"é".repeat(200)).chars().count() < 110);
    }

    #[test]
    fn a_trace_names_the_function_that_failed() {
        let trace = "calls, innermost first:\n  astral.a:2 in send (message string)";
        assert_eq!(failing_function(trace), "send");
        assert_eq!(failing_function(""), "");
    }
}
