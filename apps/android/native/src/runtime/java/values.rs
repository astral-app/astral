use jni::JNIEnv;
use jni::errors::Result;
use jni::objects::{JClass, JObject, JObjectArray, JString, JValue};
use jni::sys::jint;

pub fn text(env: &mut JNIEnv, value: &JObject) -> Result<String> {
    if value.is_null() {
        return Ok(String::new());
    }

    let value: &JString = value.into();

    Ok(env.get_string(value)?.into())
}

pub fn string<'local>(env: &mut JNIEnv<'local>, value: &str) -> Result<JObject<'local>> {
    Ok(env.new_string(value)?.into())
}

pub fn boxed_bool<'local>(env: &mut JNIEnv<'local>, value: bool) -> Result<JObject<'local>> {
    env.call_static_method(
        "java/lang/Boolean",
        "valueOf",
        "(Z)Ljava/lang/Boolean;",
        &[JValue::Bool(u8::from(value))],
    )?
    .l()
}

pub fn boxed_int<'local>(env: &mut JNIEnv<'local>, value: jint) -> Result<JObject<'local>> {
    env.call_static_method(
        "java/lang/Integer",
        "valueOf",
        "(I)Ljava/lang/Integer;",
        &[JValue::Int(value)],
    )?
    .l()
}

pub fn class_array<'local>(
    env: &mut JNIEnv<'local>,
    classes: &[&JClass],
) -> Result<JObjectArray<'local>> {
    let length = jint::try_from(classes.len()).unwrap_or(jint::MAX);
    let array = env.new_object_array(length, "java/lang/Class", JObject::null())?;

    for (index, class) in classes.iter().enumerate() {
        env.set_object_array_element(&array, jint::try_from(index).unwrap_or(jint::MAX), class)?;
    }

    Ok(array)
}
