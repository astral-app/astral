use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use jni::JNIEnv;
use jni::errors::Result;
use jni::objects::{GlobalRef, JObject, JValue};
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

fn int_field(env: &mut JNIEnv, object: &JObject, name: &str) -> Result<i32> {
    env.get_field(object, name, "I")?.i()
}

pub fn rect_edges(env: &mut JNIEnv, rect: &JObject) -> Result<Edges> {
    Ok(Edges {
        left: int_field(env, rect, "left")?,
        top: int_field(env, rect, "top")?,
        right: int_field(env, rect, "right")?,
        bottom: int_field(env, rect, "bottom")?,
    })
}

fn insets(env: &mut JNIEnv, window_insets: &JObject) -> Result<Edges> {
    if java::sdk_level(env)? >= ANDROID_R {
        let bars = env
            .call_static_method("android/view/WindowInsets$Type", "systemBars", "()I", &[])?
            .i()?;
        let cutout = env
            .call_static_method(
                "android/view/WindowInsets$Type",
                "displayCutout",
                "()I",
                &[],
            )?
            .i()?;
        let edges = env
            .call_method(
                window_insets,
                "getInsets",
                "(I)Landroid/graphics/Insets;",
                &[JValue::Int(bars | cutout)],
            )?
            .l()?;
        return rect_edges(env, &edges);
    }

    Ok(Edges {
        left: env
            .call_method(window_insets, "getSystemWindowInsetLeft", "()I", &[])?
            .i()?,
        top: env
            .call_method(window_insets, "getSystemWindowInsetTop", "()I", &[])?
            .i()?,
        right: env
            .call_method(window_insets, "getSystemWindowInsetRight", "()I", &[])?
            .i()?,
        bottom: env
            .call_method(window_insets, "getSystemWindowInsetBottom", "()I", &[])?
            .i()?,
    })
}

pub fn cutout_regions(env: &mut JNIEnv, window_insets: &JObject) -> Result<Vec<Edges>> {
    let cutout = env
        .call_method(
            window_insets,
            "getDisplayCutout",
            "()Landroid/view/DisplayCutout;",
            &[],
        )?
        .l()?;

    if cutout.is_null() {
        return Ok(Vec::new());
    }

    let rects = env
        .call_method(&cutout, "getBoundingRects", "()Ljava/util/List;", &[])?
        .l()?;
    let count = env.call_method(&rects, "size", "()I", &[])?.i()?;
    let mut regions = Vec::new();

    for index in 0..count {
        let rect = env
            .call_method(
                &rects,
                "get",
                "(I)Ljava/lang/Object;",
                &[JValue::Int(index)],
            )?
            .l()?;
        regions.push(rect_edges(env, &rect)?);
    }

    Ok(regions)
}

pub fn density(env: &mut JNIEnv, context: &JObject) -> Result<f32> {
    let resources = env
        .call_method(
            context,
            "getResources",
            "()Landroid/content/res/Resources;",
            &[],
        )?
        .l()?;
    let metrics = env
        .call_method(
            &resources,
            "getDisplayMetrics",
            "()Landroid/util/DisplayMetrics;",
            &[],
        )?
        .l()?;

    env.get_field(&metrics, "density", "F")?.f()
}

pub fn decor_view<'local>(env: &mut JNIEnv<'local>, activity: &JObject) -> Result<JObject<'local>> {
    let window = env
        .call_method(activity, "getWindow", "()Landroid/view/Window;", &[])?
        .l()?;

    env.call_method(&window, "getDecorView", "()Landroid/view/View;", &[])?
        .l()
}

fn orientation(env: &mut JNIEnv, activity: &JObject) -> Result<Value> {
    let resources = env
        .call_method(
            activity,
            "getResources",
            "()Landroid/content/res/Resources;",
            &[],
        )?
        .l()?;
    let configuration = env
        .call_method(
            &resources,
            "getConfiguration",
            "()Landroid/content/res/Configuration;",
            &[],
        )?
        .l()?;

    Ok(
        match env.get_field(&configuration, "orientation", "I")?.i()? {
            ORIENTATION_PORTRAIT => json!("portrait"),
            ORIENTATION_LANDSCAPE => json!("landscape"),
            _ => Value::Null,
        },
    )
}

