use jni::Env;
use jni::errors::Result;
use jni::objects::{JByteArray, JObject, JObjectArray, JValue};

const READ_CHUNK: usize = 64 * 1024;
const MODE_PRIVATE: i32 = 0;

pub fn application<'local>(env: &mut Env<'local>) -> Result<JObject<'local>> {
    let started = env
        .call_static_method(
            jni::jni_str!("android/app/ActivityThread"),
            jni::jni_str!("currentApplication"),
            jni::jni_sig!("()Landroid/app/Application;"),
            &[],
        )?
        .l()?;

    if started.is_null() {
        package_context(env)
    } else {
        Ok(started)
    }
}

/// Discord's context while Android still creates its application, which is when addons start.
fn package_context<'local>(env: &mut Env<'local>) -> Result<JObject<'local>> {
    let package = env
        .call_static_method(
            jni::jni_str!("android/app/ActivityThread"),
            jni::jni_str!("currentPackageName"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    let thread = env
        .call_static_method(
            jni::jni_str!("android/app/ActivityThread"),
            jni::jni_str!("currentActivityThread"),
            jni::jni_sig!("()Landroid/app/ActivityThread;"),
            &[],
        )?
        .l()?;
    let system = env
        .call_method(
            &thread,
            jni::jni_str!("getSystemContext"),
            jni::jni_sig!("()Landroid/app/ContextImpl;"),
            &[],
        )?
        .l()?;

    env.call_method(
        &system,
        jni::jni_str!("createPackageContext"),
        jni::jni_sig!("(Ljava/lang/String;I)Landroid/content/Context;"),
        &[JValue::Object(&package), JValue::Int(0)],
    )?
    .l()
}

pub fn resolver<'local>(env: &mut Env<'local>, context: &JObject) -> Result<JObject<'local>> {
    env.call_method(
        context,
        jni::jni_str!("getContentResolver"),
        jni::jni_sig!("()Landroid/content/ContentResolver;"),
        &[],
    )?
    .l()
}

pub fn preferences<'local>(
    env: &mut Env<'local>,
    context: &JObject,
    name: &str,
) -> Result<JObject<'local>> {
    let name = env.new_string(name)?;

    env.call_method(
        context,
        jni::jni_str!("getSharedPreferences"),
        jni::jni_sig!("(Ljava/lang/String;I)Landroid/content/SharedPreferences;"),
        &[JValue::Object(&name), JValue::Int(MODE_PRIVATE)],
    )?
    .l()
}

pub fn preference(env: &mut Env, preferences: &JObject, key: &str) -> Result<Option<String>> {
    let key = env.new_string(key)?;
    let value = env
        .call_method(
            preferences,
            jni::jni_str!("getString"),
            jni::jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"),
            &[JValue::Object(&key), JValue::Object(&JObject::null())],
        )?
        .l()?;

    if value.is_null() {
        return Ok(None);
    }

    crate::runtime::java::text(env, &value).map(Some)
}

pub fn edit_preference(
    env: &mut Env,
    preferences: &JObject,
    key: &str,
    value: Option<&str>,
) -> Result<bool> {
    let editor = env
        .call_method(
            preferences,
            jni::jni_str!("edit"),
            jni::jni_sig!("()Landroid/content/SharedPreferences$Editor;"),
            &[],
        )?
        .l()?;
    let key = env.new_string(key)?;

    match value {
        Some(value) => {
            let value = env.new_string(value)?;
            env.call_method(
                &editor,
                jni::jni_str!("putString"),
                jni::jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Landroid/content/SharedPreferences$Editor;"),
                &[JValue::Object(&key), JValue::Object(&value)],
            )?;
        }
        None => {
            env.call_method(
                &editor,
                jni::jni_str!("remove"),
                jni::jni_sig!("(Ljava/lang/String;)Landroid/content/SharedPreferences$Editor;"),
                &[JValue::Object(&key)],
            )?;
        }
    }

    env.call_method(&editor, jni::jni_str!("commit"), jni::jni_sig!("()Z"), &[])?
        .z()
}

pub fn strings<'local>(env: &mut Env<'local>, values: &[&str]) -> Result<JObjectArray<'local>> {
    let length = i32::try_from(values.len()).unwrap_or(i32::MAX);
    let array = env.new_object_array(length, jni::jni_str!("java/lang/String"), JObject::null())?;

    for (index, value) in values.iter().enumerate() {
        let value = env.new_string(value)?;
        array.set_element(env, index, &value)?;
    }

    Ok(array)
}

