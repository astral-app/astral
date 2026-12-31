use astral_core::app::touch_area::{self, Area, Finger, PREFIX, Phase};
use jni::Env;
use jni::errors::Result;
use jni::objects::{JIntArray, JObject, JValue};

use crate::runtime::java;

const DOWN: i32 = 0;
const UP: i32 = 1;
const MOVE: i32 = 2;
const CANCEL: i32 = 3;
const POINTER_DOWN: i32 = 5;
const POINTER_UP: i32 = 6;
const SURFACE: u64 = 0;

fn number(env: &mut Env, event: &JObject, name: &jni::strings::JNIStr) -> Result<i32> {
    env.call_method(event, name, jni::jni_sig!("()I"), &[])?.i()
}

fn coordinate(env: &mut Env, event: &JObject, name: &jni::strings::JNIStr) -> Result<f32> {
    env.call_method(event, name, jni::jni_sig!("()F"), &[])?.f()
}

fn coordinate_of(
    env: &mut Env,
    event: &JObject,
    name: &jni::strings::JNIStr,
    pointer: i32,
) -> Result<f32> {
    env.call_method(event, name, jni::jni_sig!("(I)F"), &[JValue::Int(pointer)])?
        .f()
}

fn phase_of(action: i32, is_the_pointer: bool) -> Phase {
    match action {
        DOWN => Phase::Down,
        UP | CANCEL => Phase::Up,
        POINTER_DOWN if is_the_pointer => Phase::Down,
        POINTER_UP if is_the_pointer => Phase::Up,
        _ => Phase::Move,
    }
}

pub fn density(env: &mut Env, activity: &JObject) -> Result<f64> {
    let resources = env
        .call_method(
            activity,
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

    Ok(f64::from(
        env.get_field(&metrics, jni::jni_str!("density"), jni::jni_sig!("F"))?
            .f()?,
    ))
}

fn fingers(env: &mut Env, event: &JObject, action: i32, density: f64) -> Result<Vec<Finger>> {
    let index = number(env, event, jni::jni_str!("getActionIndex"))?;
    let count = number(env, event, jni::jni_str!("getPointerCount"))?;
    let left = coordinate(env, event, jni::jni_str!("getRawX"))?
        - coordinate(env, event, jni::jni_str!("getX"))?;
    let top = coordinate(env, event, jni::jni_str!("getRawY"))?
        - coordinate(env, event, jni::jni_str!("getY"))?;

    (0..count)
        .map(|pointer| {
            let id = env
                .call_method(
                    event,
                    jni::jni_str!("getPointerId"),
                    jni::jni_sig!("(I)I"),
                    &[JValue::Int(pointer)],
                )?
                .i()?;
            let x = left + coordinate_of(env, event, jni::jni_str!("getX"), pointer)?;
            let y = top + coordinate_of(env, event, jni::jni_str!("getY"), pointer)?;

            Ok(Finger {
                id: u64::from(id.unsigned_abs()),
                phase: phase_of(action, pointer == index),
                x: f64::from(x) / density,
                y: f64::from(y) / density,
            })
        })
        .collect()
}

/// Reads the place of a view on the screen when its identifier says that it asks for touches.
pub fn area(env: &mut Env, view: &JObject, identifier: &str, density: f64) -> Result<Option<Area>> {
    if !identifier.starts_with(PREFIX) {
        return Ok(None);
    }

    let corner: JIntArray = env.new_int_array(2)?;
    env.call_method(
        view,
        jni::jni_str!("getLocationOnScreen"),
        jni::jni_sig!("([I)V"),
        &[JValue::Object(&corner)],
    )?;
    let mut place = [0; 2];
    corner.get_region(env, 0, &mut place)?;
    let width = number(env, view, jni::jni_str!("getWidth"))?;
    let height = number(env, view, jni::jni_str!("getHeight"))?;

    Ok(Some(Area {
        identifier: identifier.to_owned(),
        x: f64::from(place[0]) / density,
        y: f64::from(place[1]) / density,
        width: f64::from(width) / density,
        height: f64::from(height) / density,
    }))
}

/// Whether the event belongs to an addon's touch area, which keeps it from Discord.
pub fn takes(
    env: &mut Env,
    activity: &JObject,
    event: &JObject,
    found: Option<Area>,
) -> Result<bool> {
    if event.is_null() || !touch_area::wanted() {
        return Ok(false);
    }

    let action = number(env, event, jni::jni_str!("getActionMasked"))?;

    if !matches!(
        action,
        DOWN | UP | MOVE | CANCEL | POINTER_DOWN | POINTER_UP
    ) {
        return Ok(false);
    }

    let density = density(env, activity)?;
    let fingers = fingers(env, event, action, density)?;

    Ok(touch_area::touched(SURFACE, &fingers, |_| found))
}
