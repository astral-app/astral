use jni::JNIEnv;
use jni::errors::{Error, Result};
use jni::objects::{JClass, JObject, JObjectArray, JValue};
use jni::sys::jint;

use super::values::{class_array, text};

pub fn declared_method<'local>(
    env: &mut JNIEnv<'local>,
    class: &JClass,
    name: &str,
    parameters: &[&JClass],
) -> Result<JObject<'local>> {
    let name = env.new_string(name)?;
    let parameters = class_array(env, parameters)?;

    env.call_method(
        class,
        "getDeclaredMethod",
        "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
        &[JValue::Object(&name), JValue::Object(&parameters)],
    )?
    .l()
}

pub fn declared_methods_named<'local>(
    env: &mut JNIEnv<'local>,
    class: &JClass,
    names: &[&str],
) -> Result<Vec<(String, JObject<'local>)>> {
    let methods = JObjectArray::from(
        env.call_method(
            class,
            "getDeclaredMethods",
            "()[Ljava/lang/reflect/Method;",
            &[],
        )?
        .l()?,
    );
    let mut matching = Vec::new();

    for index in 0..env.get_array_length(&methods)? {
        let method = env.get_object_array_element(&methods, index)?;
        let name = env
            .call_method(&method, "getName", "()Ljava/lang/String;", &[])?
            .l()?;
        let name = text(env, &name)?;

        if names.contains(&name.as_str()) {
            matching.push((name, method));
        }
    }

    Ok(matching)
}

pub fn element<'local>(
    env: &mut JNIEnv<'local>,
    array: &JObjectArray,
    index: jint,
) -> Result<JObject<'local>> {
    if array.is_null() || index >= env.get_array_length(array)? {
        return Ok(JObject::null());
    }

    env.get_object_array_element(array, index)
}

pub fn public_method<'local>(
    env: &mut JNIEnv<'local>,
    class: &JObject,
    name: &str,
) -> Result<JObject<'local>> {
    let methods = JObjectArray::from(
        env.call_method(class, "getMethods", "()[Ljava/lang/reflect/Method;", &[])?
            .l()?,
    );

    for index in 0..env.get_array_length(&methods)? {
        let method = env.get_object_array_element(&methods, index)?;
        let found = env
            .call_method(&method, "getName", "()Ljava/lang/String;", &[])?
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
    env: &mut JNIEnv<'local>,
    method: &JObject,
) -> Result<JObject<'local>> {
    let types = JObjectArray::from(
        env.call_method(method, "getParameterTypes", "()[Ljava/lang/Class;", &[])?
            .l()?,
    );

    env.get_object_array_element(&types, 0)
}
