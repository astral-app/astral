use std::collections::HashMap;
use std::sync::Mutex;

use crate::runtime::java::GlobalRef;
use jni::Env;
use jni::errors::{Error, Result};
use jni::objects::{JClass, JObject, JObjectArray, JValue};
use jni::sys::jint;

use crate::runtime::reflection;

use super::values::text;
use super::{class_in, context};

static FRAMEWORK_CLASSES: Mutex<Option<HashMap<&'static str, GlobalRef>>> = Mutex::new(None);

pub fn framework_class<'local>(
    env: &mut Env<'local>,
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
            let found = env.find_class(super::name(name))?;
            let global = super::keep(env, found)?;
            FRAMEWORK_CLASSES
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get_or_insert_with(HashMap::new)
                .insert(name, global.clone());
            global
        }
    };

    Ok(super::typed::<JClass>(env.new_local_ref(global.as_obj())?))
}

pub struct StaticField<'local> {
    pub field: JObject<'local>,
    pub kind: JObject<'local>,
    pub name: String,
}

pub fn discord_class<'local>(
    env: &mut Env<'local>,
    name: &str,
    initialize: bool,
) -> Result<Option<JClass<'local>>> {
    let loader = env.new_local_ref(context()?.loader.as_obj())?;

    match class_in(env, &loader, name, initialize) {
        Ok(found) => Ok(Some(found)),
        Err(Error::JavaException) => {
            env.exception_clear();
            Ok(None)
        }
        Err(other) => Err(other),
    }
}

pub fn static_fields<'local>(
    env: &mut Env<'local>,
    class: &JClass,
) -> Result<Vec<StaticField<'local>>> {
    let fields = match env.call_method(
        class,
        jni::jni_str!("getDeclaredFields"),
        jni::jni_sig!("()[Ljava/lang/reflect/Field;"),
        &[],
    ) {
        Ok(fields) => super::typed::<JObjectArray>(fields.l()?),
        Err(Error::JavaException) => {
            env.exception_clear();
            return Ok(Vec::new());
        }
        Err(other) => return Err(other),
    };

    let mut found = Vec::new();

    for index in 0..fields.len(env)? {
        let field = fields.get_element(env, index)?;

        if !reflection::is_static(env, &field)? {
            continue;
        }

        let kind = reflection::field_type(env, &field)?.into();
        let name = reflection::member_name(env, &field)?;
        found.push(StaticField { field, kind, name });
    }

    Ok(found)
}

pub fn static_texts(env: &mut Env, field: &JObject) -> Result<Option<Vec<String>>> {
    env.call_method(
        field,
        jni::jni_str!("setAccessible"),
        jni::jni_sig!("(Z)V"),
        &[JValue::Bool(true)],
    )?;

    let value = match env.call_method(
        field,
        jni::jni_str!("get"),
        jni::jni_sig!("(Ljava/lang/Object;)Ljava/lang/Object;"),
        &[JValue::Object(&JObject::null())],
    ) {
        Ok(value) => value.l()?,
        Err(Error::JavaException) => {
            env.exception_clear();
            return Ok(None);
        }
        Err(other) => return Err(other),
    };

    if value.is_null() || !env.is_instance_of(&value, jni::jni_str!("[Ljava/lang/String;"))? {
        return Ok(None);
    }

    let array = super::typed::<JObjectArray>(value);
    let length = array.len(env)?;
    let mut texts = Vec::with_capacity(length);

    for index in 0..length {
        let element = array.get_element(env, index)?;
        texts.push(text(env, &element)?);
        env.delete_local_ref(element);
    }

    Ok(Some(texts))
}

pub fn sdk_level(env: &mut Env) -> Result<jint> {
    env.get_static_field(
        jni::jni_str!("android/os/Build$VERSION"),
        jni::jni_str!("SDK_INT"),
        jni::jni_sig!("I"),
    )?
    .i()
}

pub fn class_name(env: &mut Env, object: &JObject) -> Result<String> {
    let class = env.get_object_class(object)?;

    reflection::class_name(env, &class)
}
