use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::Value;

use super::phoenix_nodes::{Node, Prop, deliver, edit_children, emit};
use super::toast_style::{self, Palette};
use crate::wire::out::Out;
use crate::wire::properties::{self, AstralWireProperties};

pub const PREFIX: &str = "astral.toast.";
const MAX_WAITING: usize = 16;
const PRIMARY_COLOR: u32 = 0xFF58_65F2;
const ON_PRIMARY_COLOR: u32 = 0xFFF2_F3F5;
const ICON_SIZE: f64 = 22.0;
const ENTER_OFFSET: f64 = -56.0;
const DETACH_GRACE_MS: f64 = 48.0;

static ROOT: AtomicI32 = AtomicI32::new(0);
static TOASTS: Mutex<BTreeMap<u64, Shown>> = Mutex::new(BTreeMap::new());
static ATTACHED: Mutex<Vec<i32>> = Mutex::new(Vec::new());
static SPECS: Mutex<BTreeMap<u64, Value>> = Mutex::new(BTreeMap::new());
static WAITING: Mutex<Waiting> = Mutex::new(Waiting::new());

/// Messages that came while every place was taken, oldest first.
#[derive(Default)]
pub struct Waiting(VecDeque<(u64, Value)>);

impl Waiting {
    pub const fn new() -> Self {
        Waiting(VecDeque::new())
    }

    /// Keeps a message for the next free place, or brings one that already waits up to date.
    pub fn keep(&mut self, toast: u64, spec: &Value) -> Kept {
        if let Some((_, waiting)) = self.0.iter_mut().find(|(waiting, _)| *waiting == toast) {
            *waiting = spec.clone();
            return Kept::Updated;
        }

        if self.0.len() >= MAX_WAITING {
            return Kept::Full;
        }

        self.0.push_back((toast, spec.clone()));
        Kept::Added
    }

    pub fn holds(&self, toast: u64) -> bool {
        self.0.iter().any(|(waiting, _)| *waiting == toast)
    }

    pub fn forget(&mut self, toast: u64) -> bool {
        let before = self.0.len();
        self.0.retain(|(waiting, _)| *waiting != toast);

        self.0.len() != before
    }

    pub fn first(&self) -> Option<(u64, Value)> {
        self.0.front().cloned()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    Added,
    Updated,
    Full,
}

fn waiting() -> MutexGuard<'static, Waiting> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Shown {
    banner: i32,
    offset: f64,
    nodes: Vec<i32>,
    generation: u64,
}

static ANCHOR: AtomicI32 = AtomicI32::new(0);

pub fn anchor_in_use() -> i32 {
    ANCHOR.load(Ordering::Acquire)
}

fn anchor() -> i32 {
    match (ANCHOR.load(Ordering::Acquire), ROOT.load(Ordering::Acquire)) {
        (0, 0) => crate::wire::children::topmost_known().unwrap_or(0),
        (0, root) => root,
        (anchor, _) => anchor,
    }
}

pub fn note_root(root: i32) {
    if root != 0 {
        ROOT.store(root, Ordering::Release);
    }
}

fn text(
    properties: &AstralWireProperties,
    value: &str,
    size: f64,
    color: u32,
    weight: i32,
) -> Node {
    Node::new(b"text")
        .with(properties.text, Prop::Text(value.as_bytes().to_vec()))
        .with(properties.font_size, Prop::Number(size))
        .with(properties.color, Prop::Long(color))
        .with(properties.font_weight, Prop::Int(weight))
}

fn field<'a>(spec: &'a Value, key: &str) -> &'a str {
    spec[key].as_str().unwrap_or_default()
}

fn icon(properties: &AstralWireProperties, spec: &Value, palette: &Palette) -> Option<Node> {
    let uri = field(spec, "icon");

    let resolved = if uri.starts_with("res://") {
        crate::wire::decorate::icon_uri(uri.as_bytes())?
    } else {
        uri.as_bytes().to_vec()
    };

    if resolved.is_empty() {
        return None;
    }

    let tinted = spec["tinted_icon"].as_bool() != Some(false);
    let mut node = Node::new(b"image")
        .with(properties.uri, Prop::Text(resolved))
        .with(properties.width, Prop::Number(ICON_SIZE))
        .with(properties.height, Prop::Number(ICON_SIZE));

    if tinted {
        node = node.with(properties.tint, Prop::Long(palette.title));
    }

    Some(node)
}

