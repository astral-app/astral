use astral_core::support::generated_images;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};
use serde_json::{Value, json};

use crate::host::{content, intents};
use crate::runtime::{bitmaps, java};

const PREFIX: &str = "astral:";
const ANDROID_8: i32 = 26;

fn text_list<'local>(env: &mut Env<'local>, values: &[String]) -> Result<JObject<'local>> {
    let list = env.new_object(
        jni::jni_str!("java/util/ArrayList"),
        jni::jni_sig!("()V"),
        &[],
    )?;

    for value in values {
        let value = env.new_string(value)?;
        env.call_method(
            &list,
            jni::jni_str!("add"),
            jni::jni_sig!("(Ljava/lang/Object;)Z"),
            &[JValue::Object(&value)],
        )?;
    }

    Ok(list)
}

fn ours<'local>(env: &mut Env<'local>, manager: &JObject) -> Result<Vec<String>> {
    let shortcuts = env
        .call_method(
            manager,
            jni::jni_str!("getDynamicShortcuts"),
            jni::jni_sig!("()Ljava/util/List;"),
            &[],
        )?
        .l()?;
    let size = env
        .call_method(&shortcuts, jni::jni_str!("size"), jni::jni_sig!("()I"), &[])?
        .i()?;
    let mut identifiers = Vec::new();

    for index in 0..size {
        let shortcut = env
            .call_method(
                &shortcuts,
                jni::jni_str!("get"),
                jni::jni_sig!("(I)Ljava/lang/Object;"),
                &[JValue::Int(index)],
            )?
            .l()?;
        let identifier = env
            .call_method(
                &shortcut,
                jni::jni_str!("getId"),
                jni::jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let identifier = crate::runtime::java::text(env, &identifier)?;

        if identifier.starts_with(PREFIX) {
            identifiers.push(identifier);
        }
    }

    Ok(identifiers)
}

fn shortcut<'local>(
    env: &mut Env<'local>,
    context: &JObject,
    package: &JObject,
    icon: &JObject,
    intent: &Value,
) -> Result<JObject<'local>> {
    let text = |name: &str| intent[name].as_str().unwrap_or_default().to_owned();
    let (title, subtitle) = (text("title"), text("subtitle"));
    let identifier = env.new_string(format!("{PREFIX}{}", text("key")))?;
    let view = intents::view(env, &text("url"))?;
    intents::set_package(env, &view, package)?;
    let builder = env.new_object(
        jni::jni_str!("android/content/pm/ShortcutInfo$Builder"),
        jni::jni_sig!("(Landroid/content/Context;Ljava/lang/String;)V"),
        &[JValue::Object(context), JValue::Object(&identifier)],
    )?;
    let short_label = env.new_string(&title)?;
    let long_label = env.new_string(if subtitle.is_empty() {
        &title
    } else {
        &subtitle
    })?;
    let builder_type = "Landroid/content/pm/ShortcutInfo$Builder;";
    env.call_method(
        &builder,
        jni::jni_str!("setShortLabel"),
        crate::runtime::java::signature(format!("(Ljava/lang/CharSequence;){builder_type}"))?
            .method_signature(),
        &[JValue::Object(&short_label)],
    )?;
    env.call_method(
        &builder,
        jni::jni_str!("setLongLabel"),
        crate::runtime::java::signature(format!("(Ljava/lang/CharSequence;){builder_type}"))?
            .method_signature(),
        &[JValue::Object(&long_label)],
    )?;
    env.call_method(
        &builder,
        jni::jni_str!("setIntent"),
        crate::runtime::java::signature(format!("(Landroid/content/Intent;){builder_type}"))?
            .method_signature(),
        &[JValue::Object(&view)],
    )?;

    if !icon.is_null() {
        env.call_method(
            &builder,
            jni::jni_str!("setIcon"),
            crate::runtime::java::signature(format!(
                "(Landroid/graphics/drawable/Icon;){builder_type}"
            ))?
            .method_signature(),
            &[JValue::Object(icon)],
        )?;
    }

    env.call_method(
        &builder,
        jni::jni_str!("build"),
        jni::jni_sig!("()Landroid/content/pm/ShortcutInfo;"),
        &[],
    )?
    .l()
}

