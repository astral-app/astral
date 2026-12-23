use std::ffi::c_void;

use jni::errors::Result;
use jni::objects::JObject;
use jni::sys::{jint, jobject};
use jni::{Env, NativeMethod};

use crate::runtime::bridge::log;
use crate::runtime::java;

const IDLE_LIBRARIES: [&str; 3] = ["libappmodules.so", "libhermesvm.so", "libhermestooling.so"];
const CODEGEN_PREFIX: &str = "libreact_codegen_";
const HOST_THREAD: &str = "PreInitReactHost";
const MERGED_LIBRARIES: &str = "com.facebook.react.soloader.OpenSourceMergedSoMapping";
const MERGED_ENTRY_POINTS: [&str; 4] = [
    "libhermes_executor_so",
    "libhermesinstancejni_so",
    "libhermestooling_so",
    "libjsijniprofiler_so",
];

extern "system" fn already_loaded(_env: *mut jni::sys::JNIEnv, _mapping: jobject) -> jint {
    0
}

fn idle(path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path);
    IDLE_LIBRARIES.contains(&file) || file.starts_with(CODEGEN_PREFIX)
}

fn answer_merged_libraries(env: &mut Env) -> Result<()> {
    let Some(mapping) = java::discord_class(env, MERGED_LIBRARIES, false)? else {
        return Ok(());
    };

    for entry in MERGED_ENTRY_POINTS {
        let name = java::name(entry);
        let method = unsafe {
            NativeMethod::from_raw_parts(&name, jni::jni_str!("()I"), already_loaded as *mut c_void)
        };

        if unsafe { env.register_native_methods(&mapping, &[method]) }.is_err() {
            env.exception_clear();
            log(&format!("Discord has no merged library entry {entry}"));
        }
    }

    Ok(())
}

fn skip_libraries(env: &mut Env) -> Result<()> {
    let runtime = env.find_class(jni::jni_str!("java/lang/Runtime"))?;
    let class = env.find_class(jni::jni_str!("java/lang/Class"))?;
    let string = env.find_class(jni::jni_str!("java/lang/String"))?;
    let load = java::declared_method(env, &runtime, "load0", &[&class, &string])?;

    java::hook(env, &load, |env, chain| {
        let path = java::argument(env, chain, 1)?;

        if !path.is_null() && idle(&java::text(env, &path)?) {
            return Ok(JObject::null());
        }

        java::proceed(env, chain)
    })
}

fn skip_host(env: &mut Env) -> Result<()> {
    let thread = env.find_class(jni::jni_str!("java/lang/Thread"))?;
    let start = java::declared_method(env, &thread, "start", &[])?;

    java::hook(env, &start, |env, chain| {
        let thread = java::this_object(env, chain)?;
        let name = env
            .call_method(
                &thread,
                jni::jni_str!("getName"),
                jni::jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;

        if java::text(env, &name)? == HOST_THREAD {
            log("Skipped React Native's host and its idle libraries");
            return Ok(JObject::null());
        }

        java::proceed(env, chain)
    })
}

pub fn install(env: &mut Env) -> Result<()> {
    answer_merged_libraries(env)?;
    skip_libraries(env)?;
    skip_host(env)
}
