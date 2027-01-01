use std::collections::BTreeMap;
use std::sync::Arc;

use astral_core::app::state::Platform;
use astral_core::app::{self, CompletedRequest, Launch, guest_event};
use astral_core::lua::host::capture;
use astral_core::lua::host::motion::Sample;
use astral_core::lua::host::older;
use astral_core::plugins::package::ApiVersion;
use astral_core::wire::events::event_text;
use astral_core::wire::replay::{self, Replay};
use astral_guest::{EventNames, Guest, Names, Payload, Tree};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::bridge::{Ask, PhoneBridge, QueuedPress};
use crate::device::Device;
use crate::dress::{Captured, Dress};
use crate::introduced;
use crate::simulator::locate;
use crate::sprung::Sprung;
use crate::theme::LIGHT;
use crate::uploads;
use crate::web_answers;
use crate::why::{Why, original, why};

const IDENTIFIER: &str = "accessibilityId";
const KEY: &str = "key";
const PRESS: &str = "press";
const PRESS_ROUTE: &str = "/press";
const SCREEN_ROUTE: &str = "/screen";
const MAXIMUM_PASSES: usize = 8;
const EVENT_HEADER: usize = 8;

#[derive(Clone, Debug, Deserialize)]
pub struct Start {
    pub root: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub commit: String,
    #[serde(default)]
    pub api: Option<String>,
    #[serde(default)]
    pub device: Device,
    #[serde(default)]
    pub discord_directory: String,
    #[serde(default)]
    pub resource_directory: String,
    #[serde(default)]
    pub secrets: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pressed {
    pub handled: bool,
    pub close_menu: bool,
    pub source: Option<i32>,
    pub composed: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pumped {
    pub changed: bool,
    pub effects: Vec<Value>,
    pub inbound: Vec<String>,
    pub injected: Vec<String>,
    pub next_ms: Option<f64>,
}

/// How a changed screen reaches astral. Every route has to end in the same screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Route {
    /// The operations Discord picks.
    #[default]
    Discord,
    /// Every changed list in full.
    WholeLists,
    /// Discord's operations, over as many batches as they can take.
    Split,
}

pub struct Phone {
    names: Names,
    dress: Dress,
    guest: Guest,
    shown: Replay,
    sprung: Sprung,
    bridge: Arc<PhoneBridge>,
    changed: bool,
    unhandled: Vec<Value>,
    missed: bool,
    unused_permissions: Value,
    route: Route,
}

impl Phone {
    pub fn start(start: Start, table: &[Option<String>], ask: Ask) -> Phone {
        let mut names = Names::default();
        names.adopt(table);
        let mut sprung = Sprung::default();
        sprung.learn(&names);
        let dress = Dress::new(start.device.android, start.device.discord_theme());
        let bridge = Arc::new(PhoneBridge::new(start.device.clone(), ask));
        bridge.set_secrets(start.secrets);
        app::set_bridge(bridge.clone());
        astral_core::network::http_answer::stand_in_with(|options| {
            uploads::stored(options).or_else(|| web_answers::waited(options))
        });
        app::set_reduced_motion(start.device.reduced_motion);

        if let Some(version) = start.api.as_deref().and_then(ApiVersion::parse) {
            older::pretend(version, introduced::after(version));
        }

        astral_core::wire::provenance::start();
        app::dev_server::answer_in_place();
        astral_core::lua::host::always_wait_for_addons(true);
        astral_core::settings::pages::announce_app_updates(false);
        app::initialize(Launch {
            platform: if start.device.android {
                Platform::Android
            } else {
                Platform::Ios
            },
            version: start.version,
            commit: start.commit,
            property_names: table
                .iter()
                .map(|name| name.clone().unwrap_or_default())
                .collect(),
            state_directory: start.root,
            discord_directory: start.discord_directory,
            resource_directory: start.resource_directory,
            languages: vec![start.device.locale.clone()],
            discord_version: start.device.discord_version.clone(),
            environment: start.device.environment(),
        });
        astral_core::wire::loops::draw_in_frames();
        app::mark_visible();
        app::emit_event("app.foreground");

        Phone {
            guest: Guest::new(names.id(IDENTIFIER)),
            shown: Replay::with_names(names.table().to_vec()),
            sprung,
            names,
            dress,
            bridge,
            changed: false,
            unhandled: Vec::new(),
            missed: false,
            unused_permissions: Value::Null,
            route: Route::default(),
        }
    }

