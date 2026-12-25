use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use astral_core::app::held_replies;
use jni::errors::Result;
use jni::objects::{JObject, JValue};
use jni::{Env, JavaVM};
use serde_json::Value;

use crate::runtime::bridge::log;
use crate::runtime::java::GlobalRef;
use crate::{host::content, host::intents, host::scheduled_notifications, runtime::java};

const CHANNEL: &str = "astral";
const IMPORTANCE_DEFAULT: i32 = 3;
const FLAG_MUTABLE: i32 = 0x0200_0000;
pub(super) const FLAG_IMMUTABLE: i32 = 0x0400_0000;
pub(super) const FLAG_UPDATE_CURRENT: i32 = 0x0800_0000;
const RECEIVER_NOT_EXPORTED: i32 = 4;
const REPLY_ACTION: &str = "app.astral.android.NOTIFICATION_REPLY";
const REPLY_TEXT: &str = "astral_reply_text";
const EXTRA_ID: &str = "astral_notification";
const EXTRA_PLUGIN: &str = "astral_plugin";
const EXTRA_CHANNEL: &str = "astral_channel";
const EXTRA_MESSAGE: &str = "astral_message";
const DISCORD_SYMBOL: &str = "drawable/ic_notification_24dp";
const IDS_PER_SECOND: u128 = 10;
const LONGEST_BROADCAST: Duration = Duration::from_secs(8);

static NEXT_ID: LazyLock<AtomicI32> = LazyLock::new(|| AtomicI32::new(first_id()));
static RECEIVING: AtomicBool = AtomicBool::new(false);

fn first_id() -> i32 {
    let ids_so_far = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() * IDS_PER_SECOND / 1000);

    i32::try_from(ids_so_far % i32::MAX as u128).unwrap_or(0)
}

pub(super) fn next_id() -> i32 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

fn manager<'local>(env: &mut Env<'local>, context: &JObject) -> Result<JObject<'local>> {
    intents::system_service(env, context, "notification")
}

