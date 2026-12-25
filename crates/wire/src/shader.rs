use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use super::loops;
use super::out::Out;
use super::properties;
use super::tag::Tag;

/// What the host looks for when it draws the shader itself.
pub const VIEW: &str = "astral-shader";

const KIND: &[u8] = b"shader";
const HOST_DRAWS: bool = cfg!(target_os = "android");
const PROPERTIES: u16 = 5;
const PLAIN_PROPERTIES: u16 = 4;
const FRAME_MS: f64 = 1000.0 / 30.0;
const LONGEST_STEP_MS: f64 = 100.0;
const SECONDS: usize = 0;

/// A shader and the numbers it reads. The first number is how many seconds it has run.
#[derive(Clone, Debug, PartialEq)]
pub struct Painting {
    pub source: String,
    pub inputs: Vec<f32>,
    pub speed: f64,
}

struct Clock {
    node: i32,
    inputs: Vec<f32>,
    speed: f64,
    seconds: f64,
    drawn: Option<f64>,
}

static SHOWN: Mutex<Option<Painting>> = Mutex::new(None);
static CREATED: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static CLOCKS: Mutex<Vec<Clock>> = Mutex::new(Vec::new());

fn clocks() -> MutexGuard<'static, Vec<Clock>> {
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

    clocks().push(Clock {
        node,
        inputs: painting.inputs.clone(),
        speed: painting.speed,
        seconds: 0.0,
        drawn: None,
    });
}

pub fn forget(node: i32) {
    clocks().retain(|clock| clock.node != node);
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
        .map(|clock| {
            clock
                .drawn
                .map_or(0.0, |drawn| (drawn + FRAME_MS - now).max(0.0))
        })
        .reduce(f64::min)
}

/// Moves every shader on by the time since its last picture; after a rest it goes on where it stopped.
pub fn put_frames(out: &mut Out, now: f64) {
    let mut clocks = clocks();

    if clocks.is_empty() || rests(now) {
        return;
    }

    let Some(uniforms) = properties::property_named("uniforms") else {
        return;
    };

    for clock in clocks.iter_mut() {
        let passed = clock.drawn.map_or(0.0, |drawn| now - drawn);

        if clock.drawn.is_some() && passed + 1.0 < FRAME_MS {
            continue;
        }

        clock.drawn = Some(now);
        clock.seconds += passed.min(LONGEST_STEP_MS) / 1000.0 * clock.speed;

        if let Some(seconds) = clock.inputs.get_mut(SECONDS) {
            *seconds = clock.seconds as f32;
        }

        out.update(clock.node, 1);
        put_inputs(out, uniforms, &clock.inputs);
    }
}
