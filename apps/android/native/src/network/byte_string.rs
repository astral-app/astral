use std::sync::OnceLock;

use jni::JNIEnv;
use jni::errors::Result;
use jni::objects::{GlobalRef, JByteArray, JClass, JObject};

use crate::runtime::reflection;

struct Shape {
    to_bytes: String,
    constructor: GlobalRef,
}

fn bytes_getter(env: &mut JNIEnv, class: &JClass, bytes: &JClass) -> Result<String> {
    for method in reflection::declared_methods(env, class)? {
        if reflection::is_static(env, &method)? || reflection::is_abstract(env, &method)? {
            continue;
        }

        let parameters = reflection::parameter_types(env, &method)?;
        let returned = reflection::return_type(env, &method)?;

        if parameters.is_empty() && reflection::same(env, &returned, bytes)? {
            return reflection::member_name(env, &method);
        }
    }

    let name = reflection::class_name(env, class)?;

    Err(reflection::missing(&format!("{name} has no byte[] getter")))
}

static SHAPE: OnceLock<Shape> = OnceLock::new();

fn byte_array_constructor<'local>(
    env: &mut JNIEnv<'local>,
    class: &JClass,
    bytes: &JClass,
) -> Result<JObject<'local>> {
    let mut found = Vec::new();

    for constructor in reflection::declared_constructors(env, class)? {
        let parameters = reflection::parameter_types(env, &constructor)?;

        if parameters.len() == 1 && reflection::same(env, &parameters[0], bytes)? {
            found.push(constructor);
        }
    }

    if found.len() != 1 {
        let name = reflection::class_name(env, class)?;
        return Err(reflection::missing(&format!(
            "{name} has no single byte[] constructor"
        )));
    }

    Ok(found.remove(0))
}

pub fn learn(env: &mut JNIEnv, class: &JClass) -> Result<()> {
    if SHAPE.get().is_some() {
        return Ok(());
    }

    let bytes = env.find_class("[B")?;
    let to_bytes = bytes_getter(env, class, &bytes)?;
    let constructor = byte_array_constructor(env, class, &bytes)?;

    let shape = Shape {
        to_bytes,
        constructor: env.new_global_ref(constructor)?,
    };

    let _ = SHAPE.set(shape);

    Ok(())
}

pub fn bytes_of(env: &mut JNIEnv, value: &JObject) -> Result<Vec<u8>> {
    let shape = SHAPE
        .get()
        .ok_or_else(|| reflection::missing("the okio ByteString shape"))?;
    let data = env.call_method(value, &shape.to_bytes, "()[B", &[])?.l()?;

    env.convert_byte_array(JByteArray::from(data))
}

pub fn from_bytes<'local>(env: &mut JNIEnv<'local>, bytes: &[u8]) -> Result<JObject<'local>> {
    let shape = SHAPE
        .get()
        .ok_or_else(|| reflection::missing("the okio ByteString shape"))?;
    let array = env.byte_array_from_slice(bytes)?;

    reflection::construct(env, shape.constructor.as_obj(), &[&array])
}
