#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(astral_dependencies)]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".dep-v0")]
pub static AUDITABLE_VERSION_INFO: [u8; include_bytes!(env!("ASTRAL_DEPENDENCIES")).len()] =
    *include_bytes!(env!("ASTRAL_DEPENDENCIES"));

mod assets;
mod host;
mod interface;
mod launch;
mod network;
mod phoenix;
mod runtime;

use self::runtime::{bridge, java};

use jni::errors::{Error, LogErrorAndDefault};
use jni::objects::{JClass, JObject, JString};
use jni::sys::{JNI_VERSION_1_6, jint, jlong};
use jni::{Env, EnvUnowned};

#[unsafe(no_mangle)]
pub extern "system" fn JNI_OnLoad(_: *mut jni::sys::JavaVM, _: *mut core::ffi::c_void) -> jint {
    astral_data::give_to_app();
    JNI_VERSION_1_6
}

fn entered<'local, T: Default>(
    mut env: EnvUnowned<'local>,
    work: impl FnOnce(&mut Env<'local>) -> T,
) -> T {
    env.with_env(|env| Ok::<T, Error>(work(env)))
        .resolve::<LogErrorAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_astral_android_Native_start<'local>(
    env: EnvUnowned<'local>,
    _: JClass<'local>,
    module: JObject<'local>,
    param: JObject<'local>,
    handler: JClass<'local>,
) {
    entered(env, |env| {
        if let Err(error) = launch::start(env, &module, &param, &handler) {
            bridge::log(&format!("Failed to start astral: {error}"));
        }
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_astral_android_Native_boot<'local>(
    env: EnvUnowned<'local>,
    _: JClass<'local>,
    loader: JObject<'local>,
    info: JObject<'local>,
    signature: JString<'local>,
    handler: JClass<'local>,
) {
    entered(env, |env| {
        let signature = java::text(env, &signature).unwrap_or_default();

        if let Err(error) = launch::boot(env, &loader, &info, &signature, &handler) {
            bridge::log(&format!("Failed to start astral: {error}"));
        }
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_astral_android_Native_invokeHandler<'local>(
    env: EnvUnowned<'local>,
    _: JClass<'local>,
    handle: jlong,
    proxy: JObject<'local>,
    method: JObject<'local>,
    arguments: JObject<'local>,
) -> JObject<'local> {
    entered(env, |env| {
        let name = env
            .call_method(
                &method,
                jni::jni_str!("getName"),
                jni::jni_sig!("()Ljava/lang/String;"),
                &[],
            )
            .and_then(|name| name.l())
            .and_then(|name| java::text(env, &name))
            .unwrap_or_default();

        let invocation = java::Invocation {
            proxy,
            method: name,
            arguments: java::typed(arguments),
        };

        java::invoke(env, handle, &invocation)
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_astral_android_Native_invokeNamed<'local>(
    env: EnvUnowned<'local>,
    _: JClass<'local>,
    handle: jlong,
    receiver: JObject<'local>,
    method: JString<'local>,
    arguments: JObject<'local>,
) -> JObject<'local> {
    entered(env, |env| {
        let method = java::text(env, &method).unwrap_or_default();

        let invocation = java::Invocation {
            proxy: receiver,
            method,
            arguments: java::typed(arguments),
        };

        java::invoke(env, handle, &invocation)
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_astral_android_Native_releaseHandler<'local>(
    _: EnvUnowned<'local>,
    _: JClass<'local>,
    handle: jlong,
) {
    java::release(handle);
}