fn app_icon<'local>(env: &mut Env<'local>, context: &JObject) -> Result<JObject<'local>> {
    let info = env
        .call_method(
            context,
            jni::jni_str!("getApplicationInfo"),
            jni::jni_sig!("()Landroid/content/pm/ApplicationInfo;"),
            &[],
        )?
        .l()?;
    let resource = env
        .get_field(&info, jni::jni_str!("icon"), jni::jni_sig!("I"))?
        .i()?;

    if resource == 0 {
        return Ok(JObject::null());
    }

    env.call_static_method(
        jni::jni_str!("android/graphics/drawable/Icon"),
        jni::jni_str!("createWithResource"),
        jni::jni_sig!("(Landroid/content/Context;I)Landroid/graphics/drawable/Icon;"),
        &[JValue::Object(context), JValue::Int(resource)],
    )?
    .l()
}

pub fn publish(env: &mut Env, listed: &str) -> Result<bool> {
    let Ok(Value::Array(listed)) = serde_json::from_str::<Value>(listed) else {
        return Ok(false);
    };

    let context = content::application(env)?;
    let manager = intents::system_service(env, &context, "shortcut")?;

    if manager.is_null() {
        return Ok(false);
    }

    let previous = ours(env, &manager)?;

    if !previous.is_empty() {
        let previous = text_list(env, &previous)?;
        env.call_method(
            &manager,
            jni::jni_str!("removeDynamicShortcuts"),
            jni::jni_sig!("(Ljava/util/List;)V"),
            &[JValue::Object(&previous)],
        )?;
    }

    if listed.is_empty() {
        return Ok(true);
    }

    let package = intents::package_name(env, &context)?;
    let icon = app_icon(env, &context)?;
    let shortcuts = env.new_object(
        jni::jni_str!("java/util/ArrayList"),
        jni::jni_sig!("()V"),
        &[],
    )?;

    for intent in &listed {
        let built = shortcut(env, &context, &package, &icon, intent)?;
        env.call_method(
            &shortcuts,
            jni::jni_str!("add"),
            jni::jni_sig!("(Ljava/lang/Object;)Z"),
            &[JValue::Object(&built)],
        )?;
    }

    env.call_method(
        &manager,
        jni::jni_str!("addDynamicShortcuts"),
        jni::jni_sig!("(Ljava/util/List;)Z"),
        &[JValue::Object(&shortcuts)],
    )?
    .z()
}

fn picture_icon<'local>(env: &mut Env<'local>, png: &[u8]) -> Result<Option<JObject<'local>>> {
    let Some(bitmap) = bitmaps::decode_png(env, png)? else {
        return Ok(None);
    };

    env.call_static_method(
        jni::jni_str!("android/graphics/drawable/Icon"),
        jni::jni_str!("createWithAdaptiveBitmap"),
        jni::jni_sig!("(Landroid/graphics/Bitmap;)Landroid/graphics/drawable/Icon;"),
        &[JValue::Object(&bitmap)],
    )?
    .l()
    .map(Some)
}

fn can_pin(env: &mut Env, manager: &JObject) -> Result<bool> {
    env.call_method(
        manager,
        jni::jni_str!("isRequestPinShortcutSupported"),
        jni::jni_sig!("()Z"),
        &[],
    )?
    .z()
}

pub fn pin(env: &mut Env, title: &str, url: &str, icon: &[u8]) -> Result<bool> {
    if java::sdk_level(env)? < ANDROID_8 {
        return Ok(false);
    }

    let context = content::application(env)?;
    let manager = intents::system_service(env, &context, "shortcut")?;

    if manager.is_null() || !can_pin(env, &manager)? {
        return Ok(false);
    }

    let Some(picture) = picture_icon(env, icon)? else {
        return Ok(false);
    };

    let package = intents::package_name(env, &context)?;
    let details = json!({
        "title": title,
        "key": format!("home.{}", generated_images::name_of(icon)),
        "url": url,
    });
    let built = shortcut(env, &context, &package, &picture, &details)?;
    env.call_method(
        &manager,
        jni::jni_str!("requestPinShortcut"),
        jni::jni_sig!("(Landroid/content/pm/ShortcutInfo;Landroid/content/IntentSender;)Z"),
        &[JValue::Object(&built), JValue::Object(&JObject::null())],
    )?
    .z()
}
