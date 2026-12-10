use jni::JNIEnv;
use jni::errors::{Error, Result};
use jni::objects::{JObject, JValue};

const VM_RUNTIME: &str = "dalvik/system/VMRuntime";
const EVERY_SIGNATURE_PREFIX: &str = "L";

fn exempt_on_attached_thread(env: &mut JNIEnv) -> Result<()> {
    let runtime = env
        .call_static_method(VM_RUNTIME, "getRuntime", "()Ldalvik/system/VMRuntime;", &[])?
        .l()?;
    let prefix = env.new_string(EVERY_SIGNATURE_PREFIX)?;
    let prefixes = env.new_object_array(1, "java/lang/String", &prefix)?;
    env.call_method(
        &runtime,
        "setHiddenApiExemptions",
        "([Ljava/lang/String;)V",
        &[JValue::Object(&prefixes)],
    )?;
    Ok(())
}

pub fn exempt_hidden_apis(env: &JNIEnv) -> Result<()> {
    let vm = env.get_java_vm()?;
    std::thread::spawn(move || {
        let mut attached = vm.attach_current_thread()?;
        exempt_on_attached_thread(&mut attached)
    })
    .join()
    .map_err(|_| Error::NullPtr("the hidden API exemption thread panicked"))?
}

#[cfg(target_os = "android")]
mod native {
    use jni::sys::{JNIEnv, jobject};

    unsafe extern "C" {
        pub fn astral_lsplant_init(env: *mut JNIEnv) -> bool;
        pub fn astral_lsplant_hook(
            env: *mut JNIEnv,
            target: jobject,
            hooker: jobject,
            callback: jobject,
        ) -> jobject;
    }
}

#[cfg(target_os = "android")]
pub fn init(env: &mut JNIEnv) -> bool {
    super::art_inline::open_art() && unsafe { native::astral_lsplant_init(env.get_raw()) }
}

#[cfg(not(target_os = "android"))]
pub fn init(_: &mut JNIEnv) -> bool {
    false
}

#[cfg(target_os = "android")]
pub fn hook<'local>(
    env: &mut JNIEnv<'local>,
    target: &JObject,
    hooker: &JObject,
    callback: &JObject,
) -> Result<JObject<'local>> {
    let backup = unsafe {
        native::astral_lsplant_hook(
            env.get_raw(),
            target.as_raw(),
            hooker.as_raw(),
            callback.as_raw(),
        )
    };

    if backup.is_null() {
        return Err(Error::NullPtr("LSPlant could not hook the method"));
    }

    Ok(unsafe { JObject::from_raw(backup) })
}

#[cfg(not(target_os = "android"))]
pub fn hook<'local>(
    _: &mut JNIEnv<'local>,
    _: &JObject,
    _: &JObject,
    _: &JObject,
) -> Result<JObject<'local>> {
    Err(Error::NullPtr("LSPlant only runs on Android"))
}
