use jni::Env;
use jni::errors::{Error, Result};
use jni::objects::{JClass, JObject, JObjectArray, JValue};
use jni::sys::jint;

use super::values::{class_array, text};

pub fn declared_method<'local>(
    env: &mut Env<'local>,
    class: &JClass,
    name: &str,
    parameters: &[&JClass],
) -> Result<JObject<'local>> {
    let name = env.new_string(name)?;
    let parameters = class_array(env, parameters)?;

    env.call_method(
        class,
        jni::jni_str!("getDeclaredMethod"),
        jni::jni_sig!("(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;"),
        &[JValue::Object(&name), JValue::Object(&parameters)],
    )?
    .l()
}

pub fn declared_methods_named<'local>(
    env: &mut Env<'local>,
    class: &JClass,
    names: &[&str],
) -> Result<Vec<(String, JObject<'local>)>> {
    let methods = super::typed::<JObjectArray>(
        env.call_method(
            class,
            jni::jni_str!("getDeclaredMethods"),
            jni::jni_sig!("()[Ljava/lang/reflect/Method;"),
            &[],
        )?
        .l()?,
    );
    let mut matching = Vec::new();

    for index in 0..methods.len(env)? {
        let method = methods.get_element(env, index)?;
        let name = env
            .call_method(
                &method,
                jni::jni_str!("getName"),
                jni::jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let name = text(env, &name)?;

        if names.contains(&name.as_str()) {
            matching.push((name, method));
        }
    }

    Ok(matching)
}

pub fn element<'local>(
    env: &mut Env<'local>,
    array: &JObjectArray,
    index: jint,
) -> Result<JObject<'local>> {
    let index = usize::try_from(index).unwrap_or(usize::MAX);

    if array.is_null() || index >= array.len(env)? {
        return Ok(JObject::null());
    }

    array.get_element(env, index)
}

pub fn public_method<'local>(
    env: &mut Env<'local>,
    class: &JObject,
    name: &str,
) -> Result<JObject<'local>> {
    let methods = super::typed::<JObjectArray>(
        env.call_method(
            class,
            jni::jni_str!("getMethods"),
            jni::jni_sig!("()[Ljava/lang/reflect/Method;"),
            &[],
        )?
        .l()?,
    );

    for index in 0..methods.len(env)? {
        let method = methods.get_element(env, index)?;
        let found = env
            .call_method(
                &method,
                jni::jni_str!("getName"),
                jni::jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;

        if text(env, &found)? == name {
            return Ok(method);
        }
    }

    Err(Error::MethodNotFound {
        name: name.to_owned(),
        sig: String::from("(reflected)"),
    })
}

pub(super) fn first_parameter<'local>(
    env: &mut Env<'local>,
    method: &JObject,
) -> Result<JObject<'local>> {
    let types = super::typed::<JObjectArray>(
        env.call_method(
            method,
            jni::jni_str!("getParameterTypes"),
            jni::jni_sig!("()[Ljava/lang/Class;"),
            &[],
        )?
        .l()?,
    );

    types.get_element(env, 0)
}