pub struct Query<'a> {
    pub columns: &'a [&'a str],
    pub selection: Option<&'a str>,
    pub arguments: &'a [&'a str],
    pub order: Option<&'a str>,
}

pub fn query<'local>(
    env: &mut Env<'local>,
    resolver: &JObject,
    uri: &JObject,
    query: &Query,
) -> Result<JObject<'local>> {
    let columns = strings(env, query.columns)?;

    let selection: JObject = match query.selection {
        Some(selection) => env.new_string(selection)?.into(),
        None => JObject::null(),
    };

    let arguments: JObject = if query.arguments.is_empty() {
        JObject::null()
    } else {
        strings(env, query.arguments)?.into()
    };

    let order: JObject = match query.order {
        Some(order) => env.new_string(order)?.into(),
        None => JObject::null(),
    };

    env.call_method(
        resolver,
        jni::jni_str!("query"),
        jni::jni_sig!("(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;"),
        &[JValue::Object(uri), JValue::Object(&columns), JValue::Object(&selection), JValue::Object(&arguments), JValue::Object(&order)],
    )?
    .l()
}

pub fn cursor_text(env: &mut Env, cursor: &JObject, column: i32) -> Result<String> {
    let value = env
        .call_method(
            cursor,
            jni::jni_str!("getString"),
            jni::jni_sig!("(I)Ljava/lang/String;"),
            &[JValue::Int(column)],
        )?
        .l()?;

    crate::runtime::java::text(env, &value)
}

pub fn cursor_long(env: &mut Env, cursor: &JObject, column: i32) -> Result<Option<i64>> {
    if env
        .call_method(
            cursor,
            jni::jni_str!("isNull"),
            jni::jni_sig!("(I)Z"),
            &[JValue::Int(column)],
        )?
        .z()?
    {
        return Ok(None);
    }

    Ok(Some(
        env.call_method(
            cursor,
            jni::jni_str!("getLong"),
            jni::jni_sig!("(I)J"),
            &[JValue::Int(column)],
        )?
        .j()?,
    ))
}

pub fn close(env: &mut Env, closeable: &JObject) {
    if !closeable.is_null()
        && env
            .call_method(closeable, jni::jni_str!("close"), jni::jni_sig!("()V"), &[])
            .is_err()
    {
        env.exception_clear();
    }
}

pub fn parse_uri<'local>(env: &mut Env<'local>, text: &str) -> Result<JObject<'local>> {
    let text = env.new_string(text)?;

    env.call_static_method(
        jni::jni_str!("android/net/Uri"),
        jni::jni_str!("parse"),
        jni::jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
        &[JValue::Object(&text)],
    )?
    .l()
}

pub fn with_id<'local>(
    env: &mut Env<'local>,
    collection: &JObject,
    id: i64,
) -> Result<JObject<'local>> {
    env.call_static_method(
        jni::jni_str!("android/content/ContentUris"),
        jni::jni_str!("withAppendedId"),
        jni::jni_sig!("(Landroid/net/Uri;J)Landroid/net/Uri;"),
        &[JValue::Object(collection), JValue::Long(id)],
    )?
    .l()
}

pub fn read_stream(env: &mut Env, stream: &JObject) -> Result<Vec<u8>> {
    let buffer = env.new_byte_array(READ_CHUNK)?;
    let mut bytes = Vec::new();

    loop {
        let count = env
            .call_method(
                stream,
                jni::jni_str!("read"),
                jni::jni_sig!("([B)I"),
                &[JValue::Object(&buffer)],
            )?
            .i()?;

        if count < 0 {
            break;
        }

        let mut chunk = vec![0i8; usize::try_from(count).unwrap_or(0)];
        buffer.get_region(env, 0, &mut chunk)?;
        bytes.extend(chunk.into_iter().map(|byte| byte as u8));
    }

    Ok(bytes)
}

pub fn write_stream(env: &mut Env, stream: &JObject, bytes: &[u8]) -> Result<()> {
    let array: JByteArray = env.byte_array_from_slice(bytes)?;
    env.call_method(
        stream,
        jni::jni_str!("write"),
        jni::jni_sig!("([B)V"),
        &[JValue::Object(&array)],
    )?;

    Ok(())
}
