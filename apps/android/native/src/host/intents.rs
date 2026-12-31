use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

use crate::host::content;

pub const ACTION_VIEW: &str = "android.intent.action.VIEW";
pub const ACTION_SEND: &str = "android.intent.action.SEND";
pub const ACTION_INSERT: &str = "android.intent.action.INSERT";
pub const ACTION_EDIT: &str = "android.intent.action.EDIT";
pub const ACTION_OPEN_DOCUMENT: &str = "android.intent.action.OPEN_DOCUMENT";
pub const ACTION_CREATE_DOCUMENT: &str = "android.intent.action.CREATE_DOCUMENT";
pub const EXTRA_TITLE: &str = "android.intent.extra.TITLE";
pub const EXTRA_MIME_TYPES: &str = "android.intent.extra.MIME_TYPES";
const ANY_WEB_PAGE: &str = "http:";
const CATEGORY_BROWSABLE: &str = "android.intent.category.BROWSABLE";
const CATEGORY_OPENABLE: &str = "android.intent.category.OPENABLE";
const GRANT_READ_URI: i32 = 0x1;
const GRANT_WRITE_URI: i32 = 0x2;

pub fn new<'local>(env: &mut Env<'local>, action: &str) -> Result<JObject<'local>> {
    let action = env.new_string(action)?;

    env.new_object(
        jni::jni_str!("android/content/Intent"),
        jni::jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&action)],
    )
}

pub fn view<'local>(env: &mut Env<'local>, url: &str) -> Result<JObject<'local>> {
    let intent = new(env, ACTION_VIEW)?;
    let uri = content::parse_uri(env, url)?;
    env.call_method(
        &intent,
        jni::jni_str!("setData"),
        jni::jni_sig!("(Landroid/net/Uri;)Landroid/content/Intent;"),
        &[JValue::Object(&uri)],
    )?;

    Ok(intent)
}

/// An intent for `url` that only a browser takes, even when this app opens such links itself.
pub fn view_in_browser<'local>(env: &mut Env<'local>, url: &str) -> Result<JObject<'local>> {
    let intent = view(env, url)?;
    let browser = view(env, ANY_WEB_PAGE)?;
    let browsable = env.new_string(CATEGORY_BROWSABLE)?;
    env.call_method(
        &browser,
        jni::jni_str!("addCategory"),
        jni::jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::Object(&browsable)],
    )?;
    env.call_method(
        &intent,
        jni::jni_str!("setSelector"),
        jni::jni_sig!("(Landroid/content/Intent;)V"),
        &[JValue::Object(&browser)],
    )?;

    Ok(intent)
}

pub fn on_data<'local>(env: &mut Env<'local>, action: &str, url: &str) -> Result<JObject<'local>> {
    let action = env.new_string(action)?;
    let uri = content::parse_uri(env, url)?;

    env.new_object(
        jni::jni_str!("android/content/Intent"),
        jni::jni_sig!("(Ljava/lang/String;Landroid/net/Uri;)V"),
        &[JValue::Object(&action), JValue::Object(&uri)],
    )
}

pub fn put_long(env: &mut Env, intent: &JObject, key: &str, value: i64) -> Result<()> {
    let key = env.new_string(key)?;
    env.call_method(
        intent,
        jni::jni_str!("putExtra"),
        jni::jni_sig!("(Ljava/lang/String;J)Landroid/content/Intent;"),
        &[JValue::Object(&key), JValue::Long(value)],
    )?;

    Ok(())
}

pub fn set_package(env: &mut Env, intent: &JObject, package: &JObject) -> Result<()> {
    env.call_method(
        intent,
        jni::jni_str!("setPackage"),
        jni::jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::Object(package)],
    )?;

    Ok(())
}

pub fn set_class(env: &mut Env, intent: &JObject, package: &JObject, class: &str) -> Result<()> {
    let class = env.new_string(class)?;
    env.call_method(
        intent,
        jni::jni_str!("setClassName"),
        jni::jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::Object(package), JValue::Object(&class)],
    )?;
    Ok(())
}

