use astral_core::app::shares::{MAX_FILE_BYTES, MAX_FILES, Share, SharedFile};
use jni::JNIEnv;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

use crate::host::content;
use crate::interface::documents::picked_name;
use crate::runtime::java;

const ACTION_SEND: &str = "android.intent.action.SEND";
const ACTION_SEND_MULTIPLE: &str = "android.intent.action.SEND_MULTIPLE";
const ACTION_MAIN: &str = "android.intent.action.MAIN";
const EXTRA_TEXT: &str = "android.intent.extra.TEXT";
const EXTRA_SUBJECT: &str = "android.intent.extra.SUBJECT";
const EXTRA_STREAM: &str = "android.intent.extra.STREAM";
const READ_CHUNK: i32 = 64 * 1024;

fn text_of(env: &mut JNIEnv, value: &JObject) -> Result<Option<String>> {
    if value.is_null() {
        return Ok(None);
    }

    Ok(Some(java::text(env, value)?))
}

fn string_extra(env: &mut JNIEnv, intent: &JObject, key: &str) -> Result<Option<String>> {
    let key = env.new_string(key)?;
    let value = env
        .call_method(
            intent,
            "getCharSequenceExtra",
            "(Ljava/lang/String;)Ljava/lang/CharSequence;",
            &[JValue::Object(&key)],
        )?
        .l()?;

    if value.is_null() {
        return Ok(None);
    }

    let value = env
        .call_method(&value, "toString", "()Ljava/lang/String;", &[])?
        .l()?;

    text_of(env, &value)
}

fn streams<'local>(
    env: &mut JNIEnv<'local>,
    intent: &JObject,
    multiple: bool,
) -> Result<Vec<JObject<'local>>> {
    let key = env.new_string(EXTRA_STREAM)?;

    if !multiple {
        let uri = env
            .call_method(
                intent,
                "getParcelableExtra",
                "(Ljava/lang/String;)Landroid/os/Parcelable;",
                &[JValue::Object(&key)],
            )?
            .l()?;

        return Ok(if uri.is_null() { Vec::new() } else { vec![uri] });
    }

    let list = env
        .call_method(
            intent,
            "getParcelableArrayListExtra",
            "(Ljava/lang/String;)Ljava/util/ArrayList;",
            &[JValue::Object(&key)],
        )?
        .l()?;

    if list.is_null() {
        return Ok(Vec::new());
    }

    let count = env.call_method(&list, "size", "()I", &[])?.i()?;
    let mut uris = Vec::new();

    for index in 0..count.min(MAX_FILES as i32) {
        let uri = env
            .call_method(&list, "get", "(I)Ljava/lang/Object;", &[JValue::Int(index)])?
            .l()?;

        if !uri.is_null() {
            uris.push(uri);
        }
    }

    Ok(uris)
}

fn read_capped(env: &mut JNIEnv, stream: &JObject) -> Result<(Option<Vec<u8>>, u64)> {
    let buffer = env.new_byte_array(READ_CHUNK)?;
    let mut bytes = Vec::new();
    let mut size = 0u64;

    loop {
        let count = env
            .call_method(stream, "read", "([B)I", &[JValue::Object(&buffer)])?
            .i()?;

        if count < 0 {
            break;
        }

        size += u64::try_from(count).unwrap_or(0);

        if bytes.len() <= MAX_FILE_BYTES {
            let mut chunk = vec![0i8; usize::try_from(count).unwrap_or(0)];
            env.get_byte_array_region(&buffer, 0, &mut chunk)?;
            bytes.extend(chunk.into_iter().map(|byte| byte as u8));
        }
    }

    Ok(((bytes.len() <= MAX_FILE_BYTES).then_some(bytes), size))
}

fn shared_file(env: &mut JNIEnv, resolver: &JObject, uri: &JObject) -> Result<SharedFile> {
    let name = picked_name(env, resolver, uri);
    let kind = env
        .call_method(
            resolver,
            "getType",
            "(Landroid/net/Uri;)Ljava/lang/String;",
            &[JValue::Object(uri)],
        )?
        .l()?;
    let kind = text_of(env, &kind)?.unwrap_or_else(|| "application/octet-stream".to_owned());
    let stream = env
        .call_method(
            resolver,
            "openInputStream",
            "(Landroid/net/Uri;)Ljava/io/InputStream;",
            &[JValue::Object(uri)],
        )?
        .l()?;

    if stream.is_null() {
        return Ok(SharedFile {
            name,
            kind,
            bytes: None,
            size: 0,
        });
    }

    let read = read_capped(env, &stream);
    content::close(env, &stream);
    let (bytes, size) = read?;

    Ok(SharedFile {
        name,
        kind,
        bytes,
        size,
    })
}

fn share_of(env: &mut JNIEnv, intent: &JObject, multiple: bool) -> Result<Share> {
    let text = string_extra(env, intent, EXTRA_TEXT)?;
    let subject = string_extra(env, intent, EXTRA_SUBJECT)?;
    let application = content::application(env)?;
    let resolver = content::resolver(env, &application)?;
    let mut files = Vec::new();

    for uri in streams(env, intent, multiple)? {
        if let Some(file) = java::attempt(env, |env| shared_file(env, &resolver, &uri)) {
            files.push(file);
        }
    }

    Ok(Share {
        text,
        subject,
        files,
    })
}

pub fn claim_share(env: &mut JNIEnv, activity: &JObject, intent: &JObject) -> Result<()> {
    if intent.is_null() {
        return Ok(());
    }

    let action = env
        .call_method(intent, "getAction", "()Ljava/lang/String;", &[])?
        .l()?;
    let action = text_of(env, &action)?.unwrap_or_default();
    let multiple = action == ACTION_SEND_MULTIPLE;

    if action != ACTION_SEND && !multiple {
        return Ok(());
    }

    let share = share_of(env, intent, multiple)?;

    if !astral_core::app::shares::receive(&share) {
        return Ok(());
    }

    for key in [EXTRA_TEXT, EXTRA_SUBJECT, EXTRA_STREAM] {
        let key = env.new_string(key)?;
        env.call_method(
            intent,
            "removeExtra",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&key)],
        )?;
    }

    let main = env.new_string(ACTION_MAIN)?;
    env.call_method(
        intent,
        "setAction",
        "(Ljava/lang/String;)Landroid/content/Intent;",
        &[JValue::Object(&main)],
    )?;
    env.call_method(activity, "finish", "()V", &[])?;

    Ok(())
}
