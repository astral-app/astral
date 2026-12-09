use std::collections::HashMap;
use std::sync::Mutex;

use jni::JNIEnv;
use jni::errors::{Error, Result};
use jni::objects::{GlobalRef, JClass, JObject, JObjectArray, JValue};
use jni::sys::jint;

use crate::runtime::reflection;

use super::values::text;
use super::{class_in, context};

static FRAMEWORK_CLASSES: Mutex<Option<HashMap<&'static str, GlobalRef>>> = Mutex::new(None);

pub fn framework_class<'local>(
    env: &mut JNIEnv<'local>,
    name: &'static str,
) -> Result<JClass<'local>> {
    let cached = FRAMEWORK_CLASSES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .and_then(|classes| classes.get(name).cloned());

    let global = match cached {
        Some(global) => global,
        None => {
            let found = env.find_class(name)?;
            let global = env.new_global_ref(found)?;
            FRAMEWORK_CLASSES
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get_or_insert_with(HashMap::new)
                .insert(name, global.clone());
            global
        }
    };

    Ok(JClass::from(env.new_local_ref(global.as_obj())?))
}

pub struct StaticField<'local> {
    pub field: JObject<'local>,
    pub kind: JObject<'local>,
    pub name: String,
}

pub fn discord_class<'local>(
    env: &mut JNIEnv<'local>,
    name: &str,
    initialize: bool,
) -> Result<Option<JClass<'local>>> {
    let loader = env.new_local_ref(context()?.loader.as_obj())?;

    match class_in(env, &loader, name, initialize) {
        Ok(found) => Ok(Some(found)),
        Err(Error::JavaException) => {
            env.exception_clear()?;
            Ok(None)
        }
        Err(other) => Err(other),
    }
}

pub fn static_fields<'local>(
    env: &mut JNIEnv<'local>,
    class: &JClass,
) -> Result<Vec<StaticField<'local>>> {
    let fields = match env.call_method(
        class,
        "getDeclaredFields",
        "()[Ljava/lang/reflect/Field;",
        &[],
    ) {
        Ok(fields) => JObjectArray::from(fields.l()?),
        Err(Error::JavaException) => {
            env.exception_clear()?;
            return Ok(Vec::new());
        }
        Err(other) => return Err(other),
    };

    let mut found = Vec::new();

    for index in 0..env.get_array_length(&fields)? {
        let field = env.get_object_array_element(&fields, index)?;

        if !reflection::is_static(env, &field)? {
            continue;
        }

        let kind = reflection::field_type(env, &field)?.into();
        let name = reflection::member_name(env, &field)?;
        found.push(StaticField { field, kind, name });
    }

    Ok(found)
}

pub fn static_texts(env: &mut JNIEnv, field: &JObject) -> Result<Option<Vec<String>>> {
    env.call_method(field, "setAccessible", "(Z)V", &[JValue::Bool(1)])?;

    let value = match env.call_method(
        field,
        "get",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        &[JValue::Object(&JObject::null())],
    ) {
        Ok(value) => value.l()?,
        Err(Error::JavaException) => {
            env.exception_clear()?;
            return Ok(None);
        }
        Err(other) => return Err(other),
    };

    if value.is_null() || !env.is_instance_of(&value, "[Ljava/lang/String;")? {
        return Ok(None);
    }

    let array = JObjectArray::from(value);
    let length = env.get_array_length(&array)?;
    let mut texts = Vec::with_capacity(usize::try_from(length).unwrap_or(0));

    for index in 0..length {
        let element = env.get_object_array_element(&array, index)?;
        texts.push(text(env, &element)?);
        env.delete_local_ref(element)?;
    }

    Ok(Some(texts))
}

pub fn sdk_level(env: &mut JNIEnv) -> Result<jint> {
    env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
        .i()
}

pub fn class_name(env: &mut JNIEnv, object: &JObject) -> Result<String> {
    let class = env.get_object_class(object)?;

    reflection::class_name(env, &class)
}
