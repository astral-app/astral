use std::time::{SystemTime, UNIX_EPOCH};

use astral_core::app::notices::Dismissal;
use astral_core::app::scheduled_notifications::{Schedule, Scheduled};
use astral_core::app::state;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

use super::notifications::{FLAG_IMMUTABLE, FLAG_UPDATE_CURRENT, post, replied};
use crate::runtime::bridge::log;
use crate::{host::content, host::intents, runtime::java};

const RECEIVERS: [&str; 2] = [
    "com.discord.nativeapp.push.PushActionReceiver",
    "com.discord.notifications.actions.NotificationActions",
];

const EXTRA_ID: &str = "astral_scheduled_notification";
const IN_WINDOW: &str = "app.astral.android.NOTIFICATION_DUE";
const WHILE_IDLE: &str = "app.astral.android.NOTIFICATION_DUE_WHILE_IDLE";
const ACTIONS: [&str; 2] = [IN_WINDOW, WHILE_IDLE];
const ELAPSED_REALTIME_WAKEUP: i32 = 2;
const WINDOW_MS: i64 = 10 * 60 * 1000;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

fn stored() -> Option<Schedule> {
    state::app().map(|current| Schedule::in_directory(std::path::Path::new(&current.state)))
}

pub fn install(env: &mut Env) -> Result<()> {
    let context = env.find_class(jni::jni_str!("android/content/Context"))?;
    let intent = env.find_class(jni::jni_str!("android/content/Intent"))?;

    for name in RECEIVERS {
        let Some(receiver) = java::discord_class(env, name, false)? else {
            continue;
        };

        let hooked = java::declared_method(env, &receiver, "onReceive", &[&context, &intent])
            .and_then(|receive| {
                java::hook(env, &receive, |env, chain| {
                    let intent = java::argument(env, chain, 1)?;

                    if delivered(env, &intent)? {
                        return Ok(JObject::null());
                    }

                    let receiver = java::this_object(env, chain)?;
                    let context = java::argument(env, chain, 0)?;

                    if replied(env, &receiver, &context, &intent)? {
                        return Ok(JObject::null());
                    }

                    java::proceed(env, chain)
                })
            });
        java::log_failure(env, "receive scheduled notifications", hooked);
    }

    java::on_main(env, arm_stored)
}

