use jni::Env;
use jni::errors::Result;
use jni::objects::JValue;

use crate::{launch::activities, runtime::java};

const FLAG_KEEP_SCREEN_ON: i32 = 128;
const FLAG_SECURE: i32 = 8192;
const RINGER_MODE_NORMAL: i32 = 2;
const ANTI_ALIAS_FLAG: i32 = 1;
const PERMILLE: f32 = 1000.0;

fn set_window_flag(env: &mut Env, flag: i32, on: bool) -> Result<bool> {
    let Some(activity) = activities::main(env)? else {
        return Ok(false);
    };

    let activity = java::keep(env, activity)?;
    java::on_main(env, move |env| {
        let window = env
            .call_method(
                activity.as_obj(),
                jni::jni_str!("getWindow"),
                jni::jni_sig!("()Landroid/view/Window;"),
                &[],
            )?
            .l()?;
        let change = if on { "addFlags" } else { "clearFlags" };
        env.call_method(
            &window,
            crate::runtime::java::name(change),
            jni::jni_sig!("(I)V"),
            &[JValue::Int(flag)],
        )?;
        Ok(())
    })?;

    Ok(true)
}

pub fn keep_awake(env: &mut Env, on: bool) -> Result<bool> {
    set_window_flag(env, FLAG_KEEP_SCREEN_ON, on)
}

pub fn privacy_screen(env: &mut Env, on: bool) -> Result<bool> {
    set_window_flag(env, FLAG_SECURE, on)
}

pub fn silent_mode(env: &mut Env) -> Result<bool> {
    let Some(activity) = activities::main(env)? else {
        return Ok(false);
    };

    let service = env.new_string("audio")?;
    let manager = env
        .call_method(
            &activity,
            jni::jni_str!("getSystemService"),
            jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
            &[JValue::Object(&service)],
        )?
        .l()?;

    if manager.is_null() {
        return Ok(false);
    }

    let mode = env
        .call_method(
            &manager,
            jni::jni_str!("getRingerMode"),
            jni::jni_sig!("()I"),
            &[],
        )?
        .i()?;

    Ok(mode != RINGER_MODE_NORMAL)
}

fn scaled_density(env: &mut Env) -> Result<f32> {
    let Some(activity) = activities::main(env)? else {
        return Ok(1.0);
    };

    let resources = env
        .call_method(
            &activity,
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

    env.get_field(&metrics, jni::jni_str!("scaledDensity"), jni::jni_sig!("F"))?
        .f()
}

pub fn measure_text(env: &mut Env, text: &str, size_permille: i64, weight: i64) -> Result<String> {
    let density = scaled_density(env)?;
    let paint = env.new_object(
        jni::jni_str!("android/graphics/Paint"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(ANTI_ALIAS_FLAG)],
    )?;
    env.call_method(
        &paint,
        jni::jni_str!("setTextSize"),
        jni::jni_sig!("(F)V"),
        &[JValue::Float(size_permille as f32 / PERMILLE * density)],
    )?;
    let default = env
        .get_static_field(
            jni::jni_str!("android/graphics/Typeface"),
            jni::jni_str!("DEFAULT"),
            jni::jni_sig!("Landroid/graphics/Typeface;"),
        )?
        .l()?;
    let weight = i32::try_from(weight.clamp(1, 1000)).unwrap_or(400);
    let typeface = env
        .call_static_method(
            jni::jni_str!("android/graphics/Typeface"),
            jni::jni_str!("create"),
            jni::jni_sig!("(Landroid/graphics/Typeface;IZ)Landroid/graphics/Typeface;"),
            &[
                JValue::Object(&default),
                JValue::Int(weight),
                JValue::Bool(false),
            ],
        )?
        .l()?;
    env.call_method(
        &paint,
        jni::jni_str!("setTypeface"),
        jni::jni_sig!("(Landroid/graphics/Typeface;)Landroid/graphics/Typeface;"),
        &[JValue::Object(&typeface)],
    )?;
    let text = env.new_string(text)?;
    let width = env
        .call_method(
            &paint,
            jni::jni_str!("measureText"),
            jni::jni_sig!("(Ljava/lang/String;)F"),
            &[JValue::Object(&text)],
        )?
        .f()?;

    Ok(format!("{:.2}", (width / density).ceil()))
}
