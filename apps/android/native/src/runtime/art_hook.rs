use jni::JNIEnv;
use jni::errors::{Error, Result};
#[cfg(not(target_os = "android"))]
use jni::objects::JObject;
use jni::objects::JValue;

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
pub use android::{hook, init};

#[cfg(not(target_os = "android"))]
pub fn init(_: &mut JNIEnv) -> std::result::Result<(), String> {
    Err("ART hooks only run on Android".into())
}

#[cfg(not(target_os = "android"))]
pub fn hook<'local>(
    _: &mut JNIEnv<'local>,
    _: &JObject,
    _: &JObject,
    _: &JObject,
) -> Result<JObject<'local>> {
    Err(Error::NullPtr("ART hooks only run on Android"))
}

#[cfg(target_os = "android")]
mod android {
    use astral_art::hooker_class::{self, Signature};
    use astral_art::{ArtMethod, Device, Layout};
    use jni::JNIEnv;
    use jni::errors::{Error, Result};
    use jni::objects::{JClass, JObject, JObjectArray, JString, JValue};

    use crate::runtime::bridge::log;
    use crate::runtime::java;

    const CLASS: &str = "Ljava/lang/Class;";
    const STRING: &str = "Ljava/lang/String;";
    const STATIC: i32 = 0x8;
    const ANDROID_10: i32 = 29;
    const DEX_PARTS: &str =
        "([Ljava/nio/ByteBuffer;Ljava/lang/ClassLoader;[Ldalvik/system/DexPathList$Element;)V";

    fn failed(message: &str) -> Error {
        log(message);
        Error::NullPtr("the method could not be hooked")
    }

    fn sdk(env: &mut JNIEnv) -> Result<i32> {
        env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
            .i()
    }

    fn debuggable(env: &mut JNIEnv) -> Result<bool> {
        let runtime = env
            .call_static_method(
                super::VM_RUNTIME,
                "getRuntime",
                "()Ldalvik/system/VMRuntime;",
                &[],
            )?
            .l()?;
        env.call_method(&runtime, "isJavaDebuggable", "()Z", &[])?
            .z()
    }

    fn art_method(env: &mut JNIEnv, executable: &JObject) -> Result<ArtMethod> {
        let address = env.get_field(executable, "artMethod", "J")?.j()?;
        ArtMethod::new(address as usize).ok_or(Error::NullPtr("the method has no ArtMethod"))
    }

    fn method_size(env: &mut JNIEnv) -> Result<usize> {
        let throwable = env.find_class("java/lang/Throwable")?;
        let constructors: JObjectArray = env
            .call_method(
                &throwable,
                "getDeclaredConstructors",
                "()[Ljava/lang/reflect/Constructor;",
                &[],
            )?
            .l()?
            .into();
        let first = env.get_object_array_element(&constructors, 0)?;
        let second = env.get_object_array_element(&constructors, 1)?;
        let first = art_method(env, &first)?.address();
        Ok(art_method(env, &second)?.address().wrapping_sub(first))
    }

    fn start(env: &mut JNIEnv) -> Result<std::result::Result<(), String>> {
        let sdk = sdk(env)? as u32;
        let device = Device {
            sdk,
            debuggable: debuggable(env)?,
        };
        let size = method_size(env)?;
        Ok(Layout::new(size, sdk)
            .ok_or_else(|| format!("ArtMethod has an unexpected size of {size} bytes"))
            .and_then(|layout| astral_art::install(layout, device)))
    }

    pub fn init(env: &mut JNIEnv) -> std::result::Result<(), String> {
        start(env).map_err(|error| java::describe_failure(env, &error))?
    }

    fn text(env: &mut JNIEnv, object: &JObject, method: &str) -> Result<String> {
        let value: JString = env
            .call_method(object, method, format!("(){STRING}"), &[])?
            .l()?
            .into();
        Ok(env.get_string(&value)?.into())
    }

    fn shorty_of(env: &mut JNIEnv, class: &JObject) -> Result<char> {
        Ok(match text(env, class, "getName")?.as_str() {
            "void" => 'V',
            "boolean" => 'Z',
            "byte" => 'B',
            "char" => 'C',
            "short" => 'S',
            "int" => 'I',
            "long" => 'J',
            "float" => 'F',
            "double" => 'D',
            _ => 'L',
        })
    }

    fn shorty(env: &mut JNIEnv, executable: &JObject) -> Result<String> {
        let returns = if env.is_instance_of(executable, "java/lang/reflect/Method")? {
            let class = env
                .call_method(executable, "getReturnType", format!("(){CLASS}"), &[])?
                .l()?;
            shorty_of(env, &class)?
        } else {
            'V'
        };
        let parameters: JObjectArray = env
            .call_method(executable, "getParameterTypes", format!("()[{CLASS}"), &[])?
            .l()?
            .into();
        let mut shorty = String::from(returns);

        for index in 0..env.get_array_length(&parameters)? {
            let class = env.get_object_array_element(&parameters, index)?;
            shorty.push(shorty_of(env, &class)?);
            env.delete_local_ref(class)?;
        }

        Ok(shorty)
    }