fn reply_text(env: &mut Env, intent: &JObject) -> Result<String> {
    let results = env
        .call_static_method(
            jni::jni_str!("android/app/RemoteInput"),
            jni::jni_str!("getResultsFromIntent"),
            jni::jni_sig!("(Landroid/content/Intent;)Landroid/os/Bundle;"),
            &[JValue::Object(intent)],
        )?
        .l()?;

    if results.is_null() {
        return Ok(String::new());
    }

    let key = env.new_string(REPLY_TEXT)?;
    let text = env
        .call_method(
            &results,
            jni::jni_str!("getCharSequence"),
            jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/CharSequence;"),
            &[JValue::Object(&key)],
        )?
        .l()?;

    if text.is_null() {
        return Ok(String::new());
    }

    let text = env
        .call_method(
            &text,
            jni::jni_str!("toString"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;

    java::text(env, &text)
}

fn held_broadcast(env: &mut Env, receiver: &JObject) -> Result<Option<(JavaVM, GlobalRef)>> {
    if receiver.is_null() {
        return Ok(None);
    }

    let pending = env
        .call_method(
            receiver,
            jni::jni_str!("goAsync"),
            jni::jni_sig!("()Landroid/content/BroadcastReceiver$PendingResult;"),
            &[],
        )?
        .l()?;

    if pending.is_null() {
        return Ok(None);
    }

    Ok(Some((env.get_java_vm()?, java::keep(env, &pending)?)))
}

fn finish_broadcast(vm: &JavaVM, pending: &GlobalRef) {
    let finished = java::attached(vm, |env| {
        let finished = env
            .call_method(
                pending.as_obj(),
                jni::jni_str!("finish"),
                jni::jni_sig!("()V"),
                &[],
            )
            .map(|_| ());
        java::log_failure(env, "finish a notification reply", finished);
    });

    if let Err(error) = finished {
        log(&format!("Failed to finish a notification reply: {error}"));
    }
}

fn action_of(env: &mut Env, intent: &JObject) -> Result<String> {
    let action = env
        .call_method(
            intent,
            jni::jni_str!("getAction"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;

    java::text(env, &action)
}

pub(super) fn replied(
    env: &mut Env,
    receiver: &JObject,
    context: &JObject,
    intent: &JObject,
) -> Result<bool> {
    if intent.is_null() || action_of(env, intent)? != REPLY_ACTION {
        return Ok(false);
    }

    let delivered = received(env, receiver, context, intent);
    java::log_failure(env, "deliver a notification reply", delivered);

    Ok(true)
}

fn received(env: &mut Env, receiver: &JObject, context: &JObject, intent: &JObject) -> Result<()> {
    let text = reply_text(env, intent)?;
    let id = intents::int_extra(env, intent, EXTRA_ID)?;
    let manager = manager(env, context)?;

    if !manager.is_null() {
        env.call_method(
            &manager,
            jni::jni_str!("cancel"),
            jni::jni_sig!("(I)V"),
            &[JValue::Int(id)],
        )?;
    }

    if text.trim().is_empty() {
        return Ok(());
    }

    let plugin = intents::text_extra(env, intent, EXTRA_PLUGIN)?;
    let channel = intents::text_extra(env, intent, EXTRA_CHANNEL)?;
    let message = intents::text_extra(env, intent, EXTRA_MESSAGE)?;
    let pending = held_broadcast(env, receiver)?;
    held_replies::receive(
        plugin,
        channel,
        message,
        text,
        LONGEST_BROADCAST,
        move || {
            if let Some((vm, pending)) = pending {
                finish_broadcast(&vm, &pending);
            }
        },
    );

    Ok(())
}

fn register_receiver(env: &mut Env, context: &JObject) -> Result<()> {
    if RECEIVING.swap(true, Ordering::SeqCst) {
        return Ok(());
    }

    let receiver = java::shim(
        env,
        "app.astral.android.NativeBroadcastReceiver",
        Arc::new(|env, invocation| {
            let context = java::element(env, &invocation.arguments, 0)?;
            let intent = java::element(env, &invocation.arguments, 1)?;
            let delivered = received(env, &JObject::null(), &context, &intent);
            java::log_failure(env, "deliver a notification reply", delivered);
            Ok(JObject::null())
        }),
    )?;
    let action = env.new_string(REPLY_ACTION)?;
    let filter = env.new_object(
        jni::jni_str!("android/content/IntentFilter"),
        jni::jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&action)],
    )?;
    let registered = env.call_method(
        context,
        jni::jni_str!("registerReceiver"),
        jni::jni_sig!("(Landroid/content/BroadcastReceiver;Landroid/content/IntentFilter;I)Landroid/content/Intent;"),
        &[
            JValue::Object(&receiver),
            JValue::Object(&filter),
            JValue::Int(RECEIVER_NOT_EXPORTED),
        ],
    );

    if registered.is_err() {
        RECEIVING.store(false, Ordering::SeqCst);
    }

    registered.map(|_| ())
}

fn char_sequence<'local>(env: &mut Env<'local>, text: &str) -> Result<JObject<'local>> {
    Ok(JObject::from(env.new_string(text)?))
}

fn builder_call(
    env: &mut Env,
    builder: &JObject,
    name: &str,
    argument_type: &str,
    value: JValue,
) -> Result<()> {
    let signature = format!("({argument_type})Landroid/app/Notification$Builder;");
    env.call_method(
        builder,
        crate::runtime::java::name(name),
        crate::runtime::java::signature(signature)?.method_signature(),
        &[value],
    )?;

    Ok(())
}

fn app_icon(env: &mut Env, context: &JObject) -> Result<i32> {
    let info = env
        .call_method(
            context,
            jni::jni_str!("getApplicationInfo"),
            jni::jni_sig!("()Landroid/content/pm/ApplicationInfo;"),
            &[],
        )?
        .l()?;

    env.get_field(&info, jni::jni_str!("icon"), jni::jni_sig!("I"))?
        .i()
}

fn discord_symbol(env: &mut Env, context: &JObject, app_icon: i32) -> Result<i32> {
    let resources = env
        .call_method(
            context,
            jni::jni_str!("getResources"),
            jni::jni_sig!("()Landroid/content/res/Resources;"),
            &[],
        )?
        .l()?;
    let package = env
        .call_method(
            &resources,
            jni::jni_str!("getResourcePackageName"),
            jni::jni_sig!("(I)Ljava/lang/String;"),
            &[JValue::Int(app_icon)],
        )?
        .l()?;
    let package = java::text(env, &package)?;
    let name = env.new_string(format!("{package}:{DISCORD_SYMBOL}"))?;
    let unset = env.new_string("")?;

    env.call_method(
        &resources,
        jni::jni_str!("getIdentifier"),
        jni::jni_sig!("(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)I"),
        &[
            JValue::Object(&name),
            JValue::Object(&unset),
            JValue::Object(&unset),
        ],
    )?
    .i()
}

