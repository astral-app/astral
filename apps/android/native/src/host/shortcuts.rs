use jni::JNIEnv;
use jni::errors::Result;
use jni::objects::{JObject, JValue};
use serde_json::Value;

use crate::host::{content, intents};

const PREFIX: &str = "astral:";

fn text_list<'local>(env: &mut JNIEnv<'local>, values: &[String]) -> Result<JObject<'local>> {
    let list = env.new_object("java/util/ArrayList", "()V", &[])?;

    for value in values {
        let value = env.new_string(value)?;
        env.call_method(
            &list,
            "add",
            "(Ljava/lang/Object;)Z",
            &[JValue::Object(&value)],
        )?;
    }

    Ok(list)
}

fn ours<'local>(env: &mut JNIEnv<'local>, manager: &JObject) -> Result<Vec<String>> {
    let shortcuts = env
        .call_method(manager, "getDynamicShortcuts", "()Ljava/util/List;", &[])?
        .l()?;
    let size = env.call_method(&shortcuts, "size", "()I", &[])?.i()?;
    let mut identifiers = Vec::new();

    for index in 0..size {
        let shortcut = env
            .call_method(
                &shortcuts,
                "get",
                "(I)Ljava/lang/Object;",
                &[JValue::Int(index)],
            )?
            .l()?;
        let identifier = env
            .call_method(&shortcut, "getId", "()Ljava/lang/String;", &[])?
            .l()?;
        let identifier: String = env.get_string(&identifier.into())?.into();

        if identifier.starts_with(PREFIX) {
            identifiers.push(identifier);
        }
    }

    Ok(identifiers)
}

fn shortcut<'local>(
    env: &mut JNIEnv<'local>,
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
        "android/content/pm/ShortcutInfo$Builder",
        "(Landroid/content/Context;Ljava/lang/String;)V",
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
        "setShortLabel",
        format!("(Ljava/lang/CharSequence;){builder_type}"),
        &[JValue::Object(&short_label)],
    )?;
    env.call_method(
        &builder,
        "setLongLabel",
        format!("(Ljava/lang/CharSequence;){builder_type}"),
        &[JValue::Object(&long_label)],
    )?;
    env.call_method(
        &builder,
        "setIntent",
        format!("(Landroid/content/Intent;){builder_type}"),
        &[JValue::Object(&view)],
    )?;

    if !icon.is_null() {
        env.call_method(
            &builder,
            "setIcon",
            format!("(Landroid/graphics/drawable/Icon;){builder_type}"),
            &[JValue::Object(icon)],
        )?;
    }

    env.call_method(
        &builder,
        "build",
        "()Landroid/content/pm/ShortcutInfo;",
        &[],
    )?
    .l()
}

fn app_icon<'local>(env: &mut JNIEnv<'local>, context: &JObject) -> Result<JObject<'local>> {
    let info = env
        .call_method(
            context,
            "getApplicationInfo",
            "()Landroid/content/pm/ApplicationInfo;",
            &[],
        )?
        .l()?;
    let resource = env.get_field(&info, "icon", "I")?.i()?;

    if resource == 0 {
        return Ok(JObject::null());
    }

    env.call_static_method(
        "android/graphics/drawable/Icon",
        "createWithResource",
        "(Landroid/content/Context;I)Landroid/graphics/drawable/Icon;",
        &[JValue::Object(context), JValue::Int(resource)],
    )?
    .l()
}

pub fn publish(env: &mut JNIEnv, listed: &str) -> Result<bool> {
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
            "removeDynamicShortcuts",
            "(Ljava/util/List;)V",
            &[JValue::Object(&previous)],
        )?;
    }

    if listed.is_empty() {
        return Ok(true);
    }

    let package = intents::package_name(env, &context)?;
    let icon = app_icon(env, &context)?;
    let shortcuts = env.new_object("java/util/ArrayList", "()V", &[])?;

    for intent in &listed {
        let built = shortcut(env, &context, &package, &icon, intent)?;
        env.call_method(
            &shortcuts,
            "add",
            "(Ljava/lang/Object;)Z",
            &[JValue::Object(&built)],
        )?;
    }

    env.call_method(
        &manager,
        "addDynamicShortcuts",
        "(Ljava/util/List;)Z",
        &[JValue::Object(&shortcuts)],
    )?
    .z()
}