    pub fn set_theme(&mut self, theme: &str) {
        self.bridge.wear(theme);
        self.dress.wear(theme);
        app::theme_schedule::system_appearance_changed(theme != LIGHT);
    }

    pub fn use_build_palette(&mut self, palette: Option<&str>) -> usize {
        let count = crate::theme::use_build_palette(palette);
        self.dress.forget_colors();
        self.restyle();
        count
    }

    pub fn bridge(&self) -> &PhoneBridge {
        &self.bridge
    }

    pub fn show(&mut self, screen: &Tree, table: &[Option<String>], captured: Captured) -> bool {
        let known = self.names.table().len();
        let mut screen = self.names.adopt(table).translate(screen);
        self.dress.apply(&mut screen, &mut self.names, captured);

        if self.names.table().len() != known {
            self.shown.learn_names(self.names.table().to_vec());
            self.sprung.learn(&self.names);
            astral_core::wire::properties::resolve_names(self.names.table());
        }

        self.guest.tell_apart_by(self.names.id(KEY));

        let Some(batch) = self.guest.show(&screen) else {
            return false;
        };

        self.send(&batch);

        true
    }

    pub fn draw_through(&mut self, route: Route) {
        self.route = route;
        self.guest.send_whole_lists(route == Route::WholeLists);
    }

    /// Takes the screen away and draws it again from nothing.
    pub fn draw_again(&mut self) {
        for batch in self.guest.redraw().into_iter().flatten() {
            self.send(&batch);
        }
    }

    fn send(&mut self, batch: &[u8]) {
        let pieces = if self.route == Route::Split {
            astral_guest::pieces(batch)
        } else {
            vec![batch.to_vec()]
        };

        for piece in pieces {
            let rewritten = app::rewrite(&piece);
            self.apply(rewritten.as_deref().unwrap_or(&piece));
        }

        self.settle();
    }

    pub fn repaint(&mut self) {
        let batch = self.guest.repaint();
        let rewritten = app::rewrite(&batch);
        self.apply(rewritten.as_deref().unwrap_or(&batch));
        self.settle();
    }

    pub fn restyle(&mut self) {
        let batch = self.guest.repaint();
        let rewritten = app::rewrite(&batch);
        self.apply(rewritten.as_deref().unwrap_or(&batch));
        let mut backdrop = Vec::new();

        {
            let _held = app::state::wire();
            app::theme::collect_backdrop(&mut backdrop);
        }

        self.apply(&backdrop);
        self.settle();
    }

    fn apply(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }

        if let Some(batch) = replay::read(bytes) {
            self.shown.apply_batch(&batch);
            self.sprung.observe(bytes);
            self.changed = true;
        }
    }

    pub fn settle(&mut self) {
        for _ in 0..MAXIMUM_PASSES {
            let delivered = self.bridge.take_delivered();
            let pending = app::pending_updates();
            let presses = self.bridge.take_presses();

            if delivered.is_empty() && pending.is_empty() && presses.is_empty() {
                return;
            }

            for bytes in delivered.iter().chain([&pending]) {
                self.apply(bytes);
            }

            for press in presses {
                self.press_identified(&press);
            }
        }
    }

    fn press_identified(&mut self, press: &QueuedPress) {
        let found = self.shown.tree().and_then(|tree| {
            identified(&tree, &press.identifier, press.prefix, press.after)
                .filter(|node| reads(&tree, *node, &press.label))
        });

        if press.locate {
            app::press_outcome::performed(found.is_some());
            return;
        }

        let Some(node) = found else {
            self.missed = true;
            app::press_outcome::performed(false);
            app::developer_log(&format!(
                "astral.ui.press: no control matched {}",
                press.identifier
            ));
            return;
        };

        app::press_outcome::performed(true);
        let pressed = self.event(node, PRESS, &Payload::Empty);

        if pressed.is_some_and(|pressed| !pressed.handled) {
            self.unhandled
                .push(json!({ "kind": "press", "node": node }));
        }
    }

