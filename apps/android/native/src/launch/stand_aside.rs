use std::sync::atomic::{AtomicBool, Ordering};

use astral_core::app::stand_aside::{question, try_again};
use jni::Env;
use jni::errors::Result;
use jni::objects::JObject;

use crate::interface::dialogs::{ConfirmText, builder, button, set_text, show};
use crate::launch::{activities, languages};
use crate::runtime::java;

static ASKED: AtomicBool = AtomicBool::new(false);

fn close_discord(env: &mut Env, activity: &JObject) {
    let finished = env
        .call_method(
            activity,
            jni::jni_str!("finishAffinity"),
            jni::jni_sig!("()V"),
            &[],
        )
        .map(|_| ());
    java::log_failure(env, "close Discord's screens", finished);
    unsafe { libc::_exit(0) };
}

fn ask(env: &mut Env, activity: &JObject, state_directory: &str) -> Result<()> {
    let text = ConfirmText::of(&question(&languages(env)));
    let held = java::keep(env, activity)?;
    let state_directory = state_directory.to_owned();
    let builder = builder(env, activity)?;
    set_text(env, &builder, "setTitle", &text.title)?;
    set_text(env, &builder, "setMessage", &text.message)?;
    button(env, &builder, "setNegativeButton", &text.cancel, |_| {})?;
    button(
        env,
        &builder,
        "setPositiveButton",
        &text.confirm,
        move |env| {
            if try_again(&state_directory) {
                close_discord(env, held.as_obj());
            }
        },
    )?;
    show(env, &builder)
}

pub fn offer_astral(env: &mut Env, state_directory: String) -> Result<()> {
    let activity = env.find_class(jni::jni_str!("android/app/Activity"))?;
    let resume = java::declared_method(env, &activity, "onResume", &[])?;

    java::hook(env, &resume, move |env, chain| {
        let result = java::proceed(env, chain)?;
        let activity = java::this_object(env, chain)?;

        if activities::is_main_activity(env, &activity)? && !ASKED.swap(true, Ordering::Relaxed) {
            let asked = ask(env, &activity, &state_directory);
            java::log_failure(env, "ask whether to start astral again", asked);
        }

        Ok(result)
    })
}