fn orientation_locked(env: &mut JNIEnv, activity: &JObject) -> Result<bool> {
    let resolver = env
        .call_method(
            activity,
            "getContentResolver",
            "()Landroid/content/ContentResolver;",
            &[],
        )?
        .l()?;
    let key = env.new_string("accelerometer_rotation")?;
    let rotation = env
        .call_static_method(
            "android/provider/Settings$System",
            "getInt",
            "(Landroid/content/ContentResolver;Ljava/lang/String;I)I",
            &[
                JValue::Object(&resolver),
                JValue::Object(&key),
                JValue::Int(1),
            ],
        )?
        .i()?;
    let requested = env
        .call_method(activity, "getRequestedOrientation", "()I", &[])?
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

pub fn configuration_traits(
    env: &mut JNIEnv,
    configuration: &JObject,
) -> Result<(&'static str, f32)> {
    let ui_mode = env.get_field(configuration, "uiMode", "I")?.i()?;
    let font_scale = env.get_field(configuration, "fontScale", "F")?.f()?;

    let appearance = if ui_mode & UI_MODE_NIGHT_MASK == UI_MODE_NIGHT_YES {
        "dark"
    } else {
        "light"
    };

    Ok((appearance, font_scale))
}

fn activity_traits(env: &mut JNIEnv, activity: &JObject) -> Result<(&'static str, f32)> {
    let resources = env
        .call_method(
            activity,
            "getResources",
            "()Landroid/content/res/Resources;",
            &[],
        )?
        .l()?;
    let configuration = env
        .call_method(
            &resources,
            "getConfiguration",
            "()Landroid/content/res/Configuration;",
            &[],
        )?
        .l()?;

    configuration_traits(env, &configuration)
}

fn screen_of(env: &mut JNIEnv, activity: &JObject) -> Result<String> {
    let decor = decor_view(env, activity)?;
    let density = density(env, activity)?;
    let window_insets = env
        .call_method(
            &decor,
            "getRootWindowInsets",
            "()Landroid/view/WindowInsets;",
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

    let width = env.call_method(&decor, "getWidth", "()I", &[])?.i()?;
    let height = env.call_method(&decor, "getHeight", "()I", &[])?.i()?;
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

fn queue_screen_refresh(env: &mut JNIEnv, activity: GlobalRef) {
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

pub fn screen(env: &mut JNIEnv) -> Option<String> {
    let activity = java::attempt(env, |env| activities::main(env)).flatten()?;

    if java::attempt(env, java::is_main_thread)? {
        let screen = java::attempt(env, |env| screen_of(env, &activity))?;
        remember_screen(&screen);

        return Some(screen);
    }

    let activity = java::attempt(env, |env| env.new_global_ref(&activity))?;
    queue_screen_refresh(env, activity);

    last_screen()
}

const PIXEL_COPY_SUCCESS: i32 = 0;

fn request_copy(
    env: &mut JNIEnv,
    activity: &JObject,
    finished: std::sync::mpsc::Sender<bool>,
) -> Result<Option<jni::objects::GlobalRef>> {
    let window = env
        .call_method(activity, "getWindow", "()Landroid/view/Window;", &[])?
        .l()?;
    let decor = env
        .call_method(&window, "getDecorView", "()Landroid/view/View;", &[])?
        .l()?;
    let width = env.call_method(&decor, "getWidth", "()I", &[])?.i()?;
    let height = env.call_method(&decor, "getHeight", "()I", &[])?.i()?;

    if width <= 0 || height <= 0 {
        return Ok(None);
    }

    let config = env
        .get_static_field(
            "android/graphics/Bitmap$Config",
            "ARGB_8888",
            "Landroid/graphics/Bitmap$Config;",
        )?
        .l()?;
    let bitmap = env
        .call_static_method(
            "android/graphics/Bitmap",
            "createBitmap",
            "(IILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;",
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
            let result = env.call_method(&boxed, "intValue", "()I", &[])?.i()?;
            let _ = finished.send(result == PIXEL_COPY_SUCCESS);
            Ok(JObject::null())
        }),
    )?;
    let looper = env
        .call_static_method(
            "android/os/Looper",
            "getMainLooper",
            "()Landroid/os/Looper;",
            &[],
        )?
        .l()?;
    let handler = env.new_object(
        "android/os/Handler",
        "(Landroid/os/Looper;)V",
        &[JValue::Object(&looper)],
    )?;
    env.call_static_method(
        "android/view/PixelCopy",
        "request",
        "(Landroid/view/Window;Landroid/graphics/Bitmap;Landroid/view/PixelCopy$OnPixelCopyFinishedListener;Landroid/os/Handler;)V",
        &[
            JValue::Object(&window),
            JValue::Object(&bitmap),
            JValue::Object(&listener),
            JValue::Object(&handler),
        ],
    )?;

    Ok(Some(env.new_global_ref(&bitmap)?))
}

fn encode_png(env: &mut JNIEnv, bitmap: &JObject) -> Result<String> {
    let format = env
        .get_static_field(
            "android/graphics/Bitmap$CompressFormat",
            "PNG",
            "Landroid/graphics/Bitmap$CompressFormat;",
        )?
        .l()?;
    let output = env.new_object("java/io/ByteArrayOutputStream", "()V", &[])?;
    env.call_method(
        bitmap,
        "compress",
        "(Landroid/graphics/Bitmap$CompressFormat;ILjava/io/OutputStream;)Z",
        &[
            JValue::Object(&format),
            JValue::Int(100),
            JValue::Object(&output),
        ],
    )?;
    env.call_method(bitmap, "recycle", "()V", &[])?;
    let bytes = env.call_method(&output, "toByteArray", "()[B", &[])?.l()?;
    let bytes = env.convert_byte_array(jni::objects::JByteArray::from(bytes))?;

    Ok(astral_core::support::base64::encode_base64(&bytes))
}

pub fn capture(env: &mut JNIEnv) -> Option<String> {
    let activity = java::attempt(env, |env| activities::main(env)).flatten()?;
    let activity = java::attempt(env, |env| env.new_global_ref(&activity))?;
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
