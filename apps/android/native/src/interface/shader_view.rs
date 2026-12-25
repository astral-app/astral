use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use astral_core::render::shader::{gl, vulkan};
use astral_core::wire::shader::{self, Painting};
use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};
use jni::sys::jlong;

use super::gles;
use super::vulkan_canvas;
use crate::host::system_actions::identified_view;
use crate::interface::screen_geometry;
use crate::launch::activities;
use crate::runtime::bridge::log;
use crate::runtime::java::{self, WeakRef, WeakSlot};

const LOOK_MS: jlong = 60;
const LOOKS: u32 = 50;
const TEND_MS: jlong = 500;
const FRAME: Duration = Duration::from_millis(33);
const REST: Duration = Duration::from_millis(150);
const LONGEST_STEP: f64 = 0.1;

static SHOWN: WeakSlot = WeakSlot::new();
static ROUND: AtomicU64 = AtomicU64::new(0);
static PAINTED: AtomicU64 = AtomicU64::new(0);

struct Window {
    pointer: *mut c_void,
    release: unsafe extern "C" fn(*mut c_void),
}

unsafe impl Send for Window {}

impl Drop for Window {
    fn drop(&mut self) {
        unsafe { (self.release)(self.pointer) };
    }
}

fn window_of(env: &Env, surface: &JObject) -> Option<Window> {
    type FromSurface =
        unsafe extern "C" fn(*mut jni::sys::JNIEnv, jni::sys::jobject) -> *mut c_void;

    let library = unsafe { libc::dlopen(c"libandroid.so".as_ptr(), libc::RTLD_NOW) };

    if library.is_null() {
        return None;
    }

    let (from_surface, release) = unsafe {
        (
            libc::dlsym(library, c"ANativeWindow_fromSurface".as_ptr()),
            libc::dlsym(library, c"ANativeWindow_release".as_ptr()),
        )
    };

    if from_surface.is_null() || release.is_null() {
        return None;
    }

    let from_surface = unsafe { std::mem::transmute::<*mut c_void, FromSurface>(from_surface) };
    let pointer = unsafe { from_surface(env.get_raw(), surface.as_raw()) };

    (!pointer.is_null()).then(|| Window {
        pointer,
        release: unsafe {
            std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void)>(release)
        },
    })
}

fn monotonic_ms() -> f64 {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &raw mut time) };

    time.tv_sec as f64 * 1000.0 + time.tv_nsec as f64 / 1_000_000.0
}

/// What a shader is drawn with: Vulkan, or OpenGL ES where the phone has no Vulkan that works.
enum Canvas {
    Vulkan(Box<vulkan_canvas::Canvas>),
    Gles(Box<gles::Canvas>),
}

impl Canvas {
    fn new(window: &Window, source: &str) -> std::result::Result<Self, String> {
        let program = vulkan::translated(source)?;

        match vulkan_canvas::Canvas::new(window.pointer, &program) {
            Ok(canvas) => Ok(Self::Vulkan(Box::new(canvas))),
            Err(reason) => {
                log(&format!("Drawing the shader without Vulkan: {reason}"));
                let (corners, points) = gl::translated(source)?;

                gles::Canvas::new(window.pointer, &corners, &points)
                    .map(|canvas| Self::Gles(Box::new(canvas)))
            }
        }
    }

    fn draw(&mut self, inputs: &[f32]) -> bool {
        match self {
            Self::Vulkan(canvas) => canvas.draw(inputs),
            Self::Gles(canvas) => canvas.draw(inputs),
        }
    }
}

fn paint(window: &Window, painting: &Painting, round: u64) -> std::result::Result<(), String> {
    let mut canvas = Canvas::new(window, &painting.source)?;
    let mut inputs = painting.inputs.clone();
    let (mut seconds, mut drawn) = (0.0, None);

    while ROUND.load(Ordering::Acquire) == round {
        let now = monotonic_ms();

        if drawn.is_some() && shader::rests(now) {
            std::thread::sleep(REST);
            continue;
        }

        let passed = drawn.map_or(0.0, |drawn: f64| (now - drawn) / 1000.0);
        seconds += passed.min(LONGEST_STEP) * painting.speed;
        drawn = Some(now);

        if let Some(clock) = inputs.first_mut() {
            *clock = seconds as f32;
        }

        if !canvas.draw(&inputs) {
            break;
        }

        std::thread::sleep(FRAME);
    }

    Ok(())
}

fn size_of(env: &mut Env, view: &JObject) -> Result<(i32, i32)> {
    let width = env
        .call_method(view, jni::jni_str!("getWidth"), jni::jni_sig!("()I"), &[])?
        .i()?;
    let height = env
        .call_method(view, jni::jni_str!("getHeight"), jni::jni_sig!("()I"), &[])?
        .i()?;

    Ok((width, height))
}

fn lay_out(env: &mut Env, canvas: &JObject, (width, height): (i32, i32)) -> Result<()> {
    env.call_method(
        canvas,
        jni::jni_str!("layout"),
        jni::jni_sig!("(IIII)V"),
        &[
            JValue::Int(0),
            JValue::Int(0),
            JValue::Int(width),
            JValue::Int(height),
        ],
    )?;

    Ok(())
}

