use std::sync::atomic::{AtomicU64, Ordering};

use astral_core::app;
use astral_core::wire::backdrop;
use jni::Env;
use jni::errors::Result;
use jni::objects::JObject;

use crate::host::content;
use crate::launch::environment_facts::service;
use crate::runtime::java;

const ANDROID_Q: i32 = 29;
const LIGHT: i32 = 1;
const CHECK_MS: i64 = 15_000;

static WATCH: AtomicU64 = AtomicU64::new(0);

fn is_saving(env: &mut Env, context: &JObject) -> Result<bool> {
    let power = service(env, context, "android/os/PowerManager")?;

    if power.is_null() {
        return Ok(false);
    }

    let low_power = env
        .call_method(
            &power,
            jni::jni_str!("isPowerSaveMode"),
            jni::jni_sig!("()Z"),
            &[],
        )?
        .z()?;

    if low_power || java::sdk_level(env)? < ANDROID_Q {
        return Ok(low_power);
    }

    let heat = env
        .call_method(
            &power,
            jni::jni_str!("getCurrentThermalStatus"),
            jni::jni_sig!("()I"),
            &[],
        )?
        .i()?;

    Ok(heat >= LIGHT)
}

fn check(env: &mut Env, watch: u64) -> Result<()> {
    if WATCH.load(Ordering::Acquire) != watch {
        return Ok(());
    }

    if backdrop::is_living() {
        let context = content::application(env)?;
        app::set_power_saving(is_saving(env, &context)?);
    }

    java::on_main_after(env, CHECK_MS, move |env| check(env, watch))
}

pub fn resumed(env: &mut Env) -> Result<()> {
    let watch = WATCH.fetch_add(1, Ordering::AcqRel) + 1;

    check(env, watch)
}

pub fn paused() {
    WATCH.fetch_add(1, Ordering::AcqRel);
}
