use std::sync::Arc;

use astral_core::app::visibility::when_visible;
use astral_core::settings::pages::self_update;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

use super::notifications::{FLAG_MUTABLE, FLAG_UPDATE_CURRENT, RECEIVER_NOT_EXPORTED};
use super::{content, intents};
use crate::launch::activities;
use crate::runtime::bridge::log;
use crate::runtime::java;

const RECEIVER: &str = "app.astral.android.NativeBroadcastReceiver";
const FINISHED: &str = "app.astral.android.PART_INSTALL_FINISHED";
const EXTRA_STATUS: &str = "android.content.pm.extra.STATUS";
const EXTRA_STATUS_MESSAGE: &str = "android.content.pm.extra.STATUS_MESSAGE";
const EXTRA_INTENT: &str = "android.intent.extra.INTENT";
const STATUS_PENDING_USER_ACTION: i32 = -1;
const STATUS_SUCCESS: i32 = 0;
const MODE_INHERIT_EXISTING: i32 = 2;
const USER_ACTION_NOT_REQUIRED: i32 = 2;
const ANDROID_12: i32 = 31;
const SPLIT_FILE: &str = "astral.apk";
const MODE_NORMAL: i32 = 0;

pub fn silent(env: &mut Env) -> Result<bool> {
    Ok(java::sdk_level(env)? >= ANDROID_12)
}

pub fn install(env: &mut Env, path: &str) -> Result<bool> {
    let part = match std::fs::read(path) {
        Ok(part) => part,
        Err(error) => {
            log(&format!("Failed to read astral's update {path}: {error}"));
            return Ok(false);
        }
    };
    let context = content::application(env)?;
    let installer = package_installer(env, &context)?;
    let session = open_session(env, &context, &installer)?;
    let committed = write_part(env, &session, &part)
        .and_then(|()| result_sender(env, &context))
        .and_then(|sender| commit(env, &session, &sender));

    if committed.is_err() {
        java::attempt(env, |env| abandon(env, &session));
    }

    committed.map(|()| true)
}

fn package_installer<'local>(env: &mut Env<'local>, context: &JObject) -> Result<JObject<'local>> {
    let packages = env
        .call_method(
            context,
            jni::jni_str!("getPackageManager"),
            jni::jni_sig!("()Landroid/content/pm/PackageManager;"),
            &[],
        )?
        .l()?;

    env.call_method(
        &packages,
        jni::jni_str!("getPackageInstaller"),
        jni::jni_sig!("()Landroid/content/pm/PackageInstaller;"),
        &[],
    )?
    .l()
}

fn session_parameters<'local>(env: &mut Env<'local>, context: &JObject) -> Result<JObject<'local>> {
    let parameters = env.new_object(
        jni::jni_str!("android/content/pm/PackageInstaller$SessionParams"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(MODE_INHERIT_EXISTING)],
    )?;
    let package = intents::package_name(env, context)?;
    env.call_method(
        &parameters,
        jni::jni_str!("setAppPackageName"),
        jni::jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&package)],
    )?;

    if silent(env)? {
        env.call_method(
            &parameters,
            jni::jni_str!("setRequireUserAction"),
            jni::jni_sig!("(I)V"),
            &[JValue::Int(USER_ACTION_NOT_REQUIRED)],
        )?;
    }

    Ok(parameters)
}

fn open_session<'local>(
    env: &mut Env<'local>,
    context: &JObject,
    installer: &JObject,
) -> Result<JObject<'local>> {
    let parameters = session_parameters(env, context)?;
    let id = env
        .call_method(
            installer,
            jni::jni_str!("createSession"),
            jni::jni_sig!("(Landroid/content/pm/PackageInstaller$SessionParams;)I"),
            &[JValue::Object(&parameters)],
        )?
        .i()?;

    env.call_method(
        installer,
        jni::jni_str!("openSession"),
        jni::jni_sig!("(I)Landroid/content/pm/PackageInstaller$Session;"),
        &[JValue::Int(id)],
    )?
    .l()
}