pub fn put_text(env: &mut Env, intent: &JObject, key: &str, value: &str) -> Result<()> {
    let key = env.new_string(key)?;
    let value = env.new_string(value)?;
    env.call_method(
        intent,
        jni::jni_str!("putExtra"),
        jni::jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::Object(&key), JValue::Object(&value)],
    )?;

    Ok(())
}

pub fn put_int(env: &mut Env, intent: &JObject, key: &str, value: i32) -> Result<()> {
    let key = env.new_string(key)?;
    env.call_method(
        intent,
        jni::jni_str!("putExtra"),
        jni::jni_sig!("(Ljava/lang/String;I)Landroid/content/Intent;"),
        &[JValue::Object(&key), JValue::Int(value)],
    )?;

    Ok(())
}

pub fn text_extra(env: &mut Env, intent: &JObject, key: &str) -> Result<String> {
    let key = env.new_string(key)?;
    let value = env
        .call_method(
            intent,
            jni::jni_str!("getStringExtra"),
            jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
            &[JValue::Object(&key)],
        )?
        .l()?;

    if value.is_null() {
        return Ok(String::new());
    }

    crate::runtime::java::text(env, &value)
}

pub fn int_extra(env: &mut Env, intent: &JObject, key: &str) -> Result<i32> {
    let key = env.new_string(key)?;

    env.call_method(
        intent,
        jni::jni_str!("getIntExtra"),
        jni::jni_sig!("(Ljava/lang/String;I)I"),
        &[JValue::Object(&key), JValue::Int(0)],
    )?
    .i()
}

pub fn add_flags(env: &mut Env, intent: &JObject, flags: i32) -> Result<()> {
    env.call_method(
        intent,
        jni::jni_str!("addFlags"),
        jni::jni_sig!("(I)Landroid/content/Intent;"),
        &[JValue::Int(flags)],
    )?;

    Ok(())
}

pub fn grant_uri_access(env: &mut Env, intent: &JObject) -> Result<()> {
    add_flags(env, intent, GRANT_READ_URI | GRANT_WRITE_URI)
}

pub fn openable_document<'local>(
    env: &mut Env<'local>,
    action: &str,
    kind: &str,
) -> Result<JObject<'local>> {
    let intent = new(env, action)?;
    let category = env.new_string(CATEGORY_OPENABLE)?;
    env.call_method(
        &intent,
        jni::jni_str!("addCategory"),
        jni::jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::Object(&category)],
    )?;
    let kind = env.new_string(kind)?;
    env.call_method(
        &intent,
        jni::jni_str!("setType"),
        jni::jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::Object(&kind)],
    )?;

    Ok(intent)
}

pub fn put_texts(env: &mut Env, intent: &JObject, key: &str, values: &[&str]) -> Result<()> {
    let key = env.new_string(key)?;
    let values = content::strings(env, values)?;
    env.call_method(
        intent,
        jni::jni_str!("putExtra"),
        jni::jni_sig!("(Ljava/lang/String;[Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::Object(&key), JValue::Object(&values)],
    )?;

    Ok(())
}

pub fn data<'local>(env: &mut Env<'local>, intent: &JObject) -> Result<Option<JObject<'local>>> {
    if intent.is_null() {
        return Ok(None);
    }

    let uri = env
        .call_method(
            intent,
            jni::jni_str!("getData"),
            jni::jni_sig!("()Landroid/net/Uri;"),
            &[],
        )?
        .l()?;

    Ok((!uri.is_null()).then_some(uri))
}

pub fn start_for_result(
    env: &mut Env,
    activity: &JObject,
    intent: &JObject,
    request: i32,
) -> Result<()> {
    env.call_method(
        activity,
        jni::jni_str!("startActivityForResult"),
        jni::jni_sig!("(Landroid/content/Intent;I)V"),
        &[JValue::Object(intent), JValue::Int(request)],
    )?;

    Ok(())
}