    pub fn event(&mut self, node: i32, event: &str, payload: &Payload) -> Option<Pressed> {
        let frame = EventNames(self.names.table()).encode(event, node, payload)?;
        let composed =
            app::composer_event(&frame).and_then(|before| event_text(before.get(EVENT_HEADER..)?));
        let outcome = guest_event::handle(&frame);
        self.settle();

        Some(Pressed {
            handled: outcome != guest_event::PASS,
            close_menu: outcome == guest_event::HANDLED_CLOSE_MENU,
            source: self.guest.source_of(node),
            composed,
        })
    }

    pub fn pump(&mut self, now_ms: f64) -> Pumped {
        #[cfg(target_os = "wasi")]
        {
            astral_core::support::executor::run_due();
            astral_core::lua::host::timers::fire_due();
        }

        self.bridge.open_early();
        self.bridge.play_scores();
        self.settle();
        let moving = app::tweens_active();

        if moving {
            let frame = app::tween_frame(now_ms);
            self.apply(&frame);
        }

        if let Some(batch) = self
            .sprung
            .frame(now_ms)
            .and_then(|frame| replay::read(&frame))
        {
            self.shown.apply_batch(&batch);
            self.changed = true;
        }

        let mut effects = self.bridge.take_effects();
        effects.append(&mut self.unhandled);
        effects.extend(self.unused_permissions_changed());
        effects.extend(generated_images());

        Pumped {
            changed: std::mem::take(&mut self.changed),
            effects,
            inbound: self.bridge.take_inbound(),
            injected: self.bridge.take_injected(),
            next_ms: soonest(
                soonest(app::tween_wait(now_ms), self.sprung.next_ms()),
                soonest(self.bridge.next_beat().map(ms_until), next_due_ms()),
            ),
        }
    }

    fn unused_permissions_changed(&mut self) -> Option<Value> {
        let plugins: Vec<Value> = astral_core::lua::host::unused_permissions()
            .into_iter()
            .map(|report| json!({ "id": report.id, "name": report.name, "unused": report.unused }))
            .collect();
        let report = Value::from(plugins);

        if report == self.unused_permissions {
            return None;
        }

        self.unused_permissions = report.clone();

        Some(json!({ "kind": "unusedPermissions", "plugins": report }))
    }

    pub fn skip(&self, length_ms: f64) {
        self.bridge.skip(length_ms);
    }

    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    pub fn tree(&self) -> Option<Value> {
        self.shown.tree()
    }

    /// The whole screen as Discord drew it, before any addon changed it.
    pub fn screen_by_discord(&self) -> Option<Value> {
        let batch = Guest::new(None).show(self.guest.shown())?;
        let mut drawn = Replay::with_names(self.names.table().to_vec());
        drawn.apply_batch(&replay::read(&batch)?);

        drawn.tree()
    }

    /// A node's properties as Discord drew it, before any addon changed them.
    pub fn drawn_by_discord(&self, node: i64) -> Option<Value> {
        original(&self.guest, &self.names, node)
    }

    pub fn why(&self, node: i64) -> Why {
        self.tree()
            .map(|tree| why(&tree, &self.guest, &self.names, node))
            .unwrap_or_default()
    }

    pub fn source_of(&self, node: i32) -> Option<i32> {
        self.guest.source_of(node)
    }

    pub fn dev(&mut self, job: &Value) -> Value {
        if job["route"] == SCREEN_ROUTE {
            return json!({ "status": 200, "body": self.tree() });
        }

        let mut request = app::dev_relay::relayed_request(job);
        self.missed = false;
        let mut response = app::dev_server::handle(&mut request, &app::dev_server::pairing_code());
        self.settle();

        if self.missed && request.route == PRESS_ROUTE {
            response.body["pressed"] = json!(false);
        }

        json!({ "status": response.status, "body": response.body })
    }