fn progress(properties: &AstralWireProperties, fraction: f64, palette: &Palette) -> Node {
    let fraction = fraction.clamp(0.0, 1.0);

    let segment = |grow: f64, color: u32| {
        Node::new(b"view")
            .with(properties.flex, Prop::Number(grow))
            .with(properties.height, Prop::Text(b"fill".to_vec()))
            .with(properties.radius, Prop::Number(2.0))
            .with(properties.background, Prop::Long(color))
    };

    Node::new(b"view")
        .with(properties.direction, Prop::Text(b"row".to_vec()))
        .with(properties.width, Prop::Text(b"fill".to_vec()))
        .with(properties.height, Prop::Number(4.0))
        .with(properties.radius, Prop::Number(2.0))
        .with(properties.margin, Prop::Quad([0.0, 10.0, 0.0, 0.0]))
        .with(properties.background, Prop::Long(palette.fill))
        .child(segment(fraction, PRIMARY_COLOR))
        .child(segment(1.0 - fraction, 0))
}

fn buttons(
    properties: &AstralWireProperties,
    toast: u64,
    spec: &Value,
    palette: &Palette,
) -> Option<Node> {
    let entries = spec["buttons"]
        .as_array()
        .filter(|entries| !entries.is_empty())?;
    let mut row = Node::new(b"view")
        .with(properties.direction, Prop::Text(b"row".to_vec()))
        .with(properties.justify, Prop::Text(b"end".to_vec()))
        .with(properties.width, Prop::Text(b"fill".to_vec()))
        .with(properties.gap, Prop::Number(8.0))
        .with(properties.margin, Prop::Quad([0.0, 10.0, 0.0, 0.0]));

    for (index, entry) in entries.iter().enumerate() {
        let variant = field(entry, "variant");

        let (background, color) = match variant {
            "" | "primary" => (PRIMARY_COLOR, ON_PRIMARY_COLOR),
            "tertiary" => (0, palette.content),
            _ => (palette.fill, palette.title),
        };

        let identifier = format!("{PREFIX}{toast}.{}", index + 1);
        row = row.child(
            Node::new(b"view")
                .with(properties.background, Prop::Long(background))
                .with(properties.radius, Prop::Number(8.0))
                .with(properties.padding, Prop::Quad([12.0, 6.0, 12.0, 6.0]))
                .with(
                    properties.accessibility_id,
                    Prop::Text(identifier.into_bytes()),
                )
                .with(properties.role, Prop::Text(b"button".to_vec()))
                .with(properties.on, Prop::Events(&["press"]))
                .child(text(properties, field(entry, "content"), 14.0, color, 600)),
        );
    }

    Some(row)
}

fn card(toast: u64, spec: &Value, palette: &Palette) -> Node {
    let properties = properties::current();
    let mut words = Node::new(b"view").with(properties.flex, Prop::Number(1.0));

    if !field(spec, "title").is_empty() {
        words = words.child(text(
            &properties,
            field(spec, "title"),
            15.0,
            palette.title,
            600,
        ));
    }

    if !field(spec, "content").is_empty() {
        words = words.child(text(
            &properties,
            field(spec, "content"),
            13.0,
            palette.content,
            400,
        ));
    }

    let mut header = Node::new(b"view")
        .with(properties.direction, Prop::Text(b"row".to_vec()))
        .with(properties.gap, Prop::Number(10.0))
        .with(properties.align, Prop::Text(b"center".to_vec()));

    if let Some(icon) = icon(&properties, spec, palette) {
        header = header.child(icon);
    }

    let mut card = Node::new(b"view")
        .with(properties.background, Prop::Long(palette.card))
        .with(properties.radius, Prop::Number(16.0))
        .with(properties.padding, Prop::Quad([14.0, 12.0, 14.0, 12.0]))
        .with(properties.margin, Prop::Quad(margin(spec)))
        .with(properties.width, Prop::Text(b"fill".to_vec()))
        .child(header.child(words));

    if let Some(fraction) = spec["progress"].as_f64() {
        card = card.child(progress(&properties, fraction, palette));
    }

    if let Some(row) = buttons(&properties, toast, spec, palette) {
        card = card.child(row);
    }

    card
}

