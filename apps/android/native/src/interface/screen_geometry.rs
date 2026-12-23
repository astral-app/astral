use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use crate::runtime::java::GlobalRef;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};
use serde_json::{Value, json};

use crate::{launch::activities, runtime::java};

const CAPTURE_TIMEOUT: Duration = Duration::from_secs(5);
const ANDROID_R: i32 = 30;
const ORIENTATION_PORTRAIT: i32 = 1;
const ORIENTATION_LANDSCAPE: i32 = 2;
const FREE_ORIENTATIONS: [i32; 5] = [-1, 2, 4, 10, 13];

pub struct Edges {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

fn int_field(env: &mut Env, object: &JObject, name: &str) -> Result<i32> {
    env.get_field(object, crate::runtime::java::name(name), jni::jni_sig!("I"))?
        .i()
}

pub fn rect_edges(env: &mut Env, rect: &JObject) -> Result<Edges> {
    Ok(Edges {
        left: int_field(env, rect, "left")?,
        top: int_field(env, rect, "top")?,
        right: int_field(env, rect, "right")?,
        bottom: int_field(env, rect, "bottom")?,
    })
}

fn insets(env: &mut Env, window_insets: &JObject) -> Result<Edges> {
    if java::sdk_level(env)? >= ANDROID_R {
        let bars = env
            .call_static_method(
                jni::jni_str!("android/view/WindowInsets$Type"),
                jni::jni_str!("systemBars"),
                jni::jni_sig!("()I"),
                &[],
            )?
            .i()?;
        let cutout = env
            .call_static_method(
                jni::jni_str!("android/view/WindowInsets$Type"),
                jni::jni_str!("displayCutout"),
                jni::jni_sig!("()I"),
                &[],
            )?
            .i()?;
        let edges = env
            .call_method(
                window_insets,
                jni::jni_str!("getInsets"),
                jni::jni_sig!("(I)Landroid/graphics/Insets;"),
                &[JValue::Int(bars | cutout)],
            )?
            .l()?;
        return rect_edges(env, &edges);
    }

    Ok(Edges {
        left: env
            .call_method(
                window_insets,
                jni::jni_str!("getSystemWindowInsetLeft"),
                jni::jni_sig!("()I"),
                &[],
            )?
            .i()?,
        top: env
            .call_method(
                window_insets,
                jni::jni_str!("getSystemWindowInsetTop"),
                jni::jni_sig!("()I"),
                &[],
            )?
            .i()?,
        right: env
            .call_method(
                window_insets,
                jni::jni_str!("getSystemWindowInsetRight"),
                jni::jni_sig!("()I"),
                &[],
            )?
            .i()?,
        bottom: env
            .call_method(
                window_insets,
                jni::jni_str!("getSystemWindowInsetBottom"),
                jni::jni_sig!("()I"),
                &[],
            )?
            .i()?,
    })
}

pub fn cutout_regions(env: &mut Env, window_insets: &JObject) -> Result<Vec<Edges>> {
    let cutout = env
        .call_method(
            window_insets,
            jni::jni_str!("getDisplayCutout"),
            jni::jni_sig!("()Landroid/view/DisplayCutout;"),
            &[],
        )?
        .l()?;

    if cutout.is_null() {
        return Ok(Vec::new());
    }

    let rects = env
        .call_method(
            &cutout,
            jni::jni_str!("getBoundingRects"),
            jni::jni_sig!("()Ljava/util/List;"),
            &[],
        )?
        .l()?;
    let count = env
        .call_method(&rects, jni::jni_str!("size"), jni::jni_sig!("()I"), &[])?
        .i()?;
    let mut regions = Vec::new();

    for index in 0..count {
        let rect = env
            .call_method(
                &rects,
                jni::jni_str!("get"),
                jni::jni_sig!("(I)Ljava/lang/Object;"),
                &[JValue::Int(index)],
            )?
            .l()?;
        regions.push(rect_edges(env, &rect)?);
    }

    Ok(regions)
}

pub fn density(env: &mut Env, context: &JObject) -> Result<f32> {
    let resources = env
        .call_method(
            context,
            jni::jni_str!("getResources"),
            jni::jni_sig!("()Landroid/content/res/Resources;"),
            &[],
        )?
        .l()?;
    let metrics = env
        .call_method(
            &resources,
            jni::jni_str!("getDisplayMetrics"),
            jni::jni_sig!("()Landroid/util/DisplayMetrics;"),
            &[],
        )?
        .l()?;

    env.get_field(&metrics, jni::jni_str!("density"), jni::jni_sig!("F"))?
        .f()
}

pub fn decor_view<'local>(env: &mut Env<'local>, activity: &JObject) -> Result<JObject<'local>> {
    let window = env
        .call_method(
            activity,
            jni::jni_str!("getWindow"),
            jni::jni_sig!("()Landroid/view/Window;"),
            &[],
        )?
        .l()?;

    env.call_method(
        &window,
        jni::jni_str!("getDecorView"),
        jni::jni_sig!("()Landroid/view/View;"),
        &[],
    )?
    .l()
}

