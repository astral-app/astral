use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, OnceLock};

use crate::runtime::java::GlobalRef;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

use crate::runtime::java::{self, WeakSlot};
use crate::{interface::screen_geometry, launch::activities};

const SAMPLE_NANOS: i64 = 500_000_000;
const NANOS_PER_SECOND: f64 = 1_000_000_000.0;
const WHITE: i32 = -1;
const COMPLEX_UNIT_SP: i32 = 2;
const COMPLEX_UNIT_DIP: i32 = 1;
const BOLD: i32 = 1;
const GRAVITY_CENTER: i32 = 17;
const GRAVITY_TOP_END: i32 = 48 | 8_388_613;
const WRAP_CONTENT: i32 = -2;
const BACKGROUND: i32 = 153 << 24;

static WANTED: AtomicBool = AtomicBool::new(false);
static LABEL: WeakSlot = WeakSlot::new();
static FRAMES: AtomicI64 = AtomicI64::new(0);
static SAMPLE_START: AtomicI64 = AtomicI64::new(0);
static FRAME_CALLBACK: OnceLock<GlobalRef> = OnceLock::new();

fn choreographer<'local>(env: &mut Env<'local>) -> Result<JObject<'local>> {
    env.call_static_method(
        jni::jni_str!("android/view/Choreographer"),
        jni::jni_str!("getInstance"),
        jni::jni_sig!("()Landroid/view/Choreographer;"),
        &[],
    )?
    .l()
}

fn count_frame(env: &mut Env, frame_time: i64) -> Result<()> {
    astral_core::diagnostics::frame_blame::tick();

    let Some(label) = LABEL.get(env)? else {
        return Ok(());
    };

    if SAMPLE_START.load(Ordering::Relaxed) == 0 {
        SAMPLE_START.store(frame_time, Ordering::Relaxed);
    }

    let frames = FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
    let elapsed = frame_time - SAMPLE_START.load(Ordering::Relaxed);

    if elapsed >= SAMPLE_NANOS {
        let text = env.new_string(format!(
            "{:.0} FPS",
            frames as f64 * NANOS_PER_SECOND / elapsed as f64
        ))?;
        env.call_method(
            &label,
            jni::jni_str!("setText"),
            jni::jni_sig!("(Ljava/lang/CharSequence;)V"),
            &[JValue::Object(&text)],
        )?;
        FRAMES.store(0, Ordering::Relaxed);
        SAMPLE_START.store(frame_time, Ordering::Relaxed);
    }

    post_frame(env)
}

fn frame_callback<'local>(env: &mut Env<'local>) -> Result<JObject<'local>> {
    if let Some(callback) = FRAME_CALLBACK.get() {
        return env.new_local_ref(callback.as_obj());
    }

    let interface = env.find_class(jni::jni_str!("android/view/Choreographer$FrameCallback"))?;
    let callback = java::proxy(
        env,
        &interface,
        Arc::new(|env, invocation| {
            let time = java::element(env, &invocation.arguments, 0)?;
            let time = env
                .call_method(&time, jni::jni_str!("longValue"), jni::jni_sig!("()J"), &[])?
                .j()?;
            count_frame(env, time)?;
            Ok(JObject::null())
        }),
    )?;
    let global = crate::runtime::java::keep(env, &callback)?;
    let _ = FRAME_CALLBACK.set(global);

    Ok(callback)
}

pub(super) fn post(env: &mut Env, callback: &JObject) -> Result<()> {
    let choreographer = choreographer(env)?;
    env.call_method(
        &choreographer,
        jni::jni_str!("postFrameCallback"),
        jni::jni_sig!("(Landroid/view/Choreographer$FrameCallback;)V"),
        &[JValue::Object(callback)],
    )?;

    Ok(())
}

fn post_frame(env: &mut Env) -> Result<()> {
    let callback = frame_callback(env)?;
    post(env, &callback)
}