pub fn preview(spec: &Value) -> Node {
    card(0, spec, &Palette::DARK)
}

fn at_bottom(spec: &Value) -> bool {
    field(spec, "position") == "bottom"
}

fn bottom_inset() -> f32 {
    super::host::request(super::host::Request::Screen)
        .into_text()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|screen| screen["insets"]["bottom"].as_f64())
        .map_or(0.0, |inset| inset as f32)
}

fn margin(spec: &Value) -> [f32; 4] {
    if at_bottom(spec) {
        [12.0, 0.0, 12.0, 8.0 + bottom_inset()]
    } else {
        [12.0, 8.0, 12.0, 0.0]
    }
}

fn spoken(spec: &Value) -> Option<String> {
    if spec["announce"].as_bool() == Some(false) {
        return None;
    }

    let words: Vec<&str> = [field(spec, "title"), field(spec, "content")]
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect();
    (!words.is_empty()).then(|| words.join(". "))
}

fn enter_offset(spec: &Value) -> f64 {
    if at_bottom(spec) {
        -ENTER_OFFSET
    } else {
        ENTER_OFFSET
    }
}

fn banner(properties: &AstralWireProperties, spec: &Value, entering: bool) -> Node {
    let open = properties::property_named("open").unwrap_or_default();
    let dismissible = properties::property_named("dismissible").unwrap_or_default();
    let mut node = Node::new(b"banner")
        .with(open, Prop::Flag(true))
        .with(dismissible, Prop::Flag(true))
        .with(properties.width, Prop::Text(b"fill".to_vec()));

    if at_bottom(spec) {
        node = node.with_named("edge", Prop::Text(b"bottom".to_vec()));
    }

    if spec["passthrough"].as_bool() == Some(true) {
        node = node.with_named("passthrough", Prop::Flag(true));
    }

    if entering && let Some(words) = spoken(spec) {
        node = node.with_named("announce", Prop::Text(words.into_bytes()));
    }

    if !entering {
        return node;
    }

    let hidden = node.with(properties.opacity, Prop::Number(0.0));

    match properties::property_named("translateY") {
        Some(translate_y) => hidden.with(translate_y, Prop::Number(enter_offset(spec))),
        None => hidden,
    }
}

fn attached() -> std::sync::MutexGuard<'static, Vec<i32>> {
    ATTACHED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn attach(out: &mut Out, root: i32, banner: i32) {
    let discord = crate::wire::children::discord_children(root).len();
    let mut attached = attached();
    edit_children(out, root, discord + attached.len(), 0, &[banner]);
    attached.push(banner);
    ANCHOR.store(root, Ordering::Release);
}

fn detach(out: &mut Out, root: i32, banner: i32, nodes: &[i32]) {
    let discord = crate::wire::children::discord_children(root).len();
    let mut attached = attached();

    if let Some(position) = attached.iter().position(|child| *child == banner) {
        edit_children(out, root, discord + position, 1, &[]);
        attached.remove(position);
    }

    if attached.is_empty() {
        ANCHOR.store(0, Ordering::Release);
    }

    out.remove(nodes);
}

pub fn root_children_replaced() {
    attached().clear();
    ANCHOR.store(0, Ordering::Release);
    let shown: Vec<u64> = TOASTS
        .lock()
        .map(|toasts| toasts.keys().copied().collect())
        .unwrap_or_default();

    for toast in shown {
        if let Some(spec) = SPECS
            .lock()
            .ok()
            .and_then(|specs| specs.get(&toast).cloned())
        {
            crate::support::executor::spawn(move || {
                show(toast, &spec);
            });
        }
    }
}

fn schedule_close(toast: u64, generation: u64, spec: &Value) {
    if spec["progress"].is_number() {
        return;
    }

    let duration = spec["duration"].as_f64().map_or_else(
        || {
            toast_style::duration_for(&format!(
                "{} {}",
                field(spec, "title"),
                field(spec, "content")
            ))
        },
        |milliseconds| milliseconds.max(0.0) as u64,
    );

    if duration == 0 {
        return;
    }

    crate::support::executor::after(std::time::Duration::from_millis(duration), move || {
        let current = TOASTS
            .lock()
            .ok()
            .and_then(|toasts| toasts.get(&toast).map(|shown| shown.generation));

        if current == Some(generation) {
            close(toast);
        }
    });
}