fn write_part(env: &mut Env, session: &JObject, part: &[u8]) -> Result<()> {
    let name = env.new_string(SPLIT_FILE)?;
    let output = env
        .call_method(
            session,
            jni::jni_str!("openWrite"),
            jni::jni_sig!("(Ljava/lang/String;JJ)Ljava/io/OutputStream;"),
            &[
                JValue::Object(&name),
                JValue::Long(0),
                JValue::Long(i64::try_from(part.len()).unwrap_or(-1)),
            ],
        )?
        .l()?;
    let written = content::write_stream(env, &output, part).and_then(|()| {
        env.call_method(
            session,
            jni::jni_str!("fsync"),
            jni::jni_sig!("(Ljava/io/OutputStream;)V"),
            &[JValue::Object(&output)],
        )
        .map(|_| ())
    });
    content::close(env, &output);

    written
}

fn commit(env: &mut Env, session: &JObject, sender: &JObject) -> Result<()> {
    env.call_method(
        session,
        jni::jni_str!("commit"),
        jni::jni_sig!("(Landroid/content/IntentSender;)V"),
        &[JValue::Object(sender)],
    )?;

    Ok(())
}

fn abandon(env: &mut Env, session: &JObject) -> Result<()> {
    env.call_method(session, jni::jni_str!("abandon"), jni::jni_sig!("()V"), &[])?;

    Ok(())
}

fn result_sender<'local>(env: &mut Env<'local>, context: &JObject) -> Result<JObject<'local>> {
    listen(env, context)?;
    let intent = intents::new(env, FINISHED)?;
    let package = intents::package_name(env, context)?;
    intents::set_package(env, &intent, &package)?;
    let pending = env
        .call_static_method(
            jni::jni_str!("android/app/PendingIntent"),
            jni::jni_str!("getBroadcast"),
            jni::jni_sig!("(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;"),
            &[
                JValue::Object(context),
                JValue::Int(0),
                JValue::Object(&intent),
                JValue::Int(FLAG_UPDATE_CURRENT | FLAG_MUTABLE),
            ],
        )?
        .l()?;

    env.call_method(
        &pending,
        jni::jni_str!("getIntentSender"),
        jni::jni_sig!("()Landroid/content/IntentSender;"),
        &[],
    )?
    .l()
}

fn listen(env: &mut Env, context: &JObject) -> Result<()> {
    let receiver = java::shim(
        env,
        RECEIVER,
        Arc::new(|env, invocation| {
            let context = java::element(env, &invocation.arguments, 0)?;
            let intent = java::element(env, &invocation.arguments, 1)?;
            let finished = finished(env, &intent);
            java::log_failure(env, "follow astral's own update", finished);

            if !matches!(status(env, &intent), Ok(STATUS_PENDING_USER_ACTION)) {
                java::attempt(env, |env| {
                    stop_listening(env, &context, &invocation.proxy)
                });
            }

            Ok(JObject::null())
        }),
    )?;
    let action = env.new_string(FINISHED)?;
    let filter = env.new_object(
        jni::jni_str!("android/content/IntentFilter"),
        jni::jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&action)],
    )?;
    env.call_method(
        context,
        jni::jni_str!("registerReceiver"),
        jni::jni_sig!("(Landroid/content/BroadcastReceiver;Landroid/content/IntentFilter;I)Landroid/content/Intent;"),
        &[
            JValue::Object(&receiver),
            JValue::Object(&filter),
            JValue::Int(RECEIVER_NOT_EXPORTED),
        ],
    )?;

    Ok(())
}

fn stop_listening(env: &mut Env, context: &JObject, receiver: &JObject) -> Result<()> {
    env.call_method(
        context,
        jni::jni_str!("unregisterReceiver"),
        jni::jni_sig!("(Landroid/content/BroadcastReceiver;)V"),
        &[JValue::Object(receiver)],
    )?;

    Ok(())
}

fn status(env: &mut Env, intent: &JObject) -> Result<i32> {
    intents::int_extra(env, intent, EXTRA_STATUS)
}

