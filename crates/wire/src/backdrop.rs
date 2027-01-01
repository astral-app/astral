use super::tag::{Op, Tag};
use core::ffi::c_int;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use super::cursor::Cursor;
use super::format::{Span, batch_of, property_cursor, spans_of};
use super::insert::InsertMotion;
use super::out::{AstralWireBuffer, Out, PropertyOut};
use super::patch::read_identifier;
use super::properties;
use super::shader::{self, Painting};

use super::theme::wire_background_stops;

const STOPS: usize = 8;
const DEFAULT_ANGLE: f64 = 180.0;

/// One picture of a living background and how it drifts; at rest it fills the chat unmoved.
#[derive(Clone, Debug, PartialEq)]
pub struct LivingLayer {
    pub picture: String,
    pub motion: InsertMotion,
}

struct Backdrop {
    root: i32,
    root_children: Vec<i32>,
    gradient_node: i32,
    angle: f64,
    stops: Vec<u32>,
    image: Vec<u8>,
    animated: bool,
    opacity: f64,
    living: Vec<LivingLayer>,
    painting: Option<Painting>,
    living_opacity: f64,
    bodies: BTreeMap<i32, Body>,
}

impl Backdrop {
    fn lives(&self) -> bool {
        !self.living.is_empty() || self.painting.is_some()
    }
}

#[derive(Default)]
struct Body {
    image_node: i32,
    animated: bool,
    children: Vec<i32>,
    shown: Vec<u8>,
    living: Living,
}

/// The box over a chat that holds the drifting pictures, and the nodes inside it.
#[derive(Default)]
struct Living {
    node: i32,
    layers: Vec<i32>,
    painted: i32,
    left: bool,
}

static BACKDROP: Mutex<Backdrop> = Mutex::new(Backdrop {
    root: 0,
    root_children: Vec::new(),
    gradient_node: 0,
    angle: DEFAULT_ANGLE,
    stops: Vec::new(),
    image: Vec::new(),
    animated: false,
    opacity: 1.0,
    living: Vec::new(),
    painting: None,
    living_opacity: 1.0,
    bodies: BTreeMap::new(),
});

static GRADIENT_READ: AtomicBool = AtomicBool::new(false);
static GRADIENT_CHANGED: AtomicBool = AtomicBool::new(false);

/// Whether Discord's gradient changed since an addon drew something from it.
pub fn gradient_changed() -> bool {
    GRADIENT_CHANGED.load(Ordering::Acquire)
}

pub fn take_gradient_changed() -> bool {
    GRADIENT_CHANGED.swap(false, Ordering::AcqRel)
}

const CHAT_BODY: &[u8] = b"chat-body";
const IMAGE_PROPERTIES: u16 = 6;
const ANIMATION_PROPERTIES: u16 = 6;
const LAYER_PROPERTIES: u16 = 5;
const LIVING_PROPERTIES: u16 = 4;
const MAX_BODIES: usize = 32;
const MAX_NODE_SPANS: usize = 64;

fn put_image(out: &mut Out, body: &mut Body, image: &[u8], opacity: f64) {
    let properties = properties::current();

    if body.image_node == 0 {
        body.image_node = super::decorate::wire_allocate_node();
        out.create(body.image_node, b"image", IMAGE_PROPERTIES);
    } else {
        out.update(body.image_node, IMAGE_PROPERTIES);
    }

    out.prop_bool(properties.absolute, true);
    out.prop_string(properties.width, b"fill");
    out.prop_string(properties.height, b"fill");
    out.prop_string(properties.resize_mode, b"cover");
    out.prop_number(properties.opacity, opacity);
    out.prop_string(properties.uri, image);
    body.shown = image.to_vec();
}