fn dp(env: &mut Env, context: &JObject, value: f32) -> Result<i32> {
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
    let pixels = env
        .call_static_method(
            jni::jni_str!("android/util/TypedValue"),
            jni::jni_str!("applyDimension"),
            jni::jni_sig!("(IFLandroid/util/DisplayMetrics;)F"),
            &[
                JValue::Int(COMPLEX_UNIT_DIP),
                JValue::Float(value),
                JValue::Object(&metrics),
            ],
        )?
        .f()?;

    Ok(pixels as i32)
}

fn status_bar_height(env: &mut Env, activity: &JObject, decor: &JObject) -> Result<i32> {
    let insets = env
        .call_method(
            decor,
            jni::jni_str!("getRootWindowInsets"),
            jni::jni_sig!("()Landroid/view/WindowInsets;"),
            &[],
        )?
        .l()?;

    if insets.is_null() {
        return dp(env, activity, 24.0);
    }

    let bars = env
        .call_static_method(
            jni::jni_str!("android/view/WindowInsets$Type"),
            jni::jni_str!("statusBars"),
            jni::jni_sig!("()I"),
            &[],
        )?
        .i()?;
    let edges = env
        .call_method(
            &insets,
            jni::jni_str!("getInsets"),
            jni::jni_sig!("(I)Landroid/graphics/Insets;"),
            &[JValue::Int(bars)],
        )?
        .l()?;

    env.get_field(&edges, jni::jni_str!("top"), jni::jni_sig!("I"))?
        .i()
}