fn finished(env: &mut Env, intent: &JObject) -> Result<()> {
    match status(env, intent)? {
        STATUS_PENDING_USER_ACTION => ask(env, intent),
        STATUS_SUCCESS => Ok(()),
        status => {
            let message = intents::text_extra(env, intent, EXTRA_STATUS_MESSAGE)?;
            log(&format!(
                "Android did not install astral's update: {status} {message}"
            ));
            self_update::refused();
            Ok(())
        }
    }
}

fn ask(env: &mut Env, intent: &JObject) -> Result<()> {
    let extra = env.new_string(EXTRA_INTENT)?;
    let question = env
        .call_method(
            intent,
            jni::jni_str!("getParcelableExtra"),
            jni::jni_sig!("(Ljava/lang/String;)Landroid/os/Parcelable;"),
            &[JValue::Object(&extra)],
        )?
        .l()?;

    if question.is_null() {
        self_update::refused();
        return Ok(());
    }

    let question = java::keep(env, question)?;
    let vm = env.get_java_vm()?;
    when_visible(move || {
        let asked = java::attached(&vm, |env| {
            let started = java::on_main(env, move |env| match activities::main(env)? {
                Some(activity) => intents::start(env, &activity, question.as_obj()),
                None => Ok(()),
            });
            java::log_failure(env, "ask to install astral's update", started);
        });

        if asked.is_err() {
            self_update::refused();
        }
    });

    Ok(())
}

/// Whether closing Discord now would interrupt neither a call nor something it opened, such as a photo picker.
pub fn can_close_unnoticed(env: &mut Env) -> Result<bool> {
    let context = content::application(env)?;

    Ok(!is_in_call(env, &context)? && shows_only_discord(env, &context)?)
}

fn is_in_call(env: &mut Env, context: &JObject) -> Result<bool> {
    let audio = intents::system_service(env, context, "audio")?;

    if audio.is_null() {
        return Ok(false);
    }

    let mode = env
        .call_method(&audio, jni::jni_str!("getMode"), jni::jni_sig!("()I"), &[])?
        .i()?;

    Ok(mode != MODE_NORMAL)
}

fn shows_only_discord(env: &mut Env, context: &JObject) -> Result<bool> {
    let activities = intents::system_service(env, context, "activity")?;
    let tasks = env
        .call_method(
            &activities,
            jni::jni_str!("getAppTasks"),
            jni::jni_sig!("()Ljava/util/List;"),
            &[],
        )?
        .l()?;
    let count = env
        .call_method(&tasks, jni::jni_str!("size"), jni::jni_sig!("()I"), &[])?
        .i()?;
    let own = intents::package_name(env, context)?;
    let own = java::text(env, &own)?;

    for index in 0..count {
        let task = env
            .call_method(
                &tasks,
                jni::jni_str!("get"),
                jni::jni_sig!("(I)Ljava/lang/Object;"),
                &[JValue::Int(index)],
            )?
            .l()?;

        if top_package(env, &task)?.is_some_and(|package| package != own) {
            return Ok(false);
        }
    }

    Ok(true)
}

fn top_package(env: &mut Env, task: &JObject) -> Result<Option<String>> {
    let info = env
        .call_method(
            task,
            jni::jni_str!("getTaskInfo"),
            jni::jni_sig!("()Landroid/app/ActivityManager$RecentTaskInfo;"),
            &[],
        )?
        .l()?;
    let top = env
        .get_field(
            &info,
            jni::jni_str!("topActivity"),
            jni::jni_sig!("Landroid/content/ComponentName;"),
        )?
        .l()?;

    if top.is_null() {
        return Ok(None);
    }

    let package = env
        .call_method(
            &top,
            jni::jni_str!("getPackageName"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;

    java::text(env, &package).map(Some)
}

pub fn on_metered_network(env: &mut Env) -> Result<bool> {
    let context = content::application(env)?;
    let connectivity = intents::system_service(env, &context, "connectivity")?;

    if connectivity.is_null() {
        return Ok(true);
    }

    env.call_method(
        &connectivity,
        jni::jni_str!("isActiveNetworkMetered"),
        jni::jni_sig!("()Z"),
        &[],
    )?
    .z()
}