fn put_animation(out: &mut Out, body: &mut Body, animation: &[u8], opacity: f64) {
    let properties = properties::current();

    if body.image_node == 0 {
        body.image_node = super::decorate::wire_allocate_node();
        out.create(body.image_node, b"lottie", ANIMATION_PROPERTIES);
    } else {
        out.update(body.image_node, ANIMATION_PROPERTIES);
    }

    out.prop_bool(properties.absolute, true);
    out.prop_string(properties.width, b"fill");
    out.prop_string(properties.height, b"fill");
    out.prop_number(properties.opacity, opacity);
    out.prop_bool(properties.r#loop, true);
    out.prop_string(properties.src, animation);
    body.shown = animation.to_vec();
}

fn put_children(out: &mut Out, id: i32, children: &[i32]) {
    out.put_op(Op::SetChildren);
    out.put(&id.to_le_bytes());
    out.put32(children.len() as u32);

    for child in children {
        out.put(&child.to_le_bytes());
    }
}

impl Living {
    fn stop(&mut self) {
        self.layers
            .drain(..)
            .for_each(super::tween::wire_tween_forget);
        shader::forget(std::mem::take(&mut self.painted));
        self.left = self.left || self.node != 0;
        self.node = 0;
    }

    /// Nothing moves before the box can hide what the pictures drift past its edges.
    fn show(
        &mut self,
        out: &mut Out,
        layers: &[LivingLayer],
        painting: Option<&Painting>,
        opacity: f64,
    ) {
        let Some(clip) = properties::property_named("clip") else {
            return;
        };

        let painting = painting.filter(|_| shader::supported());

        if self.node != 0 || (layers.is_empty() && painting.is_none()) {
            return;
        }

        let properties = properties::current();
        self.node = super::decorate::wire_allocate_node();
        out.create(self.node, b"view", LIVING_PROPERTIES + 1);
        out.prop_bool(properties.absolute, true);
        out.prop_string(properties.width, b"fill");
        out.prop_string(properties.height, b"fill");
        out.prop_number(properties.opacity, opacity);
        out.prop_bool(clip, true);

        if let Some(painting) = painting {
            self.painted = super::decorate::wire_allocate_node();
            shader::create(out, self.painted, painting);
            put_children(out, self.node, &[self.painted]);
            return;
        }

        for layer in layers {
            let node = super::decorate::wire_allocate_node();
            out.create(node, b"image", LAYER_PROPERTIES);
            out.prop_bool(properties.absolute, true);
            out.prop_string(properties.width, b"fill");
            out.prop_string(properties.height, b"fill");
            out.prop_string(properties.resize_mode, b"cover");
            out.prop_string(properties.uri, layer.picture.as_bytes());
            self.layers.push(node);
        }

        put_children(out, self.node, &self.layers);

        for (node, layer) in self.layers.iter().zip(layers) {
            super::tween::wire_tween_calm(out, *node, layer.motion);
        }
    }
}

fn put_body(out: &mut Out, id: i32, body: &mut Body, image: &[u8], opacity: f64, animated: bool) {
    if body.image_node != 0 && body.animated != animated {
        body.image_node = 0;
        body.shown.clear();
    }

    body.animated = animated;

    if !image.is_empty() && body.shown != image {
        if animated {
            put_animation(out, body, image, opacity);
        } else {
            put_image(out, body, image, opacity);
        }
    }

    let (image_node, living) = (body.image_node, body.living.node);
    let mut children: Vec<i32> = body
        .children
        .iter()
        .copied()
        .filter(|child| *child != image_node && *child != living)
        .collect();

    if living != 0 {
        children.insert(0, living);
    }

    if !image.is_empty() && image_node != 0 {
        children.insert(0, image_node);
    }

    put_children(out, id, &children);
}

fn drop_body(backdrop: &mut Backdrop, id: i32) {
    if let Some(mut body) = backdrop.bodies.remove(&id) {
        body.living.stop();
    }
}

fn observe_bodies(backdrop: &mut Backdrop, bytes: *const u8, spans: &[Span]) -> Vec<i32> {
    let mut touched = Vec::new();

    for gone in super::children::removed_descendants().iter() {
        drop_body(backdrop, *gone);
    }

    for span in spans {
        let data = batch_of(bytes, span);

        match Op::parse(span.op) {
            Some(Op::Create)
                if read_identifier(data, span)
                    .is_some_and(|(identifier, _)| identifier == CHAT_BODY) =>
            {
                if backdrop.bodies.len() >= MAX_BODIES {
                    continue;
                }

                backdrop.bodies.entry(span.id).or_default().living.stop();
            }
            Some(Op::SetChildren) => {
                let Some(body) = backdrop.bodies.get_mut(&span.id) else {
                    continue;
                };

                body.children = (0..span.child_count)
                    .map(|index| super::format::child(data, span, index))
                    .collect();
                body.shown.clear();
                touched.push(span.id);
            }
            Some(Op::Remove) => {
                for index in 0..span.child_count {
                    drop_body(backdrop, super::format::child(data, span, index));
                }
            }
            _ => {}
        }
    }

    touched
}

fn read_gradient(bytes: &[u8], span: &Span) -> Option<(f64, Vec<u32>)> {
    let properties = properties::current();
    let (mut cursor, count) = property_cursor(bytes, span);

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();

        if property != properties.background_gradient || tag != Tag::Map {
            cursor.skip_value(tag, 0);
            continue;
        }

        return gradient_entries(&mut cursor, bytes, properties.angle, properties.colors);
    }

    None
}

