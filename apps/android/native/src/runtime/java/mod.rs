use std::collections::HashMap;
use std::sync::atomic::AtomicI64;
use std::sync::{Arc, Mutex, OnceLock};

use jni::Env;
use jni::errors::{Error, Result};
use jni::objects::{JClass, JObject, JObjectArray, JValue};
use jni::refs::Weak;
use jni::sys::jlong;

pub use classes::{
    class_name, discord_class, framework_class, sdk_level, static_fields, static_texts,
};

pub use hooks::{hook, hook_passthrough};
pub use main_thread::{is_main_thread, on_main, on_main_after, on_main_sync, post_delayed};
pub use methods::{declared_method, declared_methods_named, element, public_method};
pub use proxies::{argument, invoke, proceed, proxy, release, shim, this_object};
pub use references::{GlobalRef, WeakRef, attached, keep, typed, typed_ref, watch};
pub use values::{
    boxed_bool, boxed_int, class_array, field_signature, name, signature, string, text,
};

mod classes;
mod hooks;
mod main_thread;
mod methods;
mod proxies;
mod references;
mod values;

const INVOKE: &str = "(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;";

pub type Callback = dyn for<'local> Fn(&mut Env<'local>, &Invocation<'local>) -> Result<JObject<'local>>
    + Send
    + Sync;

pub struct Invocation<'local> {
    pub proxy: JObject<'local>,
    pub method: String,
    pub arguments: JObjectArray<'local>,
}

enum Backend {
    Xposed(GlobalRef),
    Loader,
}

struct Context {
    backend: Backend,
    loader: GlobalRef,
    handler: GlobalRef,
}

struct Xposed {
    hook: GlobalRef,
    set_exception_mode: GlobalRef,
    protective: GlobalRef,
    passthrough: GlobalRef,
    intercept: GlobalRef,
}

static CONTEXT: OnceLock<Context> = OnceLock::new();
static XPOSED: OnceLock<Xposed> = OnceLock::new();
static HANDLERS: Mutex<Option<HashMap<jlong, Arc<Callback>>>> = Mutex::new(None);
static NEXT_HANDLER: AtomicI64 = AtomicI64::new(1);

pub fn prepare(env: &mut Env, module: &JObject, loader: &JObject, handler: &JClass) -> Result<()> {
    let context = Context {
        backend: Backend::Xposed(keep(env, module)?),
        loader: keep(env, loader)?,
        handler: keep(env, handler)?,
    };

    let _ = CONTEXT.set(context);

    Ok(())
}

pub fn prepare_loader(env: &mut Env, loader: &JObject, handler: &JClass) -> Result<()> {
    let context = Context {
        backend: Backend::Loader,
        loader: keep(env, loader)?,
        handler: keep(env, handler)?,
    };

    let _ = CONTEXT.set(context);
    Ok(())
}

pub fn runs_in_loader() -> bool {
    CONTEXT
        .get()
        .is_some_and(|context| matches!(context.backend, Backend::Loader))
}

fn context() -> Result<&'static Context> {
    CONTEXT
        .get()
        .ok_or(Error::NullPtr("astral's Java context is not prepared"))
}

pub fn module<'local>(env: &mut Env<'local>) -> Result<JObject<'local>> {
    match &context()?.backend {
        Backend::Xposed(module) => env.new_local_ref(module.as_obj()),
        Backend::Loader => Err(Error::NullPtr("astral's loader has no Xposed module")),
    }
}

pub fn class_in<'local>(
    env: &mut Env<'local>,
    loader: &JObject,
    name: &str,
    initialize: bool,
) -> Result<JClass<'local>> {
    let name = env.new_string(name)?;
    let found = env
        .call_static_method(
            jni::jni_str!("java/lang/Class"),
            jni::jni_str!("forName"),
            jni::jni_sig!("(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;"),
            &[
                JValue::Object(&name),
                JValue::Bool(initialize),
                JValue::Object(loader),
            ],
        )?
        .l()?;

    Ok(typed::<JClass>(found))
}

pub fn first_discord_class<'local>(
    env: &mut Env<'local>,
    names: &[&str],
    initialize: bool,
) -> Result<JClass<'local>> {
    let loader = env.new_local_ref(context()?.loader.as_obj())?;

    for name in names {
        match class_in(env, &loader, name, initialize) {
            Ok(found) => return Ok(found),
            Err(Error::JavaException) => env.exception_clear(),
            Err(other) => return Err(other),
        }
    }

    Err(Error::NullPtr("none of the Discord classes was found"))
}

pub fn describe_failure(env: &mut Env, error: &Error) -> String {
    if matches!(error, Error::JavaException) && env.exception_check() {
        let thrown = env.exception_occurred();
        env.exception_clear();

        if let Some(thrown) = thrown {
            let described = env
                .call_method(
                    &thrown,
                    jni::jni_str!("toString"),
                    jni::jni_sig!("()Ljava/lang/String;"),
                    &[],
                )
                .and_then(|value| value.l())
                .and_then(|value| text(env, &value));

            if let Ok(described) = described {
                return described;
            }
        }
    }

    error.to_string()
}

pub fn log_failure(env: &mut Env, operation: &str, outcome: Result<()>) {
    if let Err(error) = outcome {
        let described = describe_failure(env, &error);
        crate::runtime::bridge::log(&format!("Failed to {operation}: {described}"));
    }
}

pub struct WeakSlot(Mutex<Option<Weak<JObject<'static>>>>);

impl WeakSlot {
    pub const fn new() -> Self {
        Self(Mutex::new(None))
    }

    pub fn get<'local>(&self, env: &mut Env<'local>) -> Result<Option<JObject<'local>>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .map_or(Ok(None), |weak| weak.upgrade_local(env))
    }

    pub fn set(&self, env: &mut Env, object: Option<&JObject>) -> Result<()> {
        let weak = object.map(|object| env.new_weak_ref(object)).transpose()?;

        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = weak;

        Ok(())
    }

    pub fn holds(&self, env: &mut Env, object: &JObject) -> Result<bool> {
        match self.get(env)? {
            Some(held) => env.is_same_object(&held, object),
            None => Ok(false),
        }
    }
}

pub fn attempt<'local, T>(
    env: &mut Env<'local>,
    work: impl FnOnce(&mut Env<'local>) -> Result<T>,
) -> Option<T> {
    match work(env) {
        Ok(value) => Some(value),
        Err(_) => {
            if env.exception_check() {
                env.exception_clear();
            }

            None
        }
    }
}
