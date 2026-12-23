use std::sync::atomic::{AtomicU64, Ordering};

use astral_core::app;
use jni::Env;
use jni::errors::{Error, Result};
use jni::objects::JObject;

use crate::{launch::activities, launch::exit_diagnostics, runtime::java};

const HEALTHY_LAUNCH_DELAY_MS: i64 = 30_000;
const PREDICTIVE_BACK_LEVEL: i32 = 33;

static HEALTHY_GENERATION: AtomicU64 = AtomicU64::new(0);

fn disable_predictive_back(env: &mut Env) -> Result<()> {
    if java::sdk_level(env)? < PREDICTIVE_BACK_LEVEL {
        return Ok(());
    }

    let dispatcher = env.find_class(jni::jni_str!(
        "android/window/WindowOnBackInvokedDispatcher"
    ))?;
    let checks =
        java::declared_methods_named(env, &dispatcher, &["isOnBackInvokedCallbackEnabled"])?;

    if checks.is_empty() {
        return Err(Error::MethodNotFound {
            name: "isOnBackInvokedCallbackEnabled".into(),
            sig: "()Z".into(),
        });
    }

    for (_, check) in checks {
        java::hook(env, &check, |env, _| java::boxed_bool(env, false))?;
    }

    Ok(())
}

fn schedule_healthy_launch(env: &mut Env) -> Result<()> {
    let generation = HEALTHY_GENERATION.fetch_add(1, Ordering::Relaxed) + 1;

    java::on_main_after(env, HEALTHY_LAUNCH_DELAY_MS, move |env| {
        if HEALTHY_GENERATION.load(Ordering::Relaxed) == generation
            && activities::resumed(env)?.is_some()
        {
            app::mark_ready();
        }

        Ok(())
    })
}

pub fn main_resumed(env: &mut Env, activity: &JObject) -> Result<()> {
    let recorded = exit_diagnostics::record(env, activity);
    java::log_failure(env, "read Discord's exit history", recorded);
    app::mark_visible();

    schedule_healthy_launch(env)
}

pub fn main_paused() {
    HEALTHY_GENERATION.fetch_add(1, Ordering::Relaxed);
    app::mark_hidden();
}

fn hook_back_presses(env: &mut Env) -> Result<()> {
    let main = java::first_discord_class(env, activities::main_activity_names(), false)?;
    let mut current = JObject::from(main);

    while !current.is_null() {
        let class = crate::runtime::java::typed::<jni::objects::JClass>(current);

        for (_, method) in java::declared_methods_named(env, &class, &["onBackPressed"])? {
            let parameters = env
                .call_method(
                    &method,
                    jni::jni_str!("getParameterCount"),
                    jni::jni_sig!("()I"),
                    &[],
                )?
                .i()?;

            if parameters == 0 {
                java::hook(env, &method, |env, chain| {
                    if app::back() {
                        Ok(JObject::null())
                    } else {
                        java::proceed(env, chain)
                    }
                })?;
            }
        }

        current = env
            .call_method(
                &class,
                jni::jni_str!("getSuperclass"),
                jni::jni_sig!("()Ljava/lang/Class;"),
                &[],
            )?
            .l()?;
    }

    Ok(())
}

pub fn install(env: &mut Env) -> Result<()> {
    let disabled = disable_predictive_back(env);
    java::log_failure(env, "turn off predictive back", disabled);
    hook_back_presses(env)
}