fn gradient_entries(
    cursor: &mut Cursor,
    bytes: &[u8],
    angle_key: u16,
    colors_key: u16,
) -> Option<(f64, Vec<u32>)> {
    let mut angle = DEFAULT_ANGLE;
    let mut stops = Vec::new();
    let entries = cursor.read32();

    for _ in 0..entries {
        if cursor.failed() {
            break;
        }

        let key = cursor.read16();
        let tag = cursor.read8();

        if key == angle_key && tag == Tag::Double {
            if let Some(value) = cursor.take(8) {
                angle = f64::from_le_bytes(value.try_into().ok()?);
            }
        } else if key == colors_key && tag == Tag::Array {
            let colors = cursor.read32();

            for _ in 0..colors {
                if cursor.failed() {
                    break;
                }

                let stop_tag = cursor.read8();
                let at = cursor.offset();
                cursor.skip_value(stop_tag, 2);

                if cursor.failed()
                    || (stop_tag != Tag::Int && stop_tag != Tag::Long)
                    || stops.len() >= STOPS
                {
                    continue;
                }

                stops.push(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
            }
        } else {
            cursor.skip_value(tag, 1);
        }
    }

    (!cursor.failed() && !stops.is_empty()).then_some((angle, stops))
}

fn has_property(bytes: &[u8], span: &Span, wanted: u16) -> bool {
    let (mut cursor, count) = property_cursor(bytes, span);

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();

        if property == wanted {
            return true;
        }

        cursor.skip_value(tag, 0);
    }

    false
}

impl Backdrop {
    fn adopt_root_children(&mut self, children: Vec<i32>) {
        self.root_children = children;

        if !self.root_children.contains(&self.gradient_node) {
            self.forget_gradient();
        }
    }

    fn forget_gradient(&mut self) {
        self.gradient_node = 0;
        self.stops.clear();
    }

    fn read_root_child(&mut self, data: &[u8], span: &Span, gradient: u16) {
        match read_gradient(data, span) {
            Some((angle, stops)) => {
                self.gradient_node = span.id;
                self.angle = angle;
                self.stops = stops;
            }
            None if span.id == self.gradient_node && has_property(data, span, gradient) => {
                self.stops.clear();
            }
            None => {}
        }
    }
}

/// Discord paints the app theme on a stack directly under the root. Profiles, bubbles and
/// buttons have gradients of their own deeper in the tree, so only the root's children count.
fn observe_app_gradient(backdrop: &mut Backdrop, bytes: *const u8, spans: &[Span]) {
    let gradient = properties::current().background_gradient;

    if let Some(root) = spans.iter().rev().find(|span| span.op == Op::SetRoot)
        && root.id != backdrop.root
    {
        backdrop.root = root.id;
        backdrop.adopt_root_children(Vec::new());
    }

    for span in spans {
        let data = batch_of(bytes, span);

        match Op::parse(span.op) {
            Some(Op::SetChildren) if span.id == backdrop.root => {
                let children = (0..span.child_count)
                    .map(|index| super::format::child(data, span, index))
                    .collect();
                backdrop.adopt_root_children(children);
            }
            Some(Op::EditChildren) if span.id == backdrop.root => {
                backdrop
                    .root_children
                    .extend(super::format::edited_children(data, span));
            }
            Some(Op::Remove)
                if (0..span.child_count).any(|index| {
                    super::format::child(data, span, index) == backdrop.gradient_node
                }) =>
            {
                backdrop.forget_gradient();
            }
            _ => {}
        }
    }

    for span in spans {
        if (span.op == Op::Create || span.op == Op::Update)
            && backdrop.root_children.contains(&span.id)
        {
            backdrop.read_root_child(batch_of(bytes, span), span, gradient);
        }
    }
}

/// Reads the app theme again after a theme switch, whose colours astral puts on the screen itself.
pub fn note_recolored() {
    let Ok(shown) = BACKDROP.lock().map(|backdrop| backdrop.gradient_node) else {
        return;
    };

    let batch = super::theme::recolored_node(shown);
    let mut spans = [Span::default(); MAX_NODE_SPANS];

    let Some(used) = super::format::scan(&batch, &mut spans) else {
        return;
    };

    if let Ok(mut backdrop) = BACKDROP.lock() {
        observe_app_gradient(&mut backdrop, batch.as_ptr(), &spans[..used]);
    }
}