fn delivered(env: &mut Env, intent: &JObject) -> Result<bool> {
    if intent.is_null() {
        return Ok(false);
    }

    let action = env
        .call_method(
            intent,
            jni::jni_str!("getAction"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;

    if action.is_null() || !ACTIONS.contains(&java::text(env, &action)?.as_str()) {
        return Ok(false);
    }

    let id = intents::int_extra(env, intent, EXTRA_ID)?;
    let shown = deliver(env, id);
    java::log_failure(env, "show a scheduled notification", shown);

    Ok(true)
}

fn deliver(env: &mut Env, id: i32) -> Result<()> {
    let Some(notification) = stored().and_then(|schedule| schedule.take(id)) else {
        return Ok(());
    };

    let disarmed = disarm(env, id);
    java::log_failure(env, "cancel a scheduled notification", disarmed);

    post(env, id, &notification.title, &notification.payload)
}

fn arm_stored(env: &mut Env) -> Result<()> {
    let Some(schedule) = stored() else {
        return Ok(());
    };

    for notification in schedule.all() {
        let armed = arm(env, &notification);
        java::log_failure(env, "arm a scheduled notification", armed);
    }

    Ok(())
}

pub(super) fn withdraw(env: &mut Env, dismissal: &Dismissal) -> Result<()> {
    let Some(schedule) = stored() else {
        return Ok(());
    };

    let withdrawn = schedule
        .all()
        .into_iter()
        .filter(|notification| notification.taken_by(dismissal));

    for notification in withdrawn {
        schedule.take(notification.id);
        disarm(env, notification.id)?;
    }

    Ok(())
}

pub fn schedule(
    env: &mut Env,
    id: i32,
    delay_ms: i64,
    title: String,
    payload: String,
) -> Result<()> {
    let notification = Scheduled {
        id,
        at_ms: now_ms() + delay_ms,
        title,
        payload,
        armed: true,
    };

    if stored().is_none_or(|schedule| !schedule.add(notification.clone())) {
        log("Failed to save a scheduled notification");
        return java::on_main_after(env, delay_ms, move |env| {
            post(
                env,
                notification.id,
                &notification.title,
                &notification.payload,
            )
        });
    }

    java::on_main(env, move |env| arm(env, &notification))
}

fn arm(env: &mut Env, notification: &Scheduled) -> Result<()> {
    let id = notification.id;
    let delay_ms = notification.delay_ms(now_ms());
    java::on_main_after(env, delay_ms, move |env| deliver(env, id))?;

    let context = content::application(env)?;
    let alarms = intents::system_service(env, &context, "alarm")?;

    let Some(receiver) = receiver(env)?.filter(|_| !alarms.is_null()) else {
        return Ok(());
    };

    let due = JValue::Long(elapsed_realtime(env)? + delay_ms);
    let in_window = alarm(env, &context, receiver, IN_WINDOW, id)?;
    env.call_method(
        &alarms,
        jni::jni_str!("setWindow"),
        jni::jni_sig!("(IJJLandroid/app/PendingIntent;)V"),
        &[
            JValue::Int(ELAPSED_REALTIME_WAKEUP),
            due,
            JValue::Long(WINDOW_MS),
            JValue::Object(&in_window),
        ],
    )?;
    let while_idle = alarm(env, &context, receiver, WHILE_IDLE, id)?;
    env.call_method(
        &alarms,
        jni::jni_str!("setAndAllowWhileIdle"),
        jni::jni_sig!("(IJLandroid/app/PendingIntent;)V"),
        &[
            JValue::Int(ELAPSED_REALTIME_WAKEUP),
            due,
            JValue::Object(&while_idle),
        ],
    )?;

    Ok(())
}

fn disarm(env: &mut Env, id: i32) -> Result<()> {
    let context = content::application(env)?;
    let alarms = intents::system_service(env, &context, "alarm")?;

    let Some(receiver) = receiver(env)?.filter(|_| !alarms.is_null()) else {
        return Ok(());
    };

    for action in ACTIONS {
        let pending = alarm(env, &context, receiver, action, id)?;
        env.call_method(
            &alarms,
            jni::jni_str!("cancel"),
            jni::jni_sig!("(Landroid/app/PendingIntent;)V"),
            &[JValue::Object(&pending)],
        )?;
    }

    Ok(())
}

pub(super) fn receiver(env: &mut Env) -> Result<Option<&'static str>> {
    for name in RECEIVERS {
        if java::discord_class(env, name, false)?.is_some() {
            return Ok(Some(name));
        }
    }

    Ok(None)
}

fn elapsed_realtime(env: &mut Env) -> Result<i64> {
    env.call_static_method(
        jni::jni_str!("android/os/SystemClock"),
        jni::jni_str!("elapsedRealtime"),
        jni::jni_sig!("()J"),
        &[],
    )?
    .j()
}

fn alarm<'local>(
    env: &mut Env<'local>,
    context: &JObject,
    receiver: &str,
    action: &str,
    id: i32,
) -> Result<JObject<'local>> {
    let intent = intents::new(env, action)?;
    let package = intents::package_name(env, context)?;
    intents::set_class(env, &intent, &package, receiver)?;
    intents::put_int(env, &intent, EXTRA_ID, id)?;

    env.call_static_method(
        jni::jni_str!("android/app/PendingIntent"),
        jni::jni_str!("getBroadcast"),
        jni::jni_sig!(
            "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;"
        ),
        &[
            JValue::Object(context),
            JValue::Int(id),
            JValue::Object(&intent),
            JValue::Int(FLAG_IMMUTABLE | FLAG_UPDATE_CURRENT),
        ],
    )?
    .l()
}
