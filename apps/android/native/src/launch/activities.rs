use jni::Env;
use jni::errors::Result;
use jni::objects::JObject;

use crate::runtime::java::{self, WeakSlot};
use astral_core::app;

use crate::{
    host::host_events, interface::cutout_overlay, interface::fps_overlay,
    interface::navigation_back, interface::phone_clock, interface::power_saving,
    interface::reduced_motion, interface::shader_view,
};

const MAIN_ACTIVITIES: [&str; 2] = [
    "com.discord.nativeapp.MainActivity",
    "com.discord.main.MainActivity",
];

const UNSEEN_AFTER_MS: i64 = 10_000;

static RESUMED: WeakSlot = WeakSlot::new();
static MAIN: WeakSlot = WeakSlot::new();

pub fn main_activity_names() -> &'static [&'static str] {
    &MAIN_ACTIVITIES
}

pub fn is_main_activity(env: &mut Env, activity: &JObject) -> Result<bool> {
    if activity.is_null() {
        return Ok(false);
    }

    let name = java::class_name(env, activity)?;

    Ok(MAIN_ACTIVITIES.contains(&name.as_str()))
}

pub fn resumed<'local>(env: &mut Env<'local>) -> Result<Option<JObject<'local>>> {
    RESUMED.get(env)
}

pub fn main<'local>(env: &mut Env<'local>) -> Result<Option<JObject<'local>>> {
    MAIN.get(env)
}

pub fn usable_main<'local>(env: &mut Env<'local>) -> Result<Option<JObject<'local>>> {
    let Some(activity) = main(env)? else {
        return Ok(None);
    };

    let finishing = env
        .call_method(
            &activity,
            jni::jni_str!("isFinishing"),
            jni::jni_sig!("()Z"),
            &[],
        )?
        .z()?;
    let destroyed = env
        .call_method(
            &activity,
            jni::jni_str!("isDestroyed"),
            jni::jni_sig!("()Z"),
            &[],
        )?
        .z()?;

    Ok((!finishing && !destroyed).then_some(activity))
}

fn on_resume(env: &mut Env, activity: &JObject) -> Result<()> {
    RESUMED.set(env, Some(activity))?;
    let is_main = is_main_activity(env, activity)?;

    if is_main {
        MAIN.set(env, Some(activity))?;
    }

    let cutout = cutout_overlay::resumed(env, activity);
    java::log_failure(env, "follow a resumed activity for the cutout", cutout);

    if is_main {
        let healthy = navigation_back::main_resumed(env, activity);
        java::log_failure(env, "follow the resumed main activity", healthy);
        let events = host_events::attach(env, activity);
        java::log_failure(env, "watch host events", events);
        let clock = phone_clock::read(env, activity);
        java::log_failure(env, "read the phone's clock setting", clock);
        shader_view::install(env);
        let motion = reduced_motion::read(env, activity);
        java::log_failure(env, "read the phone's animation setting", motion);
        let power = power_saving::resumed(env);
        java::log_failure(env, "watch the phone's power and heat", power);
        app::emit_event("app.foreground");
        let fps = fps_overlay::resumed(env, activity);
        java::log_failure(env, "follow a resumed activity for the FPS overlay", fps);
    }

    Ok(())
}

fn on_pause(env: &mut Env, activity: &JObject) -> Result<()> {
    let was_resumed = RESUMED.holds(env, activity)?;

    if was_resumed {
        RESUMED.set(env, None)?;
    }

    let is_main = is_main_activity(env, activity)?;
    let cutout = cutout_overlay::paused(env, activity);
    java::log_failure(env, "follow a paused activity for the cutout", cutout);

    if is_main {
        navigation_back::main_paused();
        power_saving::paused();
        app::emit_event("app.inactive");
        app::emit_event("app.background");
    }

    Ok(())
}

pub fn note_background_launch(env: &mut Env) -> Result<()> {
    java::on_main_after(env, UNSEEN_AFTER_MS, |env| {
        if main(env)?.is_none() {
            app::opened_unseen();
        }

        Ok(())
    })
}

pub fn install(env: &mut Env) -> Result<()> {
    let activity = env.find_class(jni::jni_str!("android/app/Activity"))?;
    let resume = java::declared_method(env, &activity, "onResume", &[])?;
    java::hook(env, &resume, |env, chain| {
        let result = java::proceed(env, chain)?;
        let activity = java::this_object(env, chain)?;
        let followed = on_resume(env, &activity);
        java::log_failure(env, "follow a resumed activity", followed);
        Ok(result)
    })?;
    let pause = java::declared_method(env, &activity, "onPause", &[])?;

    java::hook(env, &pause, |env, chain| {
        let activity = java::this_object(env, chain)?;
        let followed = on_pause(env, &activity);
        java::log_failure(env, "follow a paused activity", followed);
        java::proceed(env, chain)
    })
}
