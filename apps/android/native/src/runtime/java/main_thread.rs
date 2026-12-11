use std::sync::{Arc, Mutex, OnceLock};

use jni::JNIEnv;
use jni::errors::Result;
use jni::objects::{GlobalRef, JObject, JValue};
use jni::sys::jlong;

use super::classes::framework_class;
use super::log_failure;
use super::proxies::proxy;

static MAIN_HANDLER: OnceLock<GlobalRef> = OnceLock::new();

pub fn runnable<'local, F>(env: &mut JNIEnv<'local>, work: F) -> Result<JObject<'local>>
where
    F: for<'any> FnOnce(&mut JNIEnv<'any>) -> Result<()> + Send + 'static,
{
    let pending = Mutex::new(Some(work));
    let interface = framework_class(env, "java/lang/Runnable")?;

    proxy(
        env,
        &interface,
        Arc::new(move |env, _| {
            let work = pending
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take();

            if let Some(work) = work {
                work(env)?;
            }

            Ok(JObject::null())
        }),
    )
}

fn main_handler<'local>(env: &mut JNIEnv<'local>) -> Result<JObject<'local>> {
    if let Some(handler) = MAIN_HANDLER.get() {
        return env.new_local_ref(handler.as_obj());
    }

    let looper = env
        .call_static_method(
            "android/os/Looper",
            "getMainLooper",
            "()Landroid/os/Looper;",
            &[],
        )?
        .l()?;
    let handler = env.new_object(
        "android/os/Handler",
        "(Landroid/os/Looper;)V",
        &[JValue::Object(&looper)],
    )?;
    let global = env.new_global_ref(&handler)?;
    let _ = MAIN_HANDLER.set(global);

    Ok(handler)
}

pub fn post_delayed<F>(
    env: &mut JNIEnv,
    handler: &JObject,
    delay_ms: jlong,
    operation: &'static str,
    work: F,
) -> Result<()>
where
    F: for<'any> FnOnce(&mut JNIEnv<'any>) -> Result<()> + Send + 'static,
{
    let task = runnable(env, move |env| {
        let outcome = work(env);
        log_failure(env, operation, outcome);
        Ok(())
    })?;
    env.call_method(
        handler,
        "postDelayed",
        "(Ljava/lang/Runnable;J)Z",
        &[JValue::Object(&task), JValue::Long(delay_ms)],
    )?;

    Ok(())
}

pub fn on_main_after<F>(env: &mut JNIEnv, delay_ms: jlong, work: F) -> Result<()>
where
    F: for<'any> FnOnce(&mut JNIEnv<'any>) -> Result<()> + Send + 'static,
{
    let handler = main_handler(env)?;

    post_delayed(env, &handler, delay_ms, "run work on the main thread", work)
}

pub fn on_main<F>(env: &mut JNIEnv, work: F) -> Result<()>
where
    F: for<'any> FnOnce(&mut JNIEnv<'any>) -> Result<()> + Send + 'static,
{
    on_main_after(env, 0, work)
}

pub fn is_main_thread(env: &mut JNIEnv) -> Result<bool> {
    let current = env
        .call_static_method(
            "android/os/Looper",
            "myLooper",
            "()Landroid/os/Looper;",
            &[],
        )?
        .l()?;
    let main = env
        .call_static_method(
            "android/os/Looper",
            "getMainLooper",
            "()Landroid/os/Looper;",
            &[],
        )?
        .l()?;

    env.is_same_object(&current, &main)
}

pub fn on_main_sync<T, F>(
    env: &mut JNIEnv,
    timeout: std::time::Duration,
    work: F,
) -> Result<Option<T>>
where
    T: Send + 'static,
    F: for<'any> FnOnce(&mut JNIEnv<'any>) -> Result<T> + Send + 'static,
{
    if is_main_thread(env)? {
        return work(env).map(Some);
    }

    debug_assert!(
        !astral_core::lua::host::holds_lock(),
        "a blocking main-thread hop under the Lua lock can deadlock"
    );

    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    on_main(env, move |env| match work(env) {
        Ok(value) => {
            let _ = sender.send(Some(value));
            Ok(())
        }
        Err(error) => {
            let _ = sender.send(None);
            Err(error)
        }
    })?;

    Ok(receiver.recv_timeout(timeout).ok().flatten())
}
