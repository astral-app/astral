use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use jni::Env;
use jni::errors::Result;
use jni::objects::JObject;

use super::fps_overlay::post;
use crate::launch::environment_facts;
use crate::runtime::java::{self, GlobalRef};

const USUAL_RATE: u32 = 60;

static RATE: AtomicU32 = AtomicU32::new(USUAL_RATE);
static CALLBACK: OnceLock<GlobalRef> = OnceLock::new();

fn frame(env: &mut Env) -> Result<()> {
    let budget = Duration::from_secs(1) / RATE.load(Ordering::Relaxed);

    if astral_core::diagnostics::frame_blame::scroll_frame(budget) {
        post_frame(env)?;
    }

    Ok(())
}

fn callback<'local>(env: &mut Env<'local>) -> Result<JObject<'local>> {
    if let Some(callback) = CALLBACK.get() {
        return env.new_local_ref(callback.as_obj());
    }

    let interface = env.find_class(jni::jni_str!("android/view/Choreographer$FrameCallback"))?;
    let callback = java::proxy(
        env,
        &interface,
        Arc::new(|env, _| {
            frame(env)?;
            Ok(JObject::null())
        }),
    )?;
    let _ = CALLBACK.set(java::keep(env, &callback)?);

    Ok(callback)
}

fn post_frame(env: &mut Env) -> Result<()> {
    let callback = callback(env)?;
    post(env, &callback)
}

/// Counts frames until no list moves any more.
pub fn count(env: &mut Env) -> Result<()> {
    let context = environment_facts::application(env)?;

    if let Ok(rate) = environment_facts::refresh_rate(env, &context)
        && let Ok(rate) = u32::try_from(rate)
        && rate > 0
    {
        RATE.store(rate, Ordering::Relaxed);
    }

    java::on_main(env, post_frame)
}
