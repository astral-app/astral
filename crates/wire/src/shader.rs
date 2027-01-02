use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use super::chat_pulse::{self, Pulse};
use super::ids::current_channel;
use super::loops;
use super::out::Out;
use super::properties;
use super::tag::Tag;

/// What the host looks for when it draws the shader itself.
pub const VIEW: &str = "astral-shader";

pub const SAMPLE: &str = "astral-shader-sample";
const KIND: &[u8] = b"shader";
const HOST_DRAWS: bool = cfg!(target_os = "android");
const PROPERTIES: u16 = 5;
const PLAIN_PROPERTIES: u16 = 4;
const FRAME_MS: f64 = 1000.0 / 30.0;
const LONGEST_STEP_MS: f64 = 100.0;
const SECONDS: usize = 0;
const CHAT: usize = 20;

/// A shader and the numbers it reads. The first number is how many seconds it has run.
#[derive(Clone, Debug, PartialEq)]
pub struct Painting {
    pub source: String,
    pub inputs: Vec<f32>,
    pub speed: f64,
    /// Whether it reads how lively the chat is.
    pub listens: bool,
    /// Whether it stands still until a message arrives.
    pub wakes: bool,
}

/// How far one drawn shader has moved, and when its next picture is due.
pub struct Clock {
    inputs: Vec<f32>,
    speed: f64,
    wakes: bool,
    seconds: f64,
    drawn: Option<f64>,
}

impl Clock {
    pub fn new(painting: &Painting) -> Self {
        Self {
            inputs: painting.inputs.clone(),
            speed: painting.speed,
            wakes: painting.wakes,
            seconds: 0.0,
            drawn: None,
        }
    }

    fn due(&self, now: f64, pulse: &Pulse) -> Option<f64> {
        let Some(drawn) = self.drawn else {
            return Some(0.0);
        };

        if self.wakes && drawn >= pulse.wave_end() {
            return None;
        }

        Some((drawn + FRAME_MS - now).max(0.0))
    }

    /// The milliseconds until the next picture, or `None` while the shader waits for a message.
    pub fn wait_ms(&self, now: f64) -> Option<f64> {
        chat_pulse::with_pulse(now, |pulse| self.due(now, pulse))
    }

    /// Moves on by the time since the last picture and gives the numbers for this one.
    /// After a rest it goes on where it stopped.
    pub fn step(&mut self, now: f64) -> &[f32] {
        let passed = self.drawn.map_or(0.0, |drawn| now - drawn);
        let (chat, pace) = chat_pulse::with_pulse(now, |pulse| {
            let pace = if self.wakes { pulse.pace(now) } else { 1.0 };

            (pulse.numbers(current_channel(), now), pace)
        });

        self.drawn = Some(now);
        self.seconds += passed.min(LONGEST_STEP_MS) / 1000.0 * self.speed * pace;

        if let Some(seconds) = self.inputs.get_mut(SECONDS) {
            *seconds = self.seconds as f32;
        }

        if let Some(numbers) = self.inputs.get_mut(CHAT..CHAT + chat.len()) {
            numbers.copy_from_slice(&chat);
        }

        &self.inputs
    }
}

struct Shown {
    node: i32,
    clock: Clock,
}

static SHOWN: Mutex<Option<Painting>> = Mutex::new(None);
static SAMPLED: Mutex<Option<Painting>> = Mutex::new(None);
static CREATED: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static CLOCKS: Mutex<Vec<Shown>> = Mutex::new(Vec::new());

fn clocks() -> MutexGuard<'static, Vec<Shown>> {
    CLOCKS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn put_inputs(out: &mut Out, property: u16, inputs: &[f32]) {
    out.put16(property);
    out.put_tag(Tag::Array);
    out.put32(inputs.len() as u32);

    for input in inputs {
        out.put_tag(Tag::Double);
        out.put(&f64::from(*input).to_le_bytes());
    }
}

fn shown_slot() -> MutexGuard<'static, Option<Painting>> {
    SHOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The shader a host that draws it itself puts into its newest view.
pub fn shown() -> Option<Painting> {
    shown_slot().clone()
}

/// Tells a host that draws shaders itself about every view it can draw one into.
pub fn on_create(created: impl Fn() + Send + Sync + 'static) {
    let _ = CREATED.set(Box::new(created));
}

/// Whether this Discord has a view that draws a shader, or its host draws one.
pub fn supported() -> bool {
    HOST_DRAWS
        || ["shaderSource", "uniforms"]
            .iter()
            .all(|name| properties::property_named(name).is_some())
}

fn create_plain(out: &mut Out, node: i32, painting: &Painting) {
    let properties = properties::current();
    out.create(node, b"view", PLAIN_PROPERTIES);
    out.prop_bool(properties.absolute, true);
    out.prop_string(properties.width, b"fill");
    out.prop_string(properties.height, b"fill");
    out.prop_string(properties.accessibility_id, VIEW.as_bytes());
    *shown_slot() = Some(painting.clone());

    if let Some(created) = CREATED.get() {
        created();
    }
}

pub fn create(out: &mut Out, node: i32, painting: &Painting) {
    if HOST_DRAWS {
        create_plain(out, node, painting);
        return;
    }

    let (Some(source), Some(uniforms)) = (
        properties::property_named("shaderSource"),
        properties::property_named("uniforms"),
    ) else {
        return;
    };

    let properties = properties::current();
    out.create(node, KIND, PROPERTIES);
    out.prop_bool(properties.absolute, true);
    out.prop_string(properties.width, b"fill");
    out.prop_string(properties.height, b"fill");
    out.prop_string(source, painting.source.as_bytes());
    put_inputs(out, uniforms, &painting.inputs);

    clocks().push(Shown {
        node,
        clock: Clock::new(painting),
    });
}

pub fn forget(node: i32) {
    forget_all(&[node]);
}

pub fn forget_all(nodes: &[i32]) {
    clocks().retain(|shown| !nodes.contains(&shown.node));
}

pub fn draws_in_pages() -> bool {
    !HOST_DRAWS && supported()
}

pub fn sample(painting: Option<Painting>) {
    *SAMPLED.lock().unwrap_or_else(PoisonError::into_inner) = painting;
}

pub fn sampled() -> Option<Painting> {
    SAMPLED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// The studio's own view moves the shader, so a frame there does not redraw the whole phone.
pub fn rests(now: f64) -> bool {
    cfg!(target_family = "wasm")
        || loops::hidden()
        || loops::still()
        || loops::saving()
        || loops::left_alone(now)
}

pub fn wait_ms(now: f64) -> Option<f64> {
    let clocks = clocks();

    if clocks.is_empty() || rests(now) {
        return None;
    }

    clocks
        .iter()
        .filter_map(|shown| shown.clock.wait_ms(now))
        .reduce(f64::min)
}

/// Draws the next picture of every shader that has one due.
pub fn put_frames(out: &mut Out, now: f64) {
    let mut clocks = clocks();

    if clocks.is_empty() || rests(now) {
        return;
    }

    let Some(uniforms) = properties::property_named("uniforms") else {
        return;
    };

    for shown in clocks.iter_mut() {
        if shown.clock.wait_ms(now).is_none_or(|wait| wait > 1.0) {
            continue;
        }

        out.update(shown.node, 1);
        put_inputs(out, uniforms, shown.clock.step(now));
    }
}
