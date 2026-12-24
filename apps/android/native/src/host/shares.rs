use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

use astral_core::app::shares::{MAX_FILE_BYTES, MAX_FILES, Share, SharedFile};
use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

use crate::host::content;
use crate::interface::documents::{picked_name, picked_size};
use crate::runtime::java::{self, GlobalRef};

const ACTION_SEND: &str = "android.intent.action.SEND";
const ACTION_SEND_MULTIPLE: &str = "android.intent.action.SEND_MULTIPLE";
const ACTION_MAIN: &str = "android.intent.action.MAIN";
const EXTRA_TEXT: &str = "android.intent.extra.TEXT";
const EXTRA_SUBJECT: &str = "android.intent.extra.SUBJECT";
const EXTRA_STREAM: &str = "android.intent.extra.STREAM";
const READ_CHUNK: usize = 64 * 1024;
const READING_LIMIT: Duration = Duration::from_secs(2);
const UNKNOWN_NAME: &str = "file";
const UNKNOWN_KIND: &str = "application/octet-stream";

fn text_of(env: &mut Env, value: &JObject) -> Result<Option<String>> {
    if value.is_null() {
        return Ok(None);
    }

    Ok(Some(java::text(env, value)?))
}

fn string_extra(env: &mut Env, intent: &JObject, key: &str) -> Result<Option<String>> {
    let key = env.new_string(key)?;
    let value = env
        .call_method(
            intent,
            jni::jni_str!("getCharSequenceExtra"),
            jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/CharSequence;"),
            &[JValue::Object(&key)],
        )?
        .l()?;

    if value.is_null() {
        return Ok(None);
    }

    let value = env
        .call_method(
            &value,
            jni::jni_str!("toString"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;

    text_of(env, &value)
}

fn streams<'local>(
    env: &mut Env<'local>,
    intent: &JObject,
    multiple: bool,
) -> Result<Vec<JObject<'local>>> {
    let key = env.new_string(EXTRA_STREAM)?;

    if !multiple {
        let uri = env
            .call_method(
                intent,
                jni::jni_str!("getParcelableExtra"),
                jni::jni_sig!("(Ljava/lang/String;)Landroid/os/Parcelable;"),
                &[JValue::Object(&key)],
            )?
            .l()?;

        return Ok(if uri.is_null() { Vec::new() } else { vec![uri] });
    }

    let list = env
        .call_method(
            intent,
            jni::jni_str!("getParcelableArrayListExtra"),
            jni::jni_sig!("(Ljava/lang/String;)Ljava/util/ArrayList;"),
            &[JValue::Object(&key)],
        )?
        .l()?;

    if list.is_null() {
        return Ok(Vec::new());
    }

    let count = env
        .call_method(&list, jni::jni_str!("size"), jni::jni_sig!("()I"), &[])?
        .i()?;
    let mut uris = Vec::new();

    for index in 0..count.min(MAX_FILES as i32) {
        let uri = env
            .call_method(
                &list,
                jni::jni_str!("get"),
                jni::jni_sig!("(I)Ljava/lang/Object;"),
                &[JValue::Int(index)],
            )?
            .l()?;

        if !uri.is_null() {
            uris.push(uri);
        }
    }

    Ok(uris)
}

fn read_capped(env: &mut Env, stream: &JObject) -> Result<Option<Vec<u8>>> {
    let buffer = env.new_byte_array(READ_CHUNK)?;
    let mut bytes = Vec::new();

    while bytes.len() <= MAX_FILE_BYTES {
        let count = env
            .call_method(
                stream,
                jni::jni_str!("read"),
                jni::jni_sig!("([B)I"),
                &[JValue::Object(&buffer)],
            )?
            .i()?;

        if count < 0 {
            return Ok(Some(bytes));
        }

        let mut chunk = vec![0i8; usize::try_from(count).unwrap_or(0)];
        buffer.get_region(env, 0, &mut chunk)?;
        bytes.extend(chunk.into_iter().map(|byte| byte as u8));
    }

    Ok(None)
}

fn describe(env: &mut Env, resolver: &JObject, uri: &JObject) -> Result<SharedFile> {
    let name = picked_name(env, resolver, uri);
    let kind = env
        .call_method(
            resolver,
            jni::jni_str!("getType"),
            jni::jni_sig!("(Landroid/net/Uri;)Ljava/lang/String;"),
            &[JValue::Object(uri)],
        )?
        .l()?;

    Ok(SharedFile {
        name,
        kind: text_of(env, &kind)?.unwrap_or_else(|| UNKNOWN_KIND.to_owned()),
        bytes: None,
        size: picked_size(env, resolver, uri).unwrap_or(0),
    })
}

