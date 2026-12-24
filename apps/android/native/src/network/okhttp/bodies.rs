use crate::runtime::java::GlobalRef;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JByteArray, JClass, JObject};

use crate::host::content;
use crate::phoenix::classes::{self, local};
use crate::runtime::{java, reflection};

use super::shape::{global, int_class};
use super::{BUFFER_CLASS, MAX_BODY_WRAPPERS, shape};

fn int_values(env: &mut Env, body: &JObject, fields: &[JObject]) -> Result<Vec<i32>> {
    let int = int_class(env)?;
    let mut numbers = Vec::new();

    for field in fields {
        let kind = reflection::field_type(env, field)?;

        if reflection::same(env, &kind, &int)? {
            numbers.push(reflection::get_int(env, field, body)?);
        }
    }

    Ok(numbers)
}

fn window(numbers: &[i32], length: usize) -> (usize, usize) {
    let [first, second] = numbers else {
        return (0, length);
    };

    let (low, high) = ((*first).min(*second), (*first).max(*second));

    let (Ok(low), Ok(high)) = (usize::try_from(low), usize::try_from(high)) else {
        return (0, length);
    };

    if low == 0 && low + high <= length {
        (low, high)
    } else {
        (0, length)
    }
}

struct HeldArray<'local> {
    array: JByteArray<'local>,
    offset: usize,
    count: usize,
}

fn held_array<'local>(
    env: &mut Env<'local>,
    body: &JObject,
    depth: usize,
) -> Result<Option<HeldArray<'local>>> {
    let class = reflection::class_of(env, body)?;
    let fields = reflection::instance_fields(env, &class)?;
    let bytes_class = env.find_class(jni::jni_str!("[B"))?;
    let mut held = None;

    for field in &fields {
        let kind = reflection::field_type(env, field)?;

        if reflection::same(env, &kind, &bytes_class)? {
            held = Some(reflection::get(env, field, body)?);
            break;
        }
    }

    let Some(array) = held.filter(|array| !array.is_null()) else {
        if depth >= MAX_BODY_WRAPPERS {
            return Ok(None);
        }

        for field in &fields {
            let kind = reflection::field_type(env, field)?;

            if reflection::is_abstract(env, &kind)?
                && !reflection::is_interface(env, &kind)?
                && reflection::is_instance(env, &kind, body)?
            {
                let inner = reflection::get(env, field, body)?;

                if inner.is_null() {
                    return Ok(None);
                }

                return held_array(env, &inner, depth + 1);
            }
        }

        return Ok(None);
    };

    let array = java::typed::<JByteArray>(array);
    let length = array.len(env)?;
    let (offset, count) = window(&int_values(env, body, &fields)?, length);

    Ok(Some(HeldArray {
        array,
        offset,
        count,
    }))
}

fn held_bytes(env: &mut Env, body: &JObject) -> Result<Option<Vec<u8>>> {
    let Some(held) = held_array(env, body, 0)? else {
        return Ok(None);
    };

    let bytes = env.convert_byte_array(&held.array)?;
    let end = (held.offset + held.count).min(bytes.len());

    Ok(Some(
        bytes.get(held.offset..end).unwrap_or_default().to_vec(),
    ))
}

/// Puts `bytes` in the array a body made from text of the same length sends from.
pub(super) fn fill_body(env: &mut Env, body: &JObject, bytes: &[u8]) -> Result<()> {
    let held = held_array(env, body, 0)?
        .filter(|held| held.count == bytes.len())
        .ok_or_else(|| reflection::missing("the bytes of Phoenix's request body"))?;
    let offset = i32::try_from(held.offset).unwrap_or_default();
    let signed: Vec<i8> = bytes.iter().map(|byte| byte.cast_signed()).collect();

    held.array.set_region(env, offset, &signed)
}