fn note(spec: &Value) {
    if spec["preview"].as_bool() == Some(true) {
        return;
    }

    super::notification_log::record(
        super::notification_log::Kind::Toast,
        field(spec, "title"),
        field(spec, "content"),
    );
}

/// Fills the free places with the messages that have waited longest.
fn show_next() {
    if anchor() == 0 {
        *waiting() = Waiting::new();
        return;
    }

    loop {
        let next = waiting().first();

        let Some((toast, spec)) = next else {
            return;
        };

        show(toast, &spec);

        if waiting().holds(toast) {
            return;
        }
    }
}

fn tell_closed(toast: u64) {
    if toast != 0 {
        crate::support::executor::spawn(move || {
            crate::lua::host::sheet_event(toast, "closed", "", true)
        });
    }
}

/// Shows a message, or keeps it until a place is free, and says whether it will be seen.
pub fn show(toast: u64, spec: &Value) -> bool {
    let root = anchor();

    if root == 0 {
        return false;
    }

    let mut toasts = TOASTS.lock().unwrap_or_else(PoisonError::into_inner);

    if toasts.len() >= toast_style::limit() && !toasts.contains_key(&toast) {
        let kept = waiting().keep(toast, spec);

        if kept == Kept::Added {
            note(spec);
        }

        return kept != Kept::Full;
    }

    let entered_from_queue = waiting().forget(toast);
    let spec = &toast_style::placed(spec);
    let mut out = Out::batch();
    let generation = toasts.get(&toast).map_or(0, |shown| shown.generation + 1);
    let previous = toasts.remove(&toast);
    let entering = previous.is_none();

    if entering && !entered_from_queue {
        note(spec);
    }

    if let Some(previous) = previous {
        detach(&mut out, root, previous.banner, &previous.nodes);
    }

    let properties = properties::current();
    let mut nodes = Vec::new();
    let banner = emit(
        &mut out,
        &banner(&properties, spec, entering).child(card(toast, spec, &toast_style::palette(root))),
        &mut nodes,
    );
    attach(&mut out, root, banner);
    toasts.insert(
        toast,
        Shown {
            banner,
            offset: enter_offset(spec),
            nodes,
            generation,
        },
    );
    drop(toasts);

    if let Ok(mut specs) = SPECS.lock() {
        specs.insert(toast, spec.clone());
    }

    if entering {
        crate::wire::tween::wire_tween_toast(banner, enter_offset(spec), true);
    }

    deliver(out);
    super::host::wake_tweens();
    schedule_close(toast, generation, spec);
    true
}

pub fn close(toast: u64) {
    if waiting().forget(toast) {
        tell_closed(toast);
        return;
    }

    let root = anchor();

    let Some(shown) = TOASTS
        .lock()
        .ok()
        .and_then(|mut toasts| toasts.remove(&toast))
    else {
        return;
    };

    if let Ok(mut specs) = SPECS.lock() {
        specs.remove(&toast);
    }

    crate::wire::tween::wire_tween_toast(shown.banner, shown.offset, false);
    super::host::wake_tweens();
    crate::support::executor::after(
        std::time::Duration::from_millis(
            (crate::wire::tween::TOAST_TWEEN_MS + DETACH_GRACE_MS) as u64,
        ),
        move || {
            crate::wire::tween::wire_tween_forget(shown.banner);
            let mut out = Out::batch();
            detach(&mut out, root, shown.banner, &shown.nodes);
            deliver(out);
        },
    );
    tell_closed(toast);
    crate::support::executor::spawn(show_next);
}

pub fn press(identifier: &str) -> bool {
    let Some((toast, index)) = identifier
        .strip_prefix(PREFIX)
        .and_then(|rest| rest.split_once('.'))
    else {
        return false;
    };

    let (Ok(toast), Ok(index)) = (toast.parse::<u64>(), index.parse::<u32>()) else {
        return false;
    };

    let value = index.to_string();
    crate::support::executor::spawn(move || {
        crate::lua::host::sheet_event(toast, "press", &value, false)
    });
    true
}