fn contents(env: &mut Env, resolver: &JObject, uri: &JObject) -> Result<Option<Vec<u8>>> {
    let stream = env
        .call_method(
            resolver,
            jni::jni_str!("openInputStream"),
            jni::jni_sig!("(Landroid/net/Uri;)Ljava/io/InputStream;"),
            &[JValue::Object(uri)],
        )?
        .l()?;

    if stream.is_null() {
        return Err(jni::errors::Error::NullPtr("shared file stream"));
    }

    let bytes = read_capped(env, &stream);
    content::close(env, &stream);

    bytes
}

fn send_file(
    env: &mut Env,
    resolver: &JObject,
    uri: &JObject,
    send: impl Fn(SharedFile) -> bool,
) -> Result<()> {
    let described = describe(env, resolver, uri)?;
    let fits = described.size <= MAX_FILE_BYTES as u64;

    if !send(described.clone()) || !fits {
        return Ok(());
    }

    let bytes = contents(env, resolver, uri)?;
    let size = bytes
        .as_ref()
        .map_or(MAX_FILE_BYTES + 1, |bytes| bytes.len()) as u64;
    send(SharedFile {
        bytes,
        size,
        ..described
    });

    Ok(())
}

fn send_files(
    env: &mut Env,
    resolver: &GlobalRef,
    uris: &[GlobalRef],
    files: &Sender<(usize, SharedFile)>,
) {
    for (index, uri) in uris.iter().enumerate() {
        let sent = send_file(env, resolver.as_obj(), uri.as_obj(), |file| {
            files.send((index, file)).is_ok()
        });
        java::log_failure(env, "read a shared file", sent);
    }
}

fn read_files(env: &mut Env, uris: Vec<JObject>) -> Result<Vec<SharedFile>> {
    if uris.is_empty() {
        return Ok(Vec::new());
    }

    let application = content::application(env)?;
    let resolver = content::resolver(env, &application)?;
    let resolver = java::keep(env, &resolver)?;
    let mut held = Vec::with_capacity(uris.len());

    for uri in &uris {
        held.push(java::keep(env, uri)?);
    }

    let mut files = vec![
        SharedFile {
            name: UNKNOWN_NAME.to_owned(),
            kind: UNKNOWN_KIND.to_owned(),
            bytes: None,
            size: 0,
        };
        held.len()
    ];
    let vm = env.get_java_vm()?;
    let (sender, receiver) = channel();
    std::thread::spawn(move || {
        let _ = java::attached(&vm, |env| send_files(env, &resolver, &held, &sender));
    });
    let deadline = Instant::now() + READING_LIMIT;

    while let Ok((index, file)) =
        receiver.recv_timeout(deadline.saturating_duration_since(Instant::now()))
    {
        files[index] = file;
    }

    Ok(files)
}

fn share_of(env: &mut Env, intent: &JObject, multiple: bool) -> Result<Share> {
    let text = string_extra(env, intent, EXTRA_TEXT)?;
    let subject = string_extra(env, intent, EXTRA_SUBJECT)?;
    let uris = streams(env, intent, multiple)?;

    Ok(Share {
        text,
        subject,
        files: read_files(env, uris)?,
    })
}

pub fn claim_share(env: &mut Env, activity: &JObject, intent: &JObject) -> Result<()> {
    if intent.is_null() {
        return Ok(());
    }

    let action = env
        .call_method(
            intent,
            jni::jni_str!("getAction"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    let action = text_of(env, &action)?.unwrap_or_default();
    let multiple = action == ACTION_SEND_MULTIPLE;

    if action != ACTION_SEND && !multiple || !astral_core::app::shares::wanted() {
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
            jni::jni_str!("removeExtra"),
            jni::jni_sig!("(Ljava/lang/String;)V"),
            &[JValue::Object(&key)],
        )?;
    }

    let main = env.new_string(ACTION_MAIN)?;
    env.call_method(
        intent,
        jni::jni_str!("setAction"),
        jni::jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::Object(&main)],
    )?;
    env.call_method(activity, jni::jni_str!("finish"), jni::jni_sig!("()V"), &[])?;

    Ok(())
}
