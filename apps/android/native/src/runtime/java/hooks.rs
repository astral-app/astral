use std::sync::Arc;

use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

use crate::runtime::reflection;

use super::methods::{element, first_parameter, public_method};
use super::proxies::{module_class, register, shim};
use super::{Callback, INVOKE, XPOSED, Xposed, module, runs_in_loader};

fn exception_mode<'local>(
    env: &mut Env<'local>,
    mode: &JObject,
    name: &str,
) -> Result<JObject<'local>> {
    let name = env.new_string(name)?;

    env.call_static_method(
        jni::jni_str!("java/lang/Enum"),
        jni::jni_str!("valueOf"),
        jni::jni_sig!("(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;"),
        &[JValue::Object(mode), JValue::Object(&name)],
    )?
    .l()
}

fn reflect_xposed(env: &mut Env) -> Result<Xposed> {
    let module = module(env)?;
    let module_class = env
        .call_method(
            &module,
            jni::jni_str!("getClass"),
            jni::jni_sig!("()Ljava/lang/Class;"),
            &[],
        )?
        .l()?;
    let hook = public_method(env, &module_class, "hook")?;
    let builder = env
        .call_method(
            &hook,
            jni::jni_str!("getReturnType"),
            jni::jni_sig!("()Ljava/lang/Class;"),
            &[],
        )?
        .l()?;
    let set_exception_mode = public_method(env, &builder, "setExceptionMode")?;
    let mode = first_parameter(env, &set_exception_mode)?;
    let protective = exception_mode(env, &mode, "PROTECTIVE")?;
    let passthrough = exception_mode(env, &mode, "PASSTHROUGH")?;
    let intercept = public_method(env, &builder, "intercept")?;

    Ok(Xposed {
        hook: super::keep(env, hook)?,
        set_exception_mode: super::keep(env, set_exception_mode)?,
        protective: super::keep(env, protective)?,
        passthrough: super::keep(env, passthrough)?,
        intercept: super::keep(env, intercept)?,
    })
}

fn xposed(env: &mut Env) -> Result<&'static Xposed> {
    if let Some(xposed) = XPOSED.get() {
        return Ok(xposed);
    }

    let reflected = reflect_xposed(env)?;

    Ok(XPOSED.get_or_init(|| reflected))
}

fn reflective_call<'local>(
    env: &mut Env<'local>,
    method: &JObject,
    target: &JObject,
    arguments: &[&JObject],
) -> Result<JObject<'local>> {
    let array = reflection::object_array(env, arguments)?;

    env.call_method(
        method,
        jni::jni_str!("invoke"),
        super::signature(INVOKE)?.method_signature(),
        &[JValue::Object(target), JValue::Object(&array)],
    )?
    .l()
}

pub fn hook<F>(env: &mut Env, executable: &JObject, interceptor: F) -> Result<()>
where
    F: for<'local> Fn(&mut Env<'local>, &JObject<'local>) -> Result<JObject<'local>>
        + Send
        + Sync
        + 'static,
{
    hook_in_mode(env, executable, false, interceptor)
}

pub fn hook_passthrough<F>(env: &mut Env, executable: &JObject, interceptor: F) -> Result<()>
where
    F: for<'local> Fn(&mut Env<'local>, &JObject<'local>) -> Result<JObject<'local>>
        + Send
        + Sync
        + 'static,
{
    hook_in_mode(env, executable, true, interceptor)
}

const HOOKER_CLASS: &str = "app.astral.android.NativeHooker";

fn hook_in_mode<F>(
    env: &mut Env,
    executable: &JObject,
    passthrough: bool,
    interceptor: F,
) -> Result<()>
where
    F: for<'local> Fn(&mut Env<'local>, &JObject<'local>) -> Result<JObject<'local>>
        + Send
        + Sync
        + 'static,
{
    if runs_in_loader() {
        return hook_with_loader(env, executable, passthrough, interceptor);
    }

    let xposed = xposed(env)?;
    let module = module(env)?;

    let mode = if passthrough {
        xposed.passthrough.as_obj()
    } else {
        xposed.protective.as_obj()
    };

    let builder = reflective_call(env, xposed.hook.as_obj(), &module, &[executable])?;
    let builder = reflective_call(env, xposed.set_exception_mode.as_obj(), &builder, &[mode])?;
    let callback: Arc<Callback> = Arc::new(move |env, invocation| {
        let chain = element(env, &invocation.arguments, 0)?;
        interceptor(env, &chain)
    });
    let hooker = shim(env, HOOKER_CLASS, callback)?;
    reflective_call(env, xposed.intercept.as_obj(), &builder, &[&hooker])?;

    Ok(())
}

const LOADER_HOOK_CLASS: &str = "app.astral.android.NativeHook";

fn hook_with_loader<F>(
    env: &mut Env,
    executable: &JObject,
    passthrough: bool,
    interceptor: F,
) -> Result<()>
where
    F: for<'local> Fn(&mut Env<'local>, &JObject<'local>) -> Result<JObject<'local>>
        + Send
        + Sync
        + 'static,
{
    let class = module_class(env, LOADER_HOOK_CLASS)?;
    let callback: Arc<Callback> = Arc::new(move |env, invocation| {
        let chain = element(env, &invocation.arguments, 0)?;
        interceptor(env, &chain)
    });
    let handle = register(callback);
    let hook = env.new_object(
        &class,
        jni::jni_sig!("(JLjava/lang/reflect/Executable;Z)V"),
        &[
            JValue::Long(handle),
            JValue::Object(executable),
            JValue::Bool(passthrough),
        ],
    )?;
    let callback_method = env
        .call_static_method(
            &class,
            jni::jni_str!("callbackMethod"),
            jni::jni_sig!("()Ljava/lang/reflect/Method;"),
            &[],
        )?
        .l()?;
    let backup = crate::runtime::art_hook::hook(env, executable, &hook, &callback_method)?;
    env.set_field(
        &hook,
        jni::jni_str!("backup"),
        jni::jni_sig!("Ljava/lang/reflect/Method;"),
        JValue::Object(&backup),
    )?;
    Ok(())
}