fn label<'local>(env: &mut Env<'local>, activity: &JObject) -> Result<JObject<'local>> {
    let view = env.new_object(
        jni::jni_str!("android/widget/TextView"),
        jni::jni_sig!("(Landroid/content/Context;)V"),
        &[JValue::Object(activity)],
    )?;
    let text = env.new_string("-- FPS")?;
    env.call_method(
        &view,
        jni::jni_str!("setText"),
        jni::jni_sig!("(Ljava/lang/CharSequence;)V"),
        &[JValue::Object(&text)],
    )?;
    env.call_method(
        &view,
        jni::jni_str!("setTextColor"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(WHITE)],
    )?;
    env.call_method(
        &view,
        jni::jni_str!("setTextSize"),
        jni::jni_sig!("(IF)V"),
        &[JValue::Int(COMPLEX_UNIT_SP), JValue::Float(12.0)],
    )?;
    let monospace = env
        .get_static_field(
            jni::jni_str!("android/graphics/Typeface"),
            jni::jni_str!("MONOSPACE"),
            jni::jni_sig!("Landroid/graphics/Typeface;"),
        )?
        .l()?;
    let typeface = env
        .call_static_method(
            jni::jni_str!("android/graphics/Typeface"),
            jni::jni_str!("create"),
            jni::jni_sig!("(Landroid/graphics/Typeface;I)Landroid/graphics/Typeface;"),
            &[JValue::Object(&monospace), JValue::Int(BOLD)],
        )?
        .l()?;
    env.call_method(
        &view,
        jni::jni_str!("setTypeface"),
        jni::jni_sig!("(Landroid/graphics/Typeface;)V"),
        &[JValue::Object(&typeface)],
    )?;
    env.call_method(
        &view,
        jni::jni_str!("setGravity"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(GRAVITY_CENTER)],
    )?;
    let (horizontal, vertical) = (dp(env, activity, 6.0)?, dp(env, activity, 2.0)?);
    env.call_method(
        &view,
        jni::jni_str!("setPadding"),
        jni::jni_sig!("(IIII)V"),
        &[
            JValue::Int(horizontal),
            JValue::Int(vertical),
            JValue::Int(horizontal),
            JValue::Int(vertical),
        ],
    )?;
    let background = env.new_object(
        jni::jni_str!("android/graphics/drawable/GradientDrawable"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    env.call_method(
        &background,
        jni::jni_str!("setColor"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(BACKGROUND)],
    )?;
    env.call_method(
        &background,
        jni::jni_str!("setCornerRadius"),
        jni::jni_sig!("(F)V"),
        &[JValue::Float(horizontal as f32)],
    )?;
    env.call_method(
        &view,
        jni::jni_str!("setBackground"),
        jni::jni_sig!("(Landroid/graphics/drawable/Drawable;)V"),
        &[JValue::Object(&background)],
    )?;
    env.call_method(
        &view,
        jni::jni_str!("setClickable"),
        jni::jni_sig!("(Z)V"),
        &[JValue::Bool(false)],
    )?;
    env.call_method(
        &view,
        jni::jni_str!("setFocusable"),
        jni::jni_sig!("(Z)V"),
        &[JValue::Bool(false)],
    )?;
    env.call_method(
        &view,
        jni::jni_str!("setElevation"),
        jni::jni_sig!("(F)V"),
        &[JValue::Float(f32::MAX)],
    )?;

    Ok(view)
}

fn detach(env: &mut Env) -> Result<()> {
    let choreographer = choreographer(env)?;
    let callback = frame_callback(env)?;
    env.call_method(
        &choreographer,
        jni::jni_str!("removeFrameCallback"),
        jni::jni_sig!("(Landroid/view/Choreographer$FrameCallback;)V"),
        &[JValue::Object(&callback)],
    )?;

    if let Some(view) = LABEL.get(env)? {
        let parent = env
            .call_method(
                &view,
                jni::jni_str!("getParent"),
                jni::jni_sig!("()Landroid/view/ViewParent;"),
                &[],
            )?
            .l()?;

        if !parent.is_null() {
            env.call_method(
                &parent,
                jni::jni_str!("removeView"),
                jni::jni_sig!("(Landroid/view/View;)V"),
                &[JValue::Object(&view)],
            )?;
        }
    }

    LABEL.set(env, None)
}

fn attach(env: &mut Env, activity: &JObject) -> Result<()> {
    if !WANTED.load(Ordering::Relaxed) {
        return Ok(());
    }

    let decor = screen_geometry::decor_view(env, activity)?;

    if let Some(existing) = LABEL.get(env)? {
        let parent = env
            .call_method(
                &existing,
                jni::jni_str!("getParent"),
                jni::jni_sig!("()Landroid/view/ViewParent;"),
                &[],
            )?
            .l()?;

        if env.is_same_object(&parent, &decor)? {
            return Ok(());
        }
    }

    detach(env)?;
    let view = label(env, activity)?;
    let params = env.new_object(
        jni::jni_str!("android/widget/FrameLayout$LayoutParams"),
        jni::jni_sig!("(III)V"),
        &[
            JValue::Int(WRAP_CONTENT),
            JValue::Int(WRAP_CONTENT),
            JValue::Int(GRAVITY_TOP_END),
        ],
    )?;
    let top = status_bar_height(env, activity, &decor)? + dp(env, activity, 4.0)?;
    env.set_field(
        &params,
        jni::jni_str!("topMargin"),
        jni::jni_sig!("I"),
        JValue::Int(top),
    )?;
    let right = dp(env, activity, 8.0)?;
    env.set_field(
        &params,
        jni::jni_str!("rightMargin"),
        jni::jni_sig!("I"),
        JValue::Int(right),
    )?;
    env.call_method(
        &decor,
        jni::jni_str!("addView"),
        jni::jni_sig!("(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V"),
        &[JValue::Object(&view), JValue::Object(&params)],
    )?;
    LABEL.set(env, Some(&view))?;
    FRAMES.store(0, Ordering::Relaxed);
    SAMPLE_START.store(0, Ordering::Relaxed);

    post_frame(env)
}

pub fn resumed(env: &mut Env, activity: &JObject) -> Result<()> {
    if !WANTED.load(Ordering::Relaxed) {
        return Ok(());
    }

    let activity = crate::runtime::java::keep(env, activity)?;

    java::on_main(env, move |env| attach(env, activity.as_obj()))
}

pub fn show(env: &mut Env, on: bool) -> Result<bool> {
    WANTED.store(on, Ordering::Relaxed);
    let activity = activities::main(env)?
        .map(|activity| crate::runtime::java::keep(env, activity))
        .transpose()?;
    java::on_main(env, move |env| match (on, activity) {
        (true, Some(activity)) => attach(env, activity.as_obj()),
        _ => detach(env),
    })?;

    Ok(true)
}
