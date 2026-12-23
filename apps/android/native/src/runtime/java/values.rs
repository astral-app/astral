use jni::Env;
use jni::errors::Result;
use jni::objects::{JClass, JObject, JObjectArray, JString, JValue};
use jni::signature::{RuntimeFieldSignature, RuntimeMethodSignature};
use jni::strings::JNIString;
use jni::sys::jint;

pub fn text(env: &mut Env, value: &JObject) -> Result<String> {
    if value.is_null() {
        return Ok(String::new());
    }

    let value: &JString = super::typed_ref(value);

    Ok(value.try_to_string(env)?)
}

pub fn string<'local>(env: &mut Env<'local>, value: &str) -> Result<JObject<'local>> {
    Ok(env.new_string(value)?.into())
}

pub fn boxed_bool<'local>(env: &mut Env<'local>, value: bool) -> Result<JObject<'local>> {
    env.call_static_method(
        jni::jni_str!("java/lang/Boolean"),
        jni::jni_str!("valueOf"),
        jni::jni_sig!("(Z)Ljava/lang/Boolean;"),
        &[JValue::Bool(value)],
    )?
    .l()
}

pub fn boxed_int<'local>(env: &mut Env<'local>, value: jint) -> Result<JObject<'local>> {
    env.call_static_method(
        jni::jni_str!("java/lang/Integer"),
        jni::jni_str!("valueOf"),
        jni::jni_sig!("(I)Ljava/lang/Integer;"),
        &[JValue::Int(value)],
    )?
    .l()
}

pub fn class_array<'local>(
    env: &mut Env<'local>,
    classes: &[&JClass],
) -> Result<JObjectArray<'local>> {
    let length = jint::try_from(classes.len()).unwrap_or(jint::MAX);
    let array = env.new_object_array(length, jni::jni_str!("java/lang/Class"), JObject::null())?;

    for (index, class) in classes.iter().enumerate() {
        array.set_element(env, index, class)?;
    }

    Ok(array)
}

pub fn name(text: impl AsRef<str>) -> JNIString {
    JNIString::from(text.as_ref())
}

pub fn signature(text: impl AsRef<str>) -> Result<RuntimeMethodSignature> {
    RuntimeMethodSignature::from_str(text)
}

pub fn field_signature(text: impl AsRef<str>) -> Result<RuntimeFieldSignature> {
    RuntimeFieldSignature::from_str(text)
}