    pub fn complete(&mut self, answer: &Value) {
        complete(answer);
        self.settle();
    }
}

fn generated_images() -> impl Iterator<Item = Value> {
    astral_core::support::generated_images::take_fresh()
        .into_iter()
        .map(|(name, png)| {
            json!({
                "kind": "image",
                "name": name,
                "png": astral_core::support::base64::encode_base64(&png),
            })
        })
}

fn ms_until(due: std::time::Instant) -> f64 {
    due.saturating_duration_since(std::time::Instant::now())
        .as_secs_f64()
        * 1000.0
}

fn soonest(first: Option<f64>, second: Option<f64>) -> Option<f64> {
    first.into_iter().chain(second).reduce(f64::min)
}

#[cfg(target_os = "wasi")]
fn next_due_ms() -> Option<f64> {
    let jobs = astral_core::support::executor::next_due();
    let timers = astral_core::lua::host::timers::next_due();

    jobs.into_iter().chain(timers).min().map(ms_until)
}

#[cfg(not(target_os = "wasi"))]
fn next_due_ms() -> Option<f64> {
    None
}

struct OnScreen<'a> {
    node: &'a Value,
    hidden: bool,
}

fn in_screen_order<'a>(node: &'a Value, covered: bool, found: &mut Vec<OnScreen<'a>>) {
    let hidden = covered || node["props"]["accessibilityHidden"] == true;
    found.push(OnScreen { node, hidden });

    for child in node["children"].as_array().into_iter().flatten() {
        in_screen_order(child, hidden, found);
    }
}

fn pressable(node: &Value) -> bool {
    hears(node, PRESS)
}

fn hears(node: &Value, event: &str) -> bool {
    node["props"]["on"]
        .as_array()
        .is_some_and(|events| events.iter().any(|heard| heard == event))
}

/// A row that its list reacts for: pressing it presses neither itself nor what follows it.
fn is_row(tree: &Value, node: &Value) -> bool {
    let mut above = Vec::new();

    !within_reach(node)
        && locate(tree, node["id"].as_i64().unwrap_or_default(), &mut above).is_some()
        && above.iter().any(|parent| parent["kind"] == "list")
}

fn within_reach(node: &Value) -> bool {
    pressable(node)
        || node["children"]
            .as_array()
            .into_iter()
            .flatten()
            .any(within_reach)
}

pub(crate) fn identified(
    tree: &Value,
    identifier: &str,
    prefix: bool,
    after: usize,
) -> Option<i32> {
    identified_by(tree, after, |own| {
        if prefix {
            own.starts_with(identifier)
        } else {
            own == identifier
        }
    })
}

/// The node to press for the last one whose identifier `is_wanted`, or the `after`th pressable one that follows it.
pub(crate) fn identified_by(
    tree: &Value,
    after: usize,
    is_wanted: impl Fn(&str) -> bool,
) -> Option<i32> {
    let mut nodes = Vec::new();
    in_screen_order(tree, false, &mut nodes);

    let matches = |node: &Value| node["props"][IDENTIFIER].as_str().is_some_and(&is_wanted);

    let start = nodes
        .iter()
        .rposition(|shown| !shown.hidden && matches(shown.node))?;

    let chosen = if after == 0 {
        if is_row(tree, nodes[start].node) {
            nodes[start].node
        } else {
            nodes[start..]
                .iter()
                .map(|shown| shown.node)
                .find(|node| pressable(node))
                .unwrap_or(nodes[start].node)
        }
    } else {
        nodes[start + 1..]
            .iter()
            .map(|shown| shown.node)
            .filter(|node| pressable(node))
            .nth(after - 1)?
    };

    i32::try_from(chosen["id"].as_i64()?).ok()
}