    fn open_dex<'local>(env: &mut JNIEnv<'local>, dex: &mut [u8]) -> Result<JObject<'local>> {
        let buffer = unsafe { env.new_direct_byte_buffer(dex.as_mut_ptr(), dex.len()) }?;

        if sdk(env)? < ANDROID_10 {
            return env.new_object(
                "dalvik/system/DexFile",
                "(Ljava/nio/ByteBuffer;)V",
                &[JValue::Object(&buffer)],
            );
        }

        let buffers = env.new_object_array(1, "java/nio/ByteBuffer", &buffer)?;
        let nothing = JObject::null();
        env.new_object(
            "dalvik/system/DexFile",
            DEX_PARTS,
            &[
                JValue::Object(&buffers),
                JValue::Object(&nothing),
                JValue::Object(&nothing),
            ],
        )
    }

    fn load_class<'local>(
        env: &mut JNIEnv<'local>,
        dex: &mut [u8],
        parent: &JObject,
    ) -> Result<JClass<'local>> {
        let file = open_dex(env, dex)?;
        let path = env.new_string(".")?;
        let loader = env.new_object(
            "dalvik/system/PathClassLoader",
            "(Ljava/lang/String;Ljava/lang/ClassLoader;)V",
            &[JValue::Object(&path), JValue::Object(parent)],
        )?;
        let name = env.new_string(hooker_class::CLASS)?;
        let class = env
            .call_method(
                &file,
                "loadClass",
                "(Ljava/lang/String;Ljava/lang/ClassLoader;)Ljava/lang/Class;",
                &[JValue::Object(&name), JValue::Object(&loader)],
            )?
            .l()?;

        if class.is_null() {
            return Err(Error::NullPtr("the generated hook class did not load"));
        }

        Ok(class.into())
    }

    struct Generated<'local> {
        hook: JObject<'local>,
        backup: JObject<'local>,
    }

    fn methods<'local>(env: &mut JNIEnv<'local>, class: &JClass) -> Result<Generated<'local>> {
        let declared: JObjectArray = env
            .call_method(
                class,
                "getDeclaredMethods",
                "()[Ljava/lang/reflect/Method;",
                &[],
            )?
            .l()?
            .into();
        let mut generated = Generated {
            hook: JObject::null(),
            backup: JObject::null(),
        };

        for index in 0..env.get_array_length(&declared)? {
            let method = env.get_object_array_element(&declared, index)?;

            match text(env, &method, "getName")?.as_str() {
                hooker_class::HOOK_METHOD => generated.hook = method,
                hooker_class::BACKUP_METHOD => generated.backup = method,
                _ => {}
            }
        }

        Ok(generated)
    }

    fn generate<'local>(
        env: &mut JNIEnv<'local>,
        target: &JObject,
        hooker: &JObject,
        callback: &JObject,
    ) -> Result<Generated<'local>> {
        let modifiers = env.call_method(target, "getModifiers", "()I", &[])?.i()?;
        let shorty = shorty(env, target)?;
        let signature = Signature::new(&shorty, modifiers & STATIC != 0)
            .ok_or(Error::NullPtr("the method has no signature"))?;
        let callback_class = env
            .call_method(callback, "getDeclaringClass", format!("(){CLASS}"), &[])?
            .l()?;
        let descriptor = hooker_class::hooker_descriptor(&text(env, &callback_class, "getName")?);
        let callback_name = text(env, callback, "getName")?;
        let parent = env
            .call_method(
                &callback_class,
                "getClassLoader",
                "()Ljava/lang/ClassLoader;",
                &[],
            )?
            .l()?;
        let mut dex = hooker_class::build(&signature, &descriptor, &callback_name)
            .map_err(|error| failed(&format!("Failed to build a hook class: {error}")))?;
        let class = load_class(env, &mut dex, &parent)?;
        let field = env.get_static_field_id(&class, hooker_class::HOOKER_FIELD, &descriptor)?;
        env.set_static_field(&class, field, JValue::Object(hooker))?;
        methods(env, &class)
    }

    pub fn hook<'local>(
        env: &mut JNIEnv<'local>,
        target: &JObject,
        hooker: &JObject,
        callback: &JObject,
    ) -> Result<JObject<'local>> {
        let generated = generate(env, target, hooker, callback)?;
        env.call_method(
            &generated.backup,
            "setAccessible",
            "(Z)V",
            &[JValue::Bool(1)],
        )?;
        let target = art_method(env, target)?;
        let hook = art_method(env, &generated.hook)?;
        let backup = art_method(env, &generated.backup)?;
        std::mem::forget(env.new_global_ref(&generated.backup)?);
        astral_art::hook(target, hook, backup)
            .map_err(|error| failed(&format!("Failed to hook a method: {error}")))?;

        Ok(generated.backup)
    }
}