fn orientation(env: &mut Env, activity: &JObject) -> Result<Value> {
    let resources = env
        .call_method(
            activity,
            jni::jni_str!("getResources"),
            jni::jni_sig!("()Landroid/content/res/Resources;"),
            &[],
        )?
        .l()?;
    let configuration = env
        .call_method(
            &resources,
            jni::jni_str!("getConfiguration"),
            jni::jni_sig!("()Landroid/content/res/Configuration;"),
            &[],
        )?
        .l()?;

    Ok(
        match env
            .get_field(
                &configuration,
                jni::jni_str!("orientation"),
                jni::jni_sig!("I"),
            )?
            .i()?
        {
            ORIENTATION_PORTRAIT => json!("portrait"),
            ORIENTATION_LANDSCAPE => json!("landscape"),
            _ => Value::Null,
        },
    )
}

fn orientation_locked(env: &mut Env, activity: &JObject) -> Result<bool> {
    let resolver = env
        .call_method(
            activity,
            jni::jni_str!("getContentResolver"),
            jni::jni_sig!("()Landroid/content/ContentResolver;"),
            &[],
        )?
        .l()?;
    let key = env.new_string("accelerometer_rotation")?;
    let rotation = env
        .call_static_method(
            jni::jni_str!("android/provider/Settings$System"),
            jni::jni_str!("getInt"),
            jni::jni_sig!("(Landroid/content/ContentResolver;Ljava/lang/String;I)I"),
            &[
                JValue::Object(&resolver),
                JValue::Object(&key),
                JValue::Int(1),
            ],
        )?
        .i()?;
    let requested = env
        .call_method(
            activity,
            jni::jni_str!("getRequestedOrientation"),
            jni::jni_sig!("()I"),
            &[],
        )?
        .i()?;

    Ok(rotation == 0 || !FREE_ORIENTATIONS.contains(&requested))
}

fn frame(edges: &Edges, density: f32) -> Value {
    json!({
        "x": edges.left as f32 / density,
        "y": edges.top as f32 / density,
        "width": (edges.right - edges.left) as f32 / density,
        "height": (edges.bottom - edges.top) as f32 / density,
    })
}

const UI_MODE_NIGHT_MASK: i32 = 0x30;
const UI_MODE_NIGHT_YES: i32 = 0x20;

pub fn configuration_traits(env: &mut Env, configuration: &JObject) -> Result<(&'static str, f32)> {
    let ui_mode = env
        .get_field(configuration, jni::jni_str!("uiMode"), jni::jni_sig!("I"))?
        .i()?;
    let font_scale = env
        .get_field(
            configuration,
            jni::jni_str!("fontScale"),
            jni::jni_sig!("F"),
        )?
        .f()?;

    let appearance = if ui_mode & UI_MODE_NIGHT_MASK == UI_MODE_NIGHT_YES {
        "dark"
    } else {
        "light"
    };

    Ok((appearance, font_scale))
}

fn activity_traits(env: &mut Env, activity: &JObject) -> Result<(&'static str, f32)> {
    let resources = env
        .call_method(
            activity,
            jni::jni_str!("getResources"),
            jni::jni_sig!("()Landroid/content/res/Resources;"),
            &[],
        )?
        .l()?;
    let configuration = env
        .call_method(
            &resources,
            jni::jni_str!("getConfiguration"),
            jni::jni_sig!("()Landroid/content/res/Configuration;"),
            &[],
        )?
        .l()?;

    configuration_traits(env, &configuration)
}