fn small_icon(env: &mut Env, context: &JObject) -> Result<i32> {
    let app_icon = app_icon(env, context)?;
    let symbol = java::attempt(env, |env| discord_symbol(env, context, app_icon));

    Ok(symbol.filter(|symbol| *symbol != 0).unwrap_or(app_icon))
}

fn attach_reply(
    env: &mut Env,
    context: &JObject,
    builder: &JObject,
    id: i32,
    reply: &Value,
) -> Result<()> {
    let field = |name: &str| reply[name].as_str().unwrap_or_default().to_owned();
    let intent = intents::new(env, REPLY_ACTION)?;
    let package = intents::package_name(env, context)?;
    intents::set_package(env, &intent, &package)?;

    match scheduled_notifications::receiver(env)? {
        Some(receiver) => intents::set_class(env, &intent, &package, receiver)?,
        None => register_receiver(env, context)?,
    }

    intents::put_int(env, &intent, EXTRA_ID, id)?;
    intents::put_text(env, &intent, EXTRA_PLUGIN, &field("plugin"))?;
    intents::put_text(env, &intent, EXTRA_CHANNEL, &field("channel_id"))?;
    intents::put_text(env, &intent, EXTRA_MESSAGE, &field("message_id"))?;
    let pending = env
        .call_static_method(
            jni::jni_str!("android/app/PendingIntent"),
            jni::jni_str!("getBroadcast"),
            jni::jni_sig!(
                "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;"
            ),
            &[
                JValue::Object(context),
                JValue::Int(id),
                JValue::Object(&intent),
                JValue::Int(FLAG_MUTABLE | FLAG_UPDATE_CURRENT),
            ],
        )?
        .l()?;
    let key = env.new_string(REPLY_TEXT)?;
    let input = env.new_object(
        jni::jni_str!("android/app/RemoteInput$Builder"),
        jni::jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&key)],
    )?;
    let placeholder = field("placeholder");

    let label = if placeholder.is_empty() {
        JObject::null()
    } else {
        char_sequence(env, &placeholder)?
    };

    env.call_method(
        &input,
        jni::jni_str!("setLabel"),
        jni::jni_sig!("(Ljava/lang/CharSequence;)Landroid/app/RemoteInput$Builder;"),
        &[JValue::Object(&label)],
    )?;
    let input = env
        .call_method(
            &input,
            jni::jni_str!("build"),
            jni::jni_sig!("()Landroid/app/RemoteInput;"),
            &[],
        )?
        .l()?;
    let icon_id = small_icon(env, context)?;
    let icon = env
        .call_static_method(
            jni::jni_str!("android/graphics/drawable/Icon"),
            jni::jni_str!("createWithResource"),
            jni::jni_sig!("(Landroid/content/Context;I)Landroid/graphics/drawable/Icon;"),
            &[JValue::Object(context), JValue::Int(icon_id)],
        )?
        .l()?;
    let title = char_sequence(env, &field("title"))?;
    let action = env.new_object(
        jni::jni_str!("android/app/Notification$Action$Builder"),
        jni::jni_sig!(
            "(Landroid/graphics/drawable/Icon;Ljava/lang/CharSequence;Landroid/app/PendingIntent;)V"
        ),
        &[
            JValue::Object(&icon),
            JValue::Object(&title),
            JValue::Object(&pending),
        ],
    )?;
    env.call_method(
        &action,
        jni::jni_str!("addRemoteInput"),
        jni::jni_sig!("(Landroid/app/RemoteInput;)Landroid/app/Notification$Action$Builder;"),
        &[JValue::Object(&input)],
    )?;
    env.call_method(
        &action,
        jni::jni_str!("setAllowGeneratedReplies"),
        jni::jni_sig!("(Z)Landroid/app/Notification$Action$Builder;"),
        &[JValue::Bool(true)],
    )?;
    let action = env
        .call_method(
            &action,
            jni::jni_str!("build"),
            jni::jni_sig!("()Landroid/app/Notification$Action;"),
            &[],
        )?
        .l()?;

    builder_call(
        env,
        builder,
        "addAction",
        "Landroid/app/Notification$Action;",
        JValue::Object(&action),
    )
}

