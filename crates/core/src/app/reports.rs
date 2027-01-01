use serde_json::{Value, json};

use super::ffi::{raw, take};
use super::host::{self, Request};
use super::session_environment;
use super::state::{Platform, app};
use crate::diagnostics::env_report::{AndroidFacts, LocaleFacts};
use crate::diagnostics::privacy::sanitize;
use crate::lua::host as lua_host;
use crate::plugins::trace::{self, AstralPreviousSession};
use crate::support::bridge::AstralRustString;

const ENVIRONMENT_KEYS: [&str; 12] = [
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

const ENVIRONMENT_SCHEMA: i64 = 2;
const CRASH_INTAKE_URL: &str = "https://crash.astral.llc";
const INTAKE_TIMEOUT_MS: u64 = 15_000;
const LAST_SECOND_OF_MINUTE: i64 = 59;

struct PreviousSession {
    started: i64,
    active: String,
    stage: String,
    running: Value,
    away: bool,
}

fn empty_session() -> AstralPreviousSession {
    AstralPreviousSession {
        started: 0,
        active: AstralRustString::new(Vec::new()),
        last: AstralRustString::new(Vec::new()),
        stage: AstralRustString::new(Vec::new()),
        running: AstralRustString::new(Vec::new()),
        away: 0,
    }
}

fn adopt(session: AstralPreviousSession) -> PreviousSession {
    let running = take(session.running);
    drop(take(session.last));

    PreviousSession {
        started: session.started,
        active: take(session.active),
        stage: take(session.stage),
        running: Value::Array(
            running
                .split('\0')
                .filter(|name| !name.is_empty())
                .map(|name| json!(name))
                .collect(),
        ),
        away: session.away != 0,
    }
}

pub struct OpenedSession(Option<PreviousSession>);

pub fn open_trace(state: &str, now: i64) -> OpenedSession {
    let (directory, length) = raw(state);
    let mut session = empty_session();

    let found = unsafe {
        crate::plugins::trace::astral_trace_open(directory, length, now, &raw mut session)
    };

    let adopted = adopt(session);

    OpenedSession((found != 0).then_some(adopted))
}

fn turn_off_blamed(identifier: &str) {
    if identifier.is_empty()
        || super::cause_search::searching()
        || !lua_host::turn_off_after_crash(identifier)
    {
        return;
    }

    crate::plugins::crash_holds::hold(identifier);
    crate::settings::store::flush();
    host::log(&format!(
        "Turned off {identifier} after Discord closed while it was running"
    ));
}

pub fn record_unexpected_exit(opened: OpenedSession) {
    let Some(session) = opened.0 else {
        return;
    };

    if session.active.is_empty() || session.away {
        crate::plugins::crash_holds::clear_suspect();
        return;
    }

    if crate::plugins::crash_holds::suspected_again(&session.active) {
        turn_off_blamed(&session.active);
    }

    crate::diagnostics::reports::unexpected_exit(
        &session.active,
        &session.stage,
        environment_at(None),
        session.running,
    );
    send_pending();
}

fn previous_session() -> Option<PreviousSession> {
    let mut session = empty_session();
    let found = unsafe { crate::plugins::trace::astral_trace_previous(&raw mut session) };
    let adopted = adopt(session);

    (found != 0).then_some(adopted)
}

fn running_plugins() -> Vec<Value> {
    lua_host::plugins_json()
        .as_array()
        .into_iter()
        .flatten()
        .filter(|plugin| plugin.get("running").and_then(Value::as_bool) == Some(true))
        .map(|plugin| {
            json!(sanitize(
                plugin
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .as_bytes()
            ))
        })
        .collect()
}

/// Keeps what runs now for a report the next launch may make about this session.
pub fn save_environment() {
    let mut environment = report_environment();

    if let Some(fields) = environment.as_object_mut() {
        fields.remove("plugins");
        fields.remove("plugin_versions");
    }

    trace::note_environment(&environment.to_string());
}

fn environment_at(time: Option<i64>) -> Value {
    session_environment::at(
        time,
        report_environment(),
        trace::session_started(),
        trace::previous_versions().as_ref(),
    )
}

pub fn report_environment() -> Value {
    let Some(current) = app() else {
        return json!({});
    };

    let stored = current
        .environment
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    let mut environment = json!({});

    for key in ENVIRONMENT_KEYS.iter().copied().chain(["install_mode"]) {
        if let Some(value) = stored.get(key).and_then(Value::as_str) {
            environment[key] = json!(sanitize(value.as_bytes()));
        }
    }

    environment["schema"] = json!(ENVIRONMENT_SCHEMA);
    environment["platform"] = json!(current.platform.name());

    if environment.get("install_mode").is_none() {
        environment["install_mode"] = json!(current.platform.install_mode());
    }

    environment["plugins"] = Value::Array(running_plugins());
    environment["plugin_versions"] = Value::Array(
        lua_host::plugins_json()
            .as_array()
            .into_iter()
            .flatten()
            .map(|plugin| {
                json!(format!(
                    "{}@{}",
                    text(plugin, "id"),
                    text(plugin, "version")
                ))
            })
            .collect(),
    );
    environment["commit"] = json!(current.commit);
    let runtime = super::launch::runtime_mode();
    environment["engine"] = runtime["engine"].clone();
    environment["launch_client_kept"] = runtime["launchClientKept"].clone();
    environment["screen_steps_off"] = runtime["screenStepsOff"].clone();

    environment
}

pub fn list() -> Value {
    Value::Array(crate::diagnostics::reports::list())
}

pub fn plugin_reports() -> Value {
    list()
}

pub fn record_plugin_failure(identifier: &str, name: &str, error: &str, trace: &str) {
    host::log(&format!(
        "plugin {} failed: {}",
        sanitize(identifier.as_bytes()),
        sanitize(error.as_bytes())
    ));
    crate::diagnostics::reports::plugin_failure(
        identifier,
        name,
        error,
        trace,
        &report_environment(),
    );
    send_pending();
}

fn carries_detail(kind: &str, description: &str, trace: &str) -> bool {
    let description = description.trim();

    !trace.trim().is_empty()
        || !(description.is_empty()
            || description.eq_ignore_ascii_case(kind)
            || description.eq_ignore_ascii_case("crash"))
}

pub fn record_process_exit(
    kind: &str,
    timestamp: i64,
    reason: i64,
    description: &str,
    trace: &str,
) {
    if !carries_detail(kind, description, trace) {
        return;
    }

    let mut detail = description.to_owned();

    if !trace.is_empty() {
        if !detail.is_empty() {
            detail.push('\n');
        }

        detail.push_str(trace);
    }

    let (active, stage, running) = match previous_session() {
        Some(session) if session.started > 0 && timestamp >= session.started => {
            (session.active, session.stage, Some(session.running))
        }
        _ => (String::new(), String::new(), None),
    };

    if kind == "crash" {
        turn_off_blamed(&active);
    }

    crate::diagnostics::reports::process_exit(
        kind,
        timestamp,
        reason,
        &detail,
        environment_at(Some(timestamp)),
        (&active, &stage),
        running,
    );
    send_pending();
}

fn report_text(report: &Value, key: &str) -> String {
    if let Some(value) = report.get(key).and_then(Value::as_str) {
        return value.to_owned();
    }

    if key == "detail" {
        return report
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
    }

    String::new()
}

fn intake_request(method: &str, path: &str, body: Option<String>) -> Option<Value> {
    let mut options = json!({
        "url": format!("{CRASH_INTAKE_URL}{path}"),
        "method": method,
        "timeout_ms": INTAKE_TIMEOUT_MS,
        "headers": { "content-type": "application/json" },
    });

    if let Some(body) = body {
        options["body"] = json!(body);
    }

    let response = crate::network::http::perform(&options);

    if response.get("ok").and_then(Value::as_bool) != Some(true) {
        host::log(&format!(
            "Failed to reach the crash intake at {path}: {}",
            response.get("status").and_then(Value::as_u64).unwrap_or(0)
        ));
        return None;
    }

    serde_json::from_str(
        response
            .get("body")
            .and_then(Value::as_str)
            .unwrap_or_default(),
    )
    .ok()
}

fn send(report: &Value) -> Option<Option<Value>> {
    let shared = crate::diagnostics::reports::shareable(report);
    let answer = intake_request("POST", "/v1/reports", Some(shared.to_string()))?;
    let fingerprint = text(report, "fingerprint");
    let issue = answer
        .get("issue")
        .filter(|issue| issue.is_object())
        .cloned();
    crate::diagnostics::reports::mark_sent(&fingerprint, issue.as_ref(), answer.get("fixed"));

    Some(issue)
}

fn issue_url(report: &Value) -> Option<String> {
    report
        .get("issue")
        .and_then(|issue| issue.get("url"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn automatic_reports() -> bool {
    app().is_some_and(|current| current.flag("astral", "crash-reports", false))
}

pub fn send_pending() {
    if !automatic_reports() {
        return;
    }

    crate::support::executor::spawn(|| {
        let unsent: Vec<Value> = list()
            .as_array()
            .into_iter()
            .flatten()
            .filter(|report| report.get("sent").and_then(Value::as_bool) != Some(true))
            .cloned()
            .collect();

        for report in &unsent {
            send(report);
        }

        if !unsent.is_empty() {
            super::refresh_settings();
        }
    });
}

pub fn refresh_issue_links() {
    crate::support::executor::spawn(|| {
        let mut found = false;

        for report in list().as_array().into_iter().flatten() {
            if report.get("sent").and_then(Value::as_bool) != Some(true)
                || report.get("fixed").is_some()
            {
                continue;
            }

            let fingerprint = text(report, "fingerprint");

            let Some(answer) = intake_request("GET", &format!("/v1/reports/{fingerprint}"), None)
            else {
                continue;
            };

            let (issue, fixed) = (answer.get("issue"), answer.get("fixed"));
            let news = fixed.is_some_and(Value::is_object)
                || (report.get("issue").is_none() && issue.is_some_and(Value::is_object));

            if news {
                found |= crate::diagnostics::reports::mark_sent(&fingerprint, issue, fixed);
            }
        }

        if found {
            super::refresh_settings();
        }
    });
}

pub fn open_report(index: usize) {
    let reports = plugin_reports();

    let Some(report) = reports
        .as_array()
        .and_then(|reports| reports.get(index))
        .cloned()
    else {
        return;
    };

    if let Some(url) = issue_url(&report) {
        host::request(Request::OpenUrl { url: &url });
        return;
    }

    crate::support::executor::spawn(move || {
        match send(&report) {
            Some(Some(issue)) => {
                let url = issue
                    .get("url")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                host::request(Request::OpenUrl { url: &url });
            }
            Some(None) => host::toast(
                crate::support::translations::tr("ASTRAL_CRASH_REPORTED"),
                crate::support::translations::tr("ASTRAL_CRASH_REPORTED_SUBTITLE"),
            ),
            None => share_report(&report),
        }

        super::refresh_settings();
    });
}

fn share_report(report: &Value) {
    let report = &crate::diagnostics::reports::shareable(report);
    let mut content = report_text(report, "title");

    if content.is_empty() {
        content = "Plugin failure".to_owned();
    }

    content.push_str(&format!(
        " ({})\n\n{}",
        report_text(report, "id"),
        report_text(report, "detail")
    ));

    if let Some(environment) = report.get("environment").and_then(Value::as_object) {
        for (key, value) in environment {
            let rendered = value
                .as_str()
                .map_or_else(|| host::json_text(value), str::to_owned);
            content.push_str(&format!("\n{key}: {rendered}"));
        }
    }

    let url = crate::diagnostics::reports::issue_url(report);
    host::request(Request::OpenReport {
        text: &content,
        url: &url,
    });
}

fn text(object: &Value, key: &str) -> String {
    object
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn flag(object: &Value, key: &str) -> bool {
    object.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn integer(object: &Value, key: &str) -> i64 {
    object.get(key).and_then(Value::as_i64).unwrap_or(0)
}

fn android_facts(device: &Value) -> AndroidFacts {
    let background = device.get("background").cloned().unwrap_or(Value::Null);
    let locale = device.get("locale").cloned().unwrap_or(Value::Null);

    AndroidFacts {
        selinux_enforcing: device.get("selinux").and_then(Value::as_bool),
        verified_boot_state: text(device, "verifiedBoot"),
        build_tags: text(device, "buildTags"),
        custom_rom: text(device, "rom"),
        page_size: integer(device, "pageSize"),
        web_view: text(device, "webView"),
        host: text(device, "host"),
        skin: text(device, "skin"),
        battery_optimized: flag(&background, "optimized"),
        background_restricted: flag(&background, "restricted"),
        standby_bucket: integer(&background, "bucket"),
        abi_bridge: text(device, "abiBridge"),
        low_ram: flag(device, "lowRam"),
        harmony_os: flag(device, "harmony"),
        adoptable_storage: flag(device, "adoptable"),
        refresh_rate: integer(device, "refreshRate"),
        bold_text: flag(device, "boldText"),
        form_factor: text(device, "formFactor"),
        duplicate_copy: String::new(),
        locale: LocaleFacts {
            calendar: text(&locale, "calendar"),
            non_latin_digits: flag(&locale, "nonLatinDigits"),
            right_to_left: flag(&locale, "rtl"),
        },
    }
}

pub fn environment_facts() -> Value {
    host::request(Request::EnvironmentFacts)
        .into_text()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null)
}

fn device_report(platform: Platform) -> Value {
    let facts = environment_facts();
    let mut environment = json!({});

    if !facts.is_object() {
        return environment;
    }

    if platform == Platform::Ios {
        return crate::diagnostics::apple::report(&facts);
    }

    environment["install"] = json!(crate::diagnostics::env_report::android_install_line(
        facts.get("install").unwrap_or(&Value::Null)
    ));
    environment["framework"] = json!(text(&facts, "framework"));
    environment["device_name"] = json!(text(&facts, "device_name"));
    let device = facts.get("device").cloned().unwrap_or(Value::Null);
    let mut markers = crate::diagnostics::env_report::android_markers(&android_facts(&device));
    let stack = take(crate::diagnostics::stack::astral_current_network_stack_marker());

    if !stack.is_empty() {
        markers.push(stack);
    }

    environment["markers"] = json!(markers);

    environment
}

pub fn install() -> Value {
    let Some(current) = app() else {
        return json!({});
    };

    let device = device_report(current.platform);
    json!({
        "android": current.platform == Platform::Android,
        "jailbreak": text(&device, "jailbreak"),
        "install": text(&device, "install"),
        "liveContainer": text(&device, "source").starts_with("LiveContainer"),
    })
}

pub fn bundle_path() -> String {
    text(&environment_facts(), "bundlePath")
}

pub fn bundle_identifier() -> String {
    text(&environment_facts(), "bundleIdentifier")
}

pub fn discord_build() -> String {
    text(&environment_facts(), "discordBuild")
}

pub fn device_name() -> String {
    let facts = environment_facts();

    ["deviceName", "device_name"]
        .iter()
        .map(|key| text(&facts, key))
        .find(|name| !name.is_empty())
        .unwrap_or_default()
}

/// From how many frames on a report says how smooth scrolling was.
const ENOUGH_FRAMES: u64 = 120;

fn note_runtime_engine(environment: &mut Value) {
    if environment["engine"] != "react-native" {
        return;
    }

    add_marker(environment, "Discord on React Native".to_owned());
}

fn note_scrolling(environment: &mut Value) {
    let seen = crate::diagnostics::frame_blame::smoothness();

    if seen.frames >= ENOUGH_FRAMES {
        add_marker(
            environment,
            format!(
                "scrolling {:.1}% late, longest {} ms",
                seen.late_percent(),
                seen.longest.as_millis()
            ),
        );
    }
}

fn add_marker(environment: &mut Value, marker: String) {
    let marker = json!(marker);

    match environment["markers"].as_array_mut() {
        Some(markers) => markers.push(marker),
        None => environment["markers"] = json!([marker]),
    }
}

pub fn environment() -> Value {
    let Some(current) = app() else {
        return json!({});
    };

    let mut environment = report_environment();

    if let (Some(target), Value::Object(device)) =
        (environment.as_object_mut(), device_report(current.platform))
    {
        target.extend(device);
    }

    environment["commit"] = json!(current.commit);
    environment["image"] = json!(current.platform.image_name());
    note_runtime_engine(&mut environment);
    note_scrolling(&mut environment);
    let now = std::time::UNIX_EPOCH
        .elapsed()
        .map_or(0.0, |elapsed| elapsed.as_secs_f64());

    if let (Some(target), Value::Object(summary)) = (
        environment.as_object_mut(),
        crate::diagnostics::env_report::crash_summary(&list(), now),
    ) {
        target.extend(summary);
    }

    environment
}

#[derive(Clone, Copy)]
enum DiagnosticKind {
    Crash,
    Hang,
}

impl DiagnosticKind {
    const ALL: [DiagnosticKind; 2] = [DiagnosticKind::Crash, DiagnosticKind::Hang];

    const fn payload_key(self) -> &'static str {
        match self {
            DiagnosticKind::Crash => "crashDiagnostics",
            DiagnosticKind::Hang => "hangDiagnostics",
        }
    }

    const fn name(self) -> &'static str {
        match self {
            DiagnosticKind::Crash => "crash",
            DiagnosticKind::Hang => "hang",
        }
    }

    const fn title(self) -> &'static str {
        match self {
            DiagnosticKind::Crash => "Crash",
            DiagnosticKind::Hang => "Hang",
        }
    }

    /// When it happened, judged by the whole minute its payload ends in. A crash ended an earlier session.
    fn time(self, until: i64) -> i64 {
        match self {
            DiagnosticKind::Crash => (until + LAST_SECOND_OF_MINUTE).min(trace::session_started()),
            DiagnosticKind::Hang => until,
        }
    }

    fn stack(self, diagnostic: &Value) -> Option<String> {
        match self {
            DiagnosticKind::Crash => crate::diagnostics::metrickit::crash_stack(diagnostic),
            DiagnosticKind::Hang => crate::diagnostics::metrickit::hang_stack(diagnostic),
        }
    }
}

pub fn record_diagnostics(payload: &Value, until: i64) -> usize {
    let mut recorded = 0;

    for kind in DiagnosticKind::ALL {
        for diagnostic in payload
            .get(kind.payload_key())
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(stack) = kind.stack(diagnostic) else {
                continue;
            };

            let detail = sanitize(stack.as_bytes());
            let signature = crate::diagnostics::metrickit::signature(diagnostic)
                .unwrap_or_else(|| detail.clone());
            let first_line = detail.lines().next().unwrap_or_default().to_owned();
            let now = std::time::UNIX_EPOCH
                .elapsed()
                .map_or(0.0, |elapsed| elapsed.as_secs_f64());
            let added = crate::diagnostics::reports::add(&json!({
                "kind": kind.name(),
                "exit": format!("{}:{}", kind.name(), crate::diagnostics::reports::fingerprint(&detail)),
                "time": now,
                "title": format!("{}: {first_line}", kind.title()),
                "fingerprint": crate::diagnostics::reports::fingerprint(&format!("{}:{signature}", kind.name())),
                "detail": detail,
                "environment": environment_at(Some(kind.time(until))),
            }));
            recorded += usize::from(added);
        }
    }

    if recorded > 0 {
        send_pending();
    }

    recorded
}