pub fn chooser<'local>(env: &mut Env<'local>, intent: &JObject) -> Result<JObject<'local>> {
    env.call_static_method(
        jni::jni_str!("android/content/Intent"),
        jni::jni_str!("createChooser"),
        jni::jni_sig!("(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;"),
        &[JValue::Object(intent), JValue::Object(&JObject::null())],
    )?
    .l()
}

pub fn start(env: &mut Env, activity: &JObject, intent: &JObject) -> Result<()> {
    env.call_method(
        activity,
        jni::jni_str!("startActivity"),
        jni::jni_sig!("(Landroid/content/Intent;)V"),
        &[JValue::Object(intent)],
    )?;

    Ok(())
}

pub fn package_name<'local>(env: &mut Env<'local>, context: &JObject) -> Result<JObject<'local>> {
    env.call_method(
        context,
        jni::jni_str!("getPackageName"),
        jni::jni_sig!("()Ljava/lang/String;"),
        &[],
    )?
    .l()
}

pub fn system_service<'local>(
    env: &mut Env<'local>,
    context: &JObject,
    name: &str,
) -> Result<JObject<'local>> {
    let name = env.new_string(name)?;

    env.call_method(
        context,
        jni::jni_str!("getSystemService"),
        jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
        &[JValue::Object(&name)],
    )?
    .l()
}

pub fn content_values<'local>(
    env: &mut Env<'local>,
    entries: &[(&str, &str)],
) -> Result<JObject<'local>> {
    let values = env.new_object(
        jni::jni_str!("android/content/ContentValues"),
        jni::jni_sig!("()V"),
        &[],
    )?;

    for (key, value) in entries {
        let key = env.new_string(key)?;
        let value = env.new_string(value)?;
        env.call_method(
            &values,
            jni::jni_str!("put"),
            jni::jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
            &[JValue::Object(&key), JValue::Object(&value)],
        )?;
    }

    Ok(values)
}

pub fn insert_bytes<'local>(
    env: &mut Env<'local>,
    context: &JObject,
    collection: &JObject,
    entries: &[(&str, &str)],
    bytes: &[u8],
) -> Result<Option<JObject<'local>>> {
    let values = content_values(env, entries)?;
    let resolver = content::resolver(env, context)?;
    let uri = env
        .call_method(
            &resolver,
            jni::jni_str!("insert"),
            jni::jni_sig!("(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;"),
            &[JValue::Object(collection), JValue::Object(&values)],
        )?
        .l()?;

    if uri.is_null() {
        return Ok(None);
    }

    let stream = env
        .call_method(
            &resolver,
            jni::jni_str!("openOutputStream"),
            jni::jni_sig!("(Landroid/net/Uri;)Ljava/io/OutputStream;"),
            &[JValue::Object(&uri)],
        )?
        .l()?;

    if stream.is_null() {
        return Ok(None);
    }

    let written = content::write_stream(env, &stream, bytes);
    content::close(env, &stream);
    written?;

    Ok(Some(uri))
}

pub fn mime_for_extension(env: &mut Env, extension: &str) -> Result<Option<String>> {
    let map = env
        .call_static_method(
            jni::jni_str!("android/webkit/MimeTypeMap"),
            jni::jni_str!("getSingleton"),
            jni::jni_sig!("()Landroid/webkit/MimeTypeMap;"),
            &[],
        )?
        .l()?;
    let extension = env.new_string(extension)?;
    let mime = env
        .call_method(
            &map,
            jni::jni_str!("getMimeTypeFromExtension"),
            jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
            &[JValue::Object(&extension)],
        )?
        .l()?;

    if mime.is_null() {
        return Ok(None);
    }

    crate::runtime::java::text(env, &mime).map(Some)
}