fn find_buffer_class(env: &mut Env) -> Result<GlobalRef> {
    let package = &classes::classes()?.okio_package;
    let channel = env.find_class(jni::jni_str!("java/nio/channels/ByteChannel"))?;

    for name in classes::obfuscated_names() {
        let Some(class) = java::discord_class(env, &format!("{package}.{name}"), false)? else {
            continue;
        };

        if reflection::is_interface(env, &class)? || !reflection::assignable(env, &channel, &class)?
        {
            continue;
        }

        for constructor in reflection::declared_constructors(env, &class)? {
            if reflection::parameter_types(env, &constructor)?.is_empty() {
                return global(env, &class);
            }
        }
    }

    Err(reflection::missing(&format!(
        "Phoenix's okio Buffer in {package}"
    )))
}

fn buffer_class<'local>(env: &mut Env<'local>) -> Result<JClass<'local>> {
    if let Some(found) = BUFFER_CLASS.get() {
        return local(env, found);
    }

    let found = find_buffer_class(env)?;

    local(env, BUFFER_CLASS.get_or_init(|| found))
}

fn written_body(env: &mut Env, body: &JObject) -> Result<Vec<u8>> {
    let shape = shape()?;
    let buffer_type = buffer_class(env)?;
    let buffer = env.new_object(&buffer_type, jni::jni_sig!("()V"), &[])?;
    let body_type = reflection::field_type(env, shape.request_body.as_obj())?;
    let void = reflection::primitive(env, "java/lang/Void")?;
    let mut writer = None;

    for method in reflection::declared_methods(env, &body_type)? {
        if !reflection::is_abstract(env, &method)? {
            continue;
        }

        let parameters = reflection::parameter_types(env, &method)?;
        let returned = reflection::return_type(env, &method)?;

        if parameters.len() == 1
            && reflection::same(env, &returned, &void)?
            && reflection::assignable(env, &parameters[0], &buffer_type)?
        {
            writer = Some(method);
            break;
        }
    }

    let writer = writer.ok_or_else(|| reflection::missing("Phoenix's request body writer"))?;
    reflection::invoke(env, &writer, body, &[&buffer])?;
    let input = env.find_class(jni::jni_str!("java/io/InputStream"))?;

    for method in reflection::public_methods(env, &buffer_type)? {
        let returned = reflection::return_type(env, &method)?;

        if reflection::parameter_types(env, &method)?.is_empty()
            && reflection::same(env, &returned, &input)?
        {
            let stream = reflection::invoke(env, &method, &buffer, &[])?;
            return content::read_stream(env, &stream);
        }
    }

    Err(reflection::missing("Phoenix's buffer input stream"))
}

pub(super) fn body_bytes(env: &mut Env, body: &JObject) -> Result<Vec<u8>> {
    if let Some(held) = held_bytes(env, body)? {
        return Ok(held);
    }

    written_body(env, body)
}

pub(super) fn body_text(env: &mut Env, body: &JObject) -> Result<String> {
    if body.is_null() {
        return Ok(String::new());
    }

    let class = reflection::class_of(env, body)?;
    let read = text_reader(env, class)?;
    let text = reflection::invoke(env, &read, body, &[])?;

    java::text(env, &text)
}

fn text_reader<'local>(env: &mut Env<'local>, class: JClass<'local>) -> Result<JObject<'local>> {
    let string = env.find_class(jni::jni_str!("java/lang/String"))?;
    let mut current = Some(class);

    while let Some(searched) = current {
        for method in reflection::declared_methods(env, &searched)? {
            if reflection::is_static(env, &method)?
                || !reflection::parameter_types(env, &method)?.is_empty()
                || reflection::to_text(env, &method)?.ends_with(".toString()")
            {
                continue;
            }

            let returned = reflection::return_type(env, &method)?;

            if reflection::same(env, &returned, &string)? {
                return Ok(method);
            }
        }

        current = reflection::superclass(env, &searched)?;
    }

    Err(reflection::missing("Phoenix's response body text reader"))
}