/// The last element whose identifier `is_wanted`, or the first one from there on that hears `event`.
pub(crate) fn hearing(tree: &Value, event: &str, is_wanted: impl Fn(&str) -> bool) -> Option<i32> {
    let mut nodes = Vec::new();
    in_screen_order(tree, false, &mut nodes);

    let start = nodes.iter().rposition(|shown| {
        !shown.hidden
            && shown.node["props"][IDENTIFIER]
                .as_str()
                .is_some_and(&is_wanted)
    })?;
    let chosen = nodes[start..]
        .iter()
        .map(|shown| shown.node)
        .find(|node| hears(node, event))
        .unwrap_or(nodes[start].node);

    i32::try_from(chosen["id"].as_i64()?).ok()
}

fn reads(tree: &Value, node: i32, label: &str) -> bool {
    if label.is_empty() {
        return true;
    }

    let mut nodes = Vec::new();
    in_screen_order(tree, false, &mut nodes);

    nodes.iter().any(|shown| {
        shown.node["id"].as_i64() == Some(i64::from(node))
            && shown.node["props"]["accessibilityLabel"]
                .as_str()
                .map(str::trim)
                == Some(label)
    })
}

fn owned(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

fn axes(value: &Value) -> [f64; 3] {
    ["x", "y", "z"].map(|axis| value[axis].as_f64().unwrap_or_default())
}

fn complete(answer: &Value) {
    let request = answer["request"].as_u64().unwrap_or_default();

    match answer["kind"].as_str().unwrap_or_default() {
        "discord" => app::complete_request(CompletedRequest {
            request,
            status: answer["status"].as_i64().unwrap_or_default(),
            ok: answer["ok"].as_bool().unwrap_or_default(),
            url: owned(&answer["url"]).unwrap_or_default(),
            headers: answer["headers"].to_string(),
            body: owned(&answer["body"]).unwrap_or_default(),
            body_base64: owned(&answer["body_base64"]),
            error: owned(&answer["error"]),
        }),
        "webAuth" => app::complete_web_auth(
            request,
            owned(&answer["url"]),
            owned(&answer["cookies"]),
            owned(&answer["error"]),
        ),
        "pickFile" => {
            let data = answer["data"]
                .as_str()
                .and_then(astral_core::support::base64::decode_base64);

            match (data, answer["error"].as_str()) {
                (Some(data), None) => app::complete_file_pick_from(
                    request,
                    answer["name"].as_str().unwrap_or_default(),
                    data.as_slice(),
                ),
                (_, error) => app::complete_file_pick(request, None, None, error),
            }
        }
        "pickDate" => app::complete_date(request, answer["picked"].as_i64()),
        "editMedia" => {
            app::complete_media_edit(request, answer["saved"].as_bool().unwrap_or_default());
        }
        "editText" => app::complete_text_edit(request, owned(&answer["value"])),
        "notificationReply" => app::notification_reply(
            owned(&answer["plugin"]).unwrap_or_default(),
            owned(&answer["channel"]).unwrap_or_default(),
            owned(&answer["message"]).unwrap_or_default(),
            owned(&answer["text"]).unwrap_or_default(),
        ),
        "capture" => {
            let data = answer["data"]
                .as_str()
                .and_then(astral_core::support::base64::decode_base64);

            let outcome = match &data {
                Some(data) => Ok(capture::Captured {
                    data,
                    format: answer["format"].as_str().unwrap_or_default(),
                    width: answer["width"].as_i64().unwrap_or_default(),
                    height: answer["height"].as_i64().unwrap_or_default(),
                    duration_ms: answer["duration"].as_i64().unwrap_or_default(),
                }),
                None => Err(answer["error"].as_str().unwrap_or("cancelled")),
            };

            app::complete_capture(request, outcome);
        }
        "motion" => app::motion_sample(Sample {
            at_ms: answer["at"].as_f64().unwrap_or_default(),
            gravity: axes(&answer["gravity"]),
            acceleration: axes(&answer["acceleration"]),
            rotation: axes(&answer["rotation"]),
        }),
        "event" => app::emit_event(answer["name"].as_str().unwrap_or_default()),
        _ => {}
    }
}
