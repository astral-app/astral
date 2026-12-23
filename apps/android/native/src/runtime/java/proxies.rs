use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use jni::Env;
use jni::errors::{Error, Result};
use jni::objects::{JClass, JObject, JValue};
use jni::sys::{jint, jlong};

use super::methods::element;
use super::values::{boxed_bool, boxed_int, class_array, string};
use super::{Callback, HANDLERS, Invocation, NEXT_HANDLER, class_in, context};

pub(super) fn register(callback: Arc<Callback>) -> jlong {
    let handle = NEXT_HANDLER.fetch_add(1, Ordering::Relaxed);
    HANDLERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(handle, callback);

    handle
}

fn handler_for(handle: jlong) -> Option<Arc<Callback>> {
    HANDLERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .and_then(|handlers| handlers.get(&handle).cloned())
}

pub fn release(handle: jlong) {
    if let Some(handlers) = HANDLERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_mut()
    {
        handlers.remove(&handle);
    }
}

pub fn proxy<'local>(
    env: &mut Env<'local>,
    interface: &JClass,
    callback: Arc<Callback>,
) -> Result<JObject<'local>> {
    let handler_class = super::typed::<JClass>(env.new_local_ref(context()?.handler.as_obj())?);
    let handle = register(callback);
    let handler = env.new_object(
        &handler_class,
        jni::jni_sig!("(J)V"),
        &[JValue::Long(handle)],
    )?;
    let loader = env
        .call_method(
            interface,
            jni::jni_str!("getClassLoader"),
            jni::jni_sig!("()Ljava/lang/ClassLoader;"),
            &[],
        )?
        .l()?;
    let interfaces = class_array(env, &[interface])?;

    env.call_static_method(
        jni::jni_str!("java/lang/reflect/Proxy"),
        jni::jni_str!("newProxyInstance"),
        jni::jni_sig!("(Ljava/lang/ClassLoader;[Ljava/lang/Class;Ljava/lang/reflect/InvocationHandler;)Ljava/lang/Object;"),
        &[JValue::Object(&loader), JValue::Object(&interfaces), JValue::Object(&handler)],
    )?
    .l()
}

fn object_method<'local>(
    env: &mut Env<'local>,
    handle: jlong,
    invocation: &Invocation<'local>,
) -> Result<Option<JObject<'local>>> {
    Ok(Some(match invocation.method.as_str() {
        "hashCode" => boxed_int(
            env,
            jint::try_from(handle % i64::from(jint::MAX)).unwrap_or(0),
        )?,
        "equals" => {
            let other = element(env, &invocation.arguments, 0)?;
            let same = env.is_same_object(&invocation.proxy, &other)?;
            boxed_bool(env, same)?
        }
        "toString" => string(env, &format!("astral proxy {handle}"))?,
        _ => return Ok(None),
    }))
}

fn throw_failure(env: &mut Env, error: &Error) {
    if !matches!(error, Error::JavaException) || !env.exception_check() {
        let _ = env.throw_new(
            jni::jni_str!("java/lang/RuntimeException"),
            super::name(format!("astral: {error}")),
        );
    }
}

pub fn invoke<'local>(
    env: &mut Env<'local>,
    handle: jlong,
    invocation: &Invocation<'local>,
) -> JObject<'local> {
    let answer = match object_method(env, handle, invocation) {
        Ok(Some(answer)) => Ok(answer),
        Ok(None) => match handler_for(handle) {
            Some(callback) => callback(env, invocation),
            None => Ok(JObject::null()),
        },
        Err(error) => Err(error),
    };

    answer.unwrap_or_else(|error| {
        throw_failure(env, &error);
        JObject::null()
    })
}

pub fn this_object<'local>(env: &mut Env<'local>, chain: &JObject) -> Result<JObject<'local>> {
    env.call_method(
        chain,
        jni::jni_str!("getThisObject"),
        jni::jni_sig!("()Ljava/lang/Object;"),
        &[],
    )?
    .l()
}

pub fn argument<'local>(
    env: &mut Env<'local>,
    chain: &JObject,
    index: jint,
) -> Result<JObject<'local>> {
    env.call_method(
        chain,
        jni::jni_str!("getArg"),
        jni::jni_sig!("(I)Ljava/lang/Object;"),
        &[JValue::Int(index)],
    )?
    .l()
}

pub fn proceed<'local>(env: &mut Env<'local>, chain: &JObject) -> Result<JObject<'local>> {
    env.call_method(
        chain,
        jni::jni_str!("proceed"),
        jni::jni_sig!("()Ljava/lang/Object;"),
        &[],
    )?
    .l()
}

pub fn module_class<'local>(env: &mut Env<'local>, name: &str) -> Result<JClass<'local>> {
    let handler = env.new_local_ref(context()?.handler.as_obj())?;
    let loader = env
        .call_method(
            &handler,
            jni::jni_str!("getClassLoader"),
            jni::jni_sig!("()Ljava/lang/ClassLoader;"),
            &[],
        )?
        .l()?;

    class_in(env, &loader, name, true)
}

pub fn shim<'local>(
    env: &mut Env<'local>,
    class_name: &str,
    callback: Arc<Callback>,
) -> Result<JObject<'local>> {
    let class = module_class(env, class_name)?;
    let handle = register(callback);

    env.new_object(&class, jni::jni_sig!("(J)V"), &[JValue::Long(handle)])
}