fn open_link(
    env: &mut Env,
    context: &JObject,
    builder: &JObject,
    id: i32,
    link: &str,
) -> Result<()> {
    let open = intents::view(env, link)?;
    let package = intents::package_name(env, context)?;
    intents::set_package(env, &open, &package)?;
    let pending = env
        .call_static_method(
            jni::jni_str!("android/app/PendingIntent"),
            jni::jni_str!("getActivity"),
            jni::jni_sig!(
                "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;"
            ),
            &[
                JValue::Object(context),
                JValue::Int(id),
                JValue::Object(&open),
                JValue::Int(FLAG_IMMUTABLE | FLAG_UPDATE_CURRENT),
            ],
        )?
        .l()?;

    builder_call(
        env,
        builder,
        "setContentIntent",
        "Landroid/app/PendingIntent;",
        JValue::Object(&pending),
    )
}

pub(super) fn post(env: &mut Env, id: i32, title: &str, payload: &str) -> Result<()> {
    let Ok(options) = serde_json::from_str::<Value>(payload) else {
        return Ok(());
    };

    let context = content::application(env)?;
    let manager = manager(env, &context)?;

    if manager.is_null() {
        return Ok(());
    }

    let channel_id = env.new_string(CHANNEL)?;
    let channel_name = char_sequence(env, CHANNEL)?;
    let channel = env.new_object(
        jni::jni_str!("android/app/NotificationChannel"),
        jni::jni_sig!("(Ljava/lang/String;Ljava/lang/CharSequence;I)V"),
        &[
            JValue::Object(&channel_id),
            JValue::Object(&channel_name),
            JValue::Int(IMPORTANCE_DEFAULT),
        ],
    )?;
    env.call_method(
        &manager,
        jni::jni_str!("createNotificationChannel"),
        jni::jni_sig!("(Landroid/app/NotificationChannel;)V"),
        &[JValue::Object(&channel)],
    )?;
    let body = options["body"].as_str().unwrap_or_default();
    let builder = env.new_object(
        jni::jni_str!("android/app/Notification$Builder"),
        jni::jni_sig!("(Landroid/content/Context;Ljava/lang/String;)V"),
        &[JValue::Object(&context), JValue::Object(&channel_id)],
    )?;
    let icon = small_icon(env, &context)?;
    builder_call(env, &builder, "setSmallIcon", "I", JValue::Int(icon))?;
    let title_text = char_sequence(env, title)?;
    builder_call(
        env,
        &builder,
        "setContentTitle",
        "Ljava/lang/CharSequence;",
        JValue::Object(&title_text),
    )?;
    let body_text = char_sequence(env, body)?;
    builder_call(
        env,
        &builder,
        "setContentText",
        "Ljava/lang/CharSequence;",
        JValue::Object(&body_text),
    )?;
    let style = env.new_object(
        jni::jni_str!("android/app/Notification$BigTextStyle"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    env.call_method(
        &style,
        jni::jni_str!("bigText"),
        jni::jni_sig!("(Ljava/lang/CharSequence;)Landroid/app/Notification$BigTextStyle;"),
        &[JValue::Object(&body_text)],
    )?;
    builder_call(
        env,
        &builder,
        "setStyle",
        "Landroid/app/Notification$Style;",
        JValue::Object(&style),
    )?;
    builder_call(env, &builder, "setAutoCancel", "Z", JValue::Bool(true))?;
    let link = options["link"].as_str().unwrap_or_default();

    if !link.is_empty() {
        open_link(env, &context, &builder, id, link)?;
    }

    if options["reply"].is_object() {
        attach_reply(env, &context, &builder, id, &options["reply"])?;
    }

    let notification = env
        .call_method(
            &builder,
            jni::jni_str!("build"),
            jni::jni_sig!("()Landroid/app/Notification;"),
            &[],
        )?
        .l()?;
    let posted = env.call_method(
        &manager,
        jni::jni_str!("notify"),
        jni::jni_sig!("(ILandroid/app/Notification;)V"),
        &[JValue::Int(id), JValue::Object(&notification)],
    );

    if let Err(error) = posted {
        let described = java::describe_failure(env, &error);
        log(&format!("Failed to post notification {title}: {described}"));
    }

    Ok(())
}

pub fn notify(env: &mut Env, delay_ms: i64, title: String, payload: String) -> Result<()> {
    if delay_ms > 0 {
        return scheduled_notifications::schedule(env, delay_ms, title, payload);
    }

    java::on_main(env, move |env| post(env, next_id(), &title, &payload))
}