fn screen_of(env: &mut Env, activity: &JObject) -> Result<String> {
    let decor = decor_view(env, activity)?;
    let density = density(env, activity)?;
    let window_insets = env
        .call_method(
            &decor,
            jni::jni_str!("getRootWindowInsets"),
            jni::jni_sig!("()Landroid/view/WindowInsets;"),
            &[],
        )?
        .l()?;

    let (edges, regions) = if window_insets.is_null() {
        (
            Edges {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            Vec::new(),
        )
    } else {
        (
            insets(env, &window_insets)?,
            cutout_regions(env, &window_insets)?,
        )
    };

    let width = env
        .call_method(&decor, jni::jni_str!("getWidth"), jni::jni_sig!("()I"), &[])?
        .i()?;
    let height = env
        .call_method(
            &decor,
            jni::jni_str!("getHeight"),
            jni::jni_sig!("()I"),
            &[],
        )?
        .i()?;
    let (appearance, font_scale) = activity_traits(env, activity)?;
    let screen = json!({
        "width": width as f32 / density,
        "height": height as f32 / density,
        "insets": {
            "top": edges.top as f32 / density,
            "left": edges.left as f32 / density,
            "bottom": edges.bottom as f32 / density,
            "right": edges.right as f32 / density,
        },
        "regions": regions.iter().map(|region| frame(region, density)).collect::<Vec<_>>(),
        "orientation": orientation(env, activity)?,
        "orientation_locked": orientation_locked(env, activity)?,
        "appearance": appearance,
        "font_scale": font_scale,
    });

    Ok(screen.to_string())
}

static LAST_SCREEN: Mutex<Option<String>> = Mutex::new(None);
static REFRESH_QUEUED: AtomicBool = AtomicBool::new(false);

fn remember_screen(screen: &str) {
    *LAST_SCREEN.lock().unwrap_or_else(PoisonError::into_inner) = Some(screen.to_owned());
}

fn last_screen() -> Option<String> {
    LAST_SCREEN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

fn queue_screen_refresh(env: &mut Env, activity: GlobalRef) {
    if REFRESH_QUEUED.swap(true, Ordering::AcqRel) {
        return;
    }

    let queued = java::attempt(env, |env| {
        java::on_main(env, move |env| {
            REFRESH_QUEUED.store(false, Ordering::Release);
            remember_screen(&screen_of(env, activity.as_obj())?);
            Ok(())
        })
    });

    if queued.is_none() {
        REFRESH_QUEUED.store(false, Ordering::Release);
    }
}

pub fn screen(env: &mut Env) -> Option<String> {
    let activity = java::attempt(env, |env| activities::main(env)).flatten()?;

    if java::attempt(env, java::is_main_thread)? {
        let screen = java::attempt(env, |env| screen_of(env, &activity))?;
        remember_screen(&screen);

        return Some(screen);
    }

    let activity = java::attempt(env, |env| java::keep(env, &activity))?;
    queue_screen_refresh(env, activity);

    last_screen()
}

const PIXEL_COPY_SUCCESS: i32 = 0;

fn request_copy(
    env: &mut Env,
    activity: &JObject,
    finished: std::sync::mpsc::Sender<bool>,
) -> Result<Option<crate::runtime::java::GlobalRef>> {
    let window = env
        .call_method(
            activity,
            jni::jni_str!("getWindow"),
            jni::jni_sig!("()Landroid/view/Window;"),
            &[],
        )?
        .l()?;
    let decor = env
        .call_method(
            &window,
            jni::jni_str!("getDecorView"),
            jni::jni_sig!("()Landroid/view/View;"),
            &[],
        )?
        .l()?;
    let width = env
        .call_method(&decor, jni::jni_str!("getWidth"), jni::jni_sig!("()I"), &[])?
        .i()?;
    let height = env
        .call_method(
            &decor,
            jni::jni_str!("getHeight"),
            jni::jni_sig!("()I"),
            &[],
        )?
        .i()?;

    if width <= 0 || height <= 0 {
        return Ok(None);
    }

    let config = env
        .get_static_field(
            jni::jni_str!("android/graphics/Bitmap$Config"),
            jni::jni_str!("ARGB_8888"),
            jni::jni_sig!("Landroid/graphics/Bitmap$Config;"),
        )?
        .l()?;
    let bitmap = env
        .call_static_method(
            jni::jni_str!("android/graphics/Bitmap"),
            jni::jni_str!("createBitmap"),
            jni::jni_sig!("(IILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;"),
            &[
                JValue::Int(width),
                JValue::Int(height),
                JValue::Object(&config),
            ],
        )?
        .l()?;
    let interface =
        java::framework_class(env, "android/view/PixelCopy$OnPixelCopyFinishedListener")?;
    let listener = java::proxy(
        env,
        &interface,
        std::sync::Arc::new(move |env, invocation| {
            let boxed = java::element(env, &invocation.arguments, 0)?;
            let result = env
                .call_method(&boxed, jni::jni_str!("intValue"), jni::jni_sig!("()I"), &[])?
                .i()?;
            let _ = finished.send(result == PIXEL_COPY_SUCCESS);
            Ok(JObject::null())
        }),
    )?;
    let looper = env
        .call_static_method(
            jni::jni_str!("android/os/Looper"),
            jni::jni_str!("getMainLooper"),
            jni::jni_sig!("()Landroid/os/Looper;"),
            &[],
        )?
        .l()?;
    let handler = env.new_object(
        jni::jni_str!("android/os/Handler"),
        jni::jni_sig!("(Landroid/os/Looper;)V"),
        &[JValue::Object(&looper)],
    )?;
    env.call_static_method(
        jni::jni_str!("android/view/PixelCopy"),
        jni::jni_str!("request"),
        jni::jni_sig!("(Landroid/view/Window;Landroid/graphics/Bitmap;Landroid/view/PixelCopy$OnPixelCopyFinishedListener;Landroid/os/Handler;)V"),
        &[
            JValue::Object(&window),
            JValue::Object(&bitmap),
            JValue::Object(&listener),
            JValue::Object(&handler),
        ],
    )?;

    Ok(Some(java::keep(env, &bitmap)?))
}

fn encode_png(env: &mut Env, bitmap: &JObject) -> Result<String> {
    let format = env
        .get_static_field(
            jni::jni_str!("android/graphics/Bitmap$CompressFormat"),
            jni::jni_str!("PNG"),
            jni::jni_sig!("Landroid/graphics/Bitmap$CompressFormat;"),
        )?
        .l()?;
    let output = env.new_object(
        jni::jni_str!("java/io/ByteArrayOutputStream"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    env.call_method(
        bitmap,
        jni::jni_str!("compress"),
        jni::jni_sig!("(Landroid/graphics/Bitmap$CompressFormat;ILjava/io/OutputStream;)Z"),
        &[
            JValue::Object(&format),
            JValue::Int(100),
            JValue::Object(&output),
        ],
    )?;
    env.call_method(bitmap, jni::jni_str!("recycle"), jni::jni_sig!("()V"), &[])?;
    let bytes = env
        .call_method(
            &output,
            jni::jni_str!("toByteArray"),
            jni::jni_sig!("()[B"),
            &[],
        )?
        .l()?;
    let bytes = env.convert_byte_array(crate::runtime::java::typed::<jni::objects::JByteArray>(
        bytes,
    ))?;

    Ok(astral_core::support::base64::encode_base64(&bytes))
}

pub fn capture(env: &mut Env) -> Option<String> {
    let activity = java::attempt(env, |env| activities::main(env)).flatten()?;
    let activity = java::attempt(env, |env| java::keep(env, &activity))?;
    let (sender, receiver) = std::sync::mpsc::channel();
    let bitmap = java::attempt(env, |env| {
        java::on_main_sync(env, CAPTURE_TIMEOUT, move |env| {
            request_copy(env, activity.as_obj(), sender)
        })
    })
    .flatten()
    .flatten()?;

    if !receiver.recv_timeout(CAPTURE_TIMEOUT).unwrap_or(false) {
        return None;
    }

    java::attempt(env, |env| encode_png(env, bitmap.as_obj()))
}