pub unsafe fn astral_wire_app_gradient(
    colors: *mut u32,
    capacity: usize,
    angle: *mut f64,
) -> usize {
    let Ok(backdrop) = BACKDROP.lock() else {
        return 0;
    };

    GRADIENT_READ.store(true, Ordering::Release);
    let mut stops = backdrop.stops.clone();
    let mut chosen = backdrop.angle;
    drop(backdrop);

    if stops.is_empty() {
        let mut theme = [0u32; STOPS];
        let count = unsafe { wire_background_stops(theme.as_mut_ptr(), STOPS) }.min(STOPS);
        stops = theme[..count].to_vec();
        chosen = DEFAULT_ANGLE;
    }

    let count = stops.len().min(capacity);

    if count > 0 && !colors.is_null() {
        unsafe { core::ptr::copy_nonoverlapping(stops.as_ptr(), colors, count) };
    }

    if let Some(angle) = unsafe { angle.as_mut() } {
        *angle = chosen;
    }

    count
}

pub unsafe fn wire_observe_app_gradient(
    bytes: *const u8,
    pointer: *const Span,
    count: usize,
    out: *mut Out,
    changed: *mut c_int,
    length: usize,
) {
    let spans = spans_of(pointer, count);

    let Ok(mut backdrop) = BACKDROP.lock() else {
        return;
    };

    let before = (backdrop.angle, backdrop.stops.clone());
    observe_app_gradient(&mut backdrop, bytes, spans);

    let changed_theme = before.0 != backdrop.angle || before.1 != backdrop.stops;

    if changed_theme && GRADIENT_READ.load(Ordering::Acquire) {
        GRADIENT_CHANGED.store(true, Ordering::Release);
    }

    let touched = observe_bodies(&mut backdrop, bytes, spans);

    if touched.is_empty() || (backdrop.image.is_empty() && !backdrop.lives()) {
        return;
    }

    let (Some(out), Some(changed)) = (unsafe { out.as_mut() }, unsafe { changed.as_mut() }) else {
        return;
    };

    if *changed == 0 {
        out.put(unsafe { core::slice::from_raw_parts(bytes, length) });
    }

    *changed = 1;
    let (image, opacity, animated) = (backdrop.image.clone(), backdrop.opacity, backdrop.animated);
    let (living, living_opacity) = (backdrop.living.clone(), backdrop.living_opacity);
    let painting = backdrop.painting.clone();

    for id in touched {
        if let Some(body) = backdrop.bodies.get_mut(&id) {
            body.living
                .show(out, &living, painting.as_ref(), living_opacity);
            put_body(out, id, body, &image, opacity, animated);
        }
    }
}

pub fn set_background(source: &[u8], opacity: f64, animated: bool) {
    if let Ok(mut backdrop) = BACKDROP.lock() {
        backdrop.image = source.to_vec();
        backdrop.animated = animated;
        backdrop.opacity = if opacity > 0.0 { opacity.min(1.0) } else { 1.0 };

        for body in backdrop.bodies.values_mut() {
            body.shown.clear();
        }
    }
}

/// What moves behind every chat: a shader where Discord can draw one, else the pictures.
pub fn set_living(layers: Vec<LivingLayer>, painting: Option<Painting>, opacity: f64) {
    if let Ok(mut backdrop) = BACKDROP.lock() {
        if backdrop.living == layers
            && backdrop.painting == painting
            && backdrop.living_opacity == opacity
        {
            return;
        }

        super::chat_pulse::listen(
            painting.as_ref().is_some_and(|painting| painting.listens),
            painting.as_ref().is_some_and(|painting| painting.wakes),
        );
        backdrop.living = layers;
        backdrop.painting = painting;
        backdrop.living_opacity = opacity;

        for body in backdrop.bodies.values_mut() {
            body.living.stop();
            body.shown.clear();
        }
    }
}

pub fn is_living() -> bool {
    BACKDROP.lock().is_ok_and(|backdrop| backdrop.lives())
}

pub unsafe fn astral_wire_refresh_backdrop(buffer: *mut AstralWireBuffer) -> c_int {
    let Some(buffer) = (unsafe { buffer.as_mut() }) else {
        return 0;
    };

    *buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    let Ok(mut backdrop) = BACKDROP.lock() else {
        return 0;
    };

    let (image, opacity, animated) = (backdrop.image.clone(), backdrop.opacity, backdrop.animated);
    let (living, living_opacity) = (backdrop.living.clone(), backdrop.living_opacity);
    let painting = backdrop.painting.clone();
    let mut out = Out::batch();
    let mut any = false;

    for (id, body) in backdrop.bodies.iter_mut() {
        let painted = !image.is_empty() || body.image_node != 0;
        let lives =
            !living.is_empty() || painting.is_some() || std::mem::take(&mut body.living.left);

        if !body.children.is_empty() && (painted || lives) {
            body.living
                .show(&mut out, &living, painting.as_ref(), living_opacity);
            put_body(&mut out, *id, body, &image, opacity, animated);
            any = true;
        }
    }

    if !any {
        out.discard();
        return 0;
    }

    c_int::from(out.finish(buffer))
}
