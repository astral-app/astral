use astral_core::app;
use astral_core::lua::enums::Event;
use astral_core::lua::host::events::PushRewrite;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

use crate::runtime::java;

const ASTRAL_CHANNEL: &str = "astral";
const EXTRA_TITLE: &str = "android.title";
const EXTRA_TEXT: &str = "android.text";
const EXTRA_MESSAGES: &str = "android.messages";
const MESSAGE_TEXT: &str = "text";
const MESSAGE_CATEGORY: &str = "msg";

thread_local! {
    static REWRITING: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
}

pub fn install(env: &mut Env) -> Result<()> {
    let manager = env.find_class(jni::jni_str!("android/app/NotificationManager"))?;
    let string = env.find_class(jni::jni_str!("java/lang/String"))?;
    let int = crate::runtime::reflection::primitive(env, "java/lang/Integer")?;
    let notification = env.find_class(jni::jni_str!("android/app/Notification"))?;
    let tagged = java::declared_method(env, &manager, "notify", &[&string, &int, &notification])?;
    let untagged = java::declared_method(env, &manager, "notify", &[&int, &notification])?;

    java::hook(env, &tagged, |env, chain| intercept(env, chain, 2))?;
    java::hook(env, &untagged, |env, chain| intercept(env, chain, 1))
}

fn intercept<'local>(
    env: &mut Env<'local>,
    chain: &JObject<'local>,
    notification_index: i32,
) -> Result<JObject<'local>> {
    if REWRITING.get() {
        return java::proceed(env, chain);
    }

    let notification = java::argument(env, chain, notification_index)?;

    let kept = match rewrite(env, &notification) {
        Ok(kept) => kept,
        Err(error) => {
            java::log_failure(env, "rewrite a push notification", Err(error));
            true
        }
    };

    if !kept {
        return Ok(JObject::null());
    }

    REWRITING.set(true);
    let proceeded = java::proceed(env, chain);
    REWRITING.set(false);
    proceeded
}

fn rewrite(env: &mut Env, notification: &JObject) -> Result<bool> {
    if notification.is_null() || channel_of(env, notification)? == ASTRAL_CHANNEL {
        return Ok(true);
    }

    let extras = env
        .get_field(
            notification,
            jni::jni_str!("extras"),
            jni::jni_sig!("Landroid/os/Bundle;"),
        )?
        .l()?;

    if extras.is_null() {
        return Ok(true);
    }

    if is_message(env, notification, &extras)? {
        app::expected_listeners::listens(Event::NotificationPush);
    }

    let title = bundle_text(env, &extras, EXTRA_TITLE)?;
    let body = bundle_text(env, &extras, EXTRA_TEXT)?;

    match app::rewrite_push(&title, &body, "") {
        PushRewrite::Keep => Ok(true),
        PushRewrite::Drop => Ok(false),
        PushRewrite::Change { title, body } => {
            put_text(env, &extras, EXTRA_TITLE, &title)?;
            put_text(env, &extras, EXTRA_TEXT, &body)?;
            rewrite_last_message(env, &extras, &body)?;
            Ok(true)
        }
    }
}

fn is_message(env: &mut Env, notification: &JObject, extras: &JObject) -> Result<bool> {
    let category = env
        .get_field(
            notification,
            jni::jni_str!("category"),
            jni::jni_sig!("Ljava/lang/String;"),
        )?
        .l()?;

    if !category.is_null() && java::text(env, &category)? == MESSAGE_CATEGORY {
        return Ok(true);
    }

    let messages = env.new_string(EXTRA_MESSAGES)?;
    env.call_method(
        extras,
        jni::jni_str!("containsKey"),
        jni::jni_sig!("(Ljava/lang/String;)Z"),
        &[JValue::Object(&messages)],
    )?
    .z()
}

fn channel_of(env: &mut Env, notification: &JObject) -> Result<String> {
    let channel = env
        .call_method(
            notification,
            jni::jni_str!("getChannelId"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    java::text(env, &channel)
}

fn bundle_text(env: &mut Env, bundle: &JObject, key: &str) -> Result<String> {
    let key = env.new_string(key)?;
    let value = env
        .call_method(
            bundle,
            jni::jni_str!("getCharSequence"),
            jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/CharSequence;"),
            &[JValue::Object(&key)],
        )?
        .l()?;

    if value.is_null() {
        return Ok(String::new());
    }

    let text = env
        .call_method(
            &value,
            jni::jni_str!("toString"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    java::text(env, &text)
}

fn put_text(env: &mut Env, bundle: &JObject, key: &str, value: &str) -> Result<()> {
    let key = env.new_string(key)?;
    let value = env.new_string(value)?;
    env.call_method(
        bundle,
        jni::jni_str!("putCharSequence"),
        jni::jni_sig!("(Ljava/lang/String;Ljava/lang/CharSequence;)V"),
        &[JValue::Object(&key), JValue::Object(&value)],
    )?;
    Ok(())
}

fn rewrite_last_message(env: &mut Env, extras: &JObject, body: &str) -> Result<()> {
    let key = env.new_string(EXTRA_MESSAGES)?;
    let messages = env
        .call_method(
            extras,
            jni::jni_str!("getParcelableArray"),
            jni::jni_sig!("(Ljava/lang/String;)[Landroid/os/Parcelable;"),
            &[JValue::Object(&key)],
        )?
        .l()?;

    if messages.is_null() {
        return Ok(());
    }

    let messages = crate::runtime::java::typed::<jni::objects::JObjectArray>(messages);
    let count = messages.len(env)?;

    if count == 0 {
        return Ok(());
    }

    let last = messages.get_element(env, count - 1)?;

    if last.is_null() || !env.is_instance_of(&last, jni::jni_str!("android/os/Bundle"))? {
        return Ok(());
    }

    put_text(env, &last, MESSAGE_TEXT, body)
}