fn add_canvas<'local>(env: &mut Env<'local>, view: &JObject) -> Result<Option<JObject<'local>>> {
    let (width, height) = size_of(env, view)?;

    if width == 0
        || height == 0
        || !env.is_instance_of(view, jni::jni_str!("android/view/ViewGroup"))?
    {
        return Ok(None);
    }

    let context = env
        .call_method(
            view,
            jni::jni_str!("getContext"),
            jni::jni_sig!("()Landroid/content/Context;"),
            &[],
        )?
        .l()?;
    let canvas = env.new_object(
        jni::jni_str!("android/view/TextureView"),
        jni::jni_sig!("(Landroid/content/Context;)V"),
        &[JValue::Object(&context)],
    )?;
    env.call_method(
        &canvas,
        jni::jni_str!("setOpaque"),
        jni::jni_sig!("(Z)V"),
        &[JValue::Bool(false)],
    )?;
    lay_out(env, &canvas, (width, height))?;
    let overlay = env
        .call_method(
            view,
            jni::jni_str!("getOverlay"),
            jni::jni_sig!("()Landroid/view/ViewGroupOverlay;"),
            &[],
        )?
        .l()?;
    env.call_method(
        &overlay,
        jni::jni_str!("add"),
        jni::jni_sig!("(Landroid/view/View;)V"),
        &[JValue::Object(&canvas)],
    )?;

    Ok(Some(canvas))
}

fn surface_of<'local>(env: &mut Env<'local>, canvas: &JObject) -> Result<Option<JObject<'local>>> {
    let texture = env
        .call_method(
            canvas,
            jni::jni_str!("getSurfaceTexture"),
            jni::jni_sig!("()Landroid/graphics/SurfaceTexture;"),
            &[],
        )?
        .l()?;

    if texture.is_null() {
        return Ok(None);
    }

    env.new_object(
        jni::jni_str!("android/view/Surface"),
        jni::jni_sig!("(Landroid/graphics/SurfaceTexture;)V"),
        &[JValue::Object(&texture)],
    )
    .map(Some)
}

fn start(env: &mut Env, canvas: &JObject, round: u64) -> Result<()> {
    let Some(surface) = surface_of(env, canvas)? else {
        return Ok(());
    };

    let (Some(window), Some(painting)) = (window_of(env, &surface), shader::shown()) else {
        return Ok(());
    };

    PAINTED.store(round, Ordering::Release);
    std::thread::spawn(move || match paint(&window, &painting, round) {
        Ok(()) => {
            let _ = PAINTED.compare_exchange(round, 0, Ordering::AcqRel, Ordering::Acquire);
        }
        Err(reason) => log(&format!("Failed to draw the shader: {reason}")),
    });

    Ok(())
}

/// Keeps the picture as large as its view, and draws again once the view comes back.
fn tend(env: &mut Env, view: WeakRef, canvas: WeakRef, round: u64) -> Result<()> {
    if ROUND.load(Ordering::Acquire) != round {
        return Ok(());
    }

    let (Some(shown), Some(picture)) = (view.upgrade_local(env)?, canvas.upgrade_local(env)?)
    else {
        return Ok(());
    };

    let size = size_of(env, &shown)?;

    if size.0 > 0 && size.1 > 0 && size != size_of(env, &picture)? {
        lay_out(env, &picture, size)?;
    }

    let is_painted = PAINTED.load(Ordering::Acquire) == round;

    if !is_painted {
        start(env, &picture, round)?;
    }

    let wait = if is_painted { TEND_MS } else { LOOK_MS };
    java::on_main_after(env, wait, move |env| tend(env, view, canvas, round))
}

fn look(env: &mut Env, round: u64, looks: u32) -> Result<()> {
    if ROUND.load(Ordering::Acquire) != round || looks == 0 {
        return Ok(());
    }

    let found = match activities::usable_main(env)? {
        Some(activity) => {
            let decor = screen_geometry::decor_view(env, &activity)?;
            identified_view(env, decor, shader::VIEW, false)?
        }
        None => None,
    };

    if let Some(view) = found
        && !SHOWN.holds(env, &view)?
        && let Some(canvas) = add_canvas(env, &view)?
    {
        SHOWN.set(env, Some(&view))?;
        let (view, canvas) = (java::watch(env, &view)?, java::watch(env, &canvas)?);

        return tend(env, view, canvas, round);
    }

    java::on_main_after(env, LOOK_MS, move |env| look(env, round, looks - 1))
}

/// Draws the picked shader wherever the wire opens a view for one.
pub fn install(env: &mut Env) {
    let Ok(vm) = env.get_java_vm() else {
        return;
    };

    shader::on_create(move || {
        let round = ROUND.fetch_add(1, Ordering::AcqRel) + 1;
        let outcome = java::attached(&vm, |env| {
            java::on_main_after(env, LOOK_MS, move |env| look(env, round, LOOKS))
        })
        .and_then(|posted| posted);

        if let Err(error) = outcome {
            log(&format!("Failed to look for the shader's view: {error}"));
        }
    });
}
