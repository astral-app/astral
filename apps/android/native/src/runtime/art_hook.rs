use jni::Env;
use jni::errors::{Error, Result};
#[cfg(not(target_os = "android"))]
use jni::objects::JObject;
use jni::objects::JValue;

const VM_RUNTIME: &str = "dalvik/system/VMRuntime";
const EVERY_SIGNATURE_PREFIX: &str = "L";

fn exempt_on_attached_thread(env: &mut Env) -> Result<()> {
    let runtime = env
        .call_static_method(
            crate::runtime::java::name(VM_RUNTIME),
            jni::jni_str!("getRuntime"),
            jni::jni_sig!("()Ldalvik/system/VMRuntime;"),
            &[],
        )?
        .l()?;
    let prefix = env.new_string(EVERY_SIGNATURE_PREFIX)?;
    let prefixes = env.new_object_array(1, jni::jni_str!("java/lang/String"), &prefix)?;
    env.call_method(
        &runtime,
        jni::jni_str!("setHiddenApiExemptions"),
        jni::jni_sig!("([Ljava/lang/String;)V"),
        &[JValue::Object(&prefixes)],
    )?;
    Ok(())
}

pub fn exempt_hidden_apis(env: &Env) -> Result<()> {
    let vm = env.get_java_vm()?;
    std::thread::spawn(move || crate::runtime::java::attached(&vm, exempt_on_attached_thread)?)
        .join()
        .map_err(|_| Error::NullPtr("the hidden API exemption thread panicked"))?
}

#[cfg(target_os = "android")]
pub use android::{hook, init};

#[cfg(not(target_os = "android"))]
pub fn init(_: &mut Env) -> std::result::Result<(), String> {
    Err("ART hooks only run on Android".into())
}

#[cfg(not(target_os = "android"))]
pub fn hook<'local>(
    _: &mut Env<'local>,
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
    use jni::Env;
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

    fn sdk(env: &mut Env) -> Result<i32> {
        env.get_static_field(
            jni::jni_str!("android/os/Build$VERSION"),
            jni::jni_str!("SDK_INT"),
            jni::jni_sig!("I"),
        )?
        .i()
    }

    fn debuggable(env: &mut Env) -> Result<bool> {
        let runtime = env
            .call_static_method(
                crate::runtime::java::name(super::VM_RUNTIME),
                jni::jni_str!("getRuntime"),
                jni::jni_sig!("()Ldalvik/system/VMRuntime;"),
                &[],
            )?
            .l()?;
        env.call_method(
            &runtime,
            jni::jni_str!("isJavaDebuggable"),
            jni::jni_sig!("()Z"),
            &[],
        )?
        .z()
    }

    fn art_method(env: &mut Env, executable: &JObject) -> Result<ArtMethod> {
        let address = env
            .get_field(executable, jni::jni_str!("artMethod"), jni::jni_sig!("J"))?
            .j()?;
        ArtMethod::new(address as usize).ok_or(Error::NullPtr("the method has no ArtMethod"))
    }

    fn method_size(env: &mut Env) -> Result<usize> {
        let throwable = env.find_class(jni::jni_str!("java/lang/Throwable"))?;
        let constructors = crate::runtime::java::typed::<JObjectArray>(
            env.call_method(
                &throwable,
                jni::jni_str!("getDeclaredConstructors"),
                jni::jni_sig!("()[Ljava/lang/reflect/Constructor;"),
                &[],
            )?
            .l()?,
        );
        let first = constructors.get_element(env, 0)?;
        let second = constructors.get_element(env, 1)?;
        let first = art_method(env, &first)?.address();
        Ok(art_method(env, &second)?.address().wrapping_sub(first))
    }

    fn start(env: &mut Env) -> Result<std::result::Result<(), String>> {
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

    pub fn init(env: &mut Env) -> std::result::Result<(), String> {
        start(env).map_err(|error| java::describe_failure(env, &error))?
    }

    fn text(env: &mut Env, object: &JObject, method: &str) -> Result<String> {
        let value = crate::runtime::java::typed::<JString>(
            env.call_method(
                object,
                crate::runtime::java::name(method),
                crate::runtime::java::signature(format!("(){STRING}"))?.method_signature(),
                &[],
            )?
            .l()?,
        );
        value.try_to_string(env)
    }

    fn shorty_of(env: &mut Env, class: &JObject) -> Result<char> {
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

    fn shorty(env: &mut Env, executable: &JObject) -> Result<String> {
        let returns =
            if env.is_instance_of(executable, jni::jni_str!("java/lang/reflect/Method"))? {
                let class = env
                    .call_method(
                        executable,
                        jni::jni_str!("getReturnType"),
                        crate::runtime::java::signature(format!("(){CLASS}"))?.method_signature(),
                        &[],
                    )?
                    .l()?;
                shorty_of(env, &class)?
            } else {
                'V'
            };
        let parameters = crate::runtime::java::typed::<JObjectArray>(
            env.call_method(
                executable,
                jni::jni_str!("getParameterTypes"),
                crate::runtime::java::signature(format!("()[{CLASS}"))?.method_signature(),
                &[],
            )?
            .l()?,
        );
        let mut shorty = String::from(returns);

        for index in 0..parameters.len(env)? {
            let class = parameters.get_element(env, index)?;
            shorty.push(shorty_of(env, &class)?);
            env.delete_local_ref(class);
        }

        Ok(shorty)
    }

    fn open_dex<'local>(env: &mut Env<'local>, dex: &mut [u8]) -> Result<JObject<'local>> {
        let buffer = unsafe { env.new_direct_byte_buffer(dex.as_mut_ptr(), dex.len()) }?;

        if sdk(env)? < ANDROID_10 {
            return env.new_object(
                jni::jni_str!("dalvik/system/DexFile"),
                jni::jni_sig!("(Ljava/nio/ByteBuffer;)V"),
                &[JValue::Object(&buffer)],
            );
        }

        let buffers = env.new_object_array(1, jni::jni_str!("java/nio/ByteBuffer"), &buffer)?;
        let nothing = JObject::null();
        env.new_object(
            jni::jni_str!("dalvik/system/DexFile"),
            crate::runtime::java::signature(DEX_PARTS)?.method_signature(),
            &[
                JValue::Object(&buffers),
                JValue::Object(&nothing),
                JValue::Object(&nothing),
            ],
        )
    }

    fn load_class<'local>(
        env: &mut Env<'local>,
        dex: &mut [u8],
        parent: &JObject,
    ) -> Result<JClass<'local>> {
        let file = open_dex(env, dex)?;
        let path = env.new_string(".")?;
        let loader = env.new_object(
            jni::jni_str!("dalvik/system/PathClassLoader"),
            jni::jni_sig!("(Ljava/lang/String;Ljava/lang/ClassLoader;)V"),
            &[JValue::Object(&path), JValue::Object(parent)],
        )?;
        let name = env.new_string(hooker_class::CLASS)?;
        let class = env
            .call_method(
                &file,
                jni::jni_str!("loadClass"),
                jni::jni_sig!("(Ljava/lang/String;Ljava/lang/ClassLoader;)Ljava/lang/Class;"),
                &[JValue::Object(&name), JValue::Object(&loader)],
            )?
            .l()?;

        if class.is_null() {
            return Err(Error::NullPtr("the generated hook class did not load"));
        }

        Ok(java::typed(class))
    }

    struct Generated<'local> {
        hook: JObject<'local>,
        backup: JObject<'local>,
    }

    fn methods<'local>(env: &mut Env<'local>, class: &JClass) -> Result<Generated<'local>> {
        let declared = crate::runtime::java::typed::<JObjectArray>(
            env.call_method(
                class,
                jni::jni_str!("getDeclaredMethods"),
                jni::jni_sig!("()[Ljava/lang/reflect/Method;"),
                &[],
            )?
            .l()?,
        );
        let mut generated = Generated {
            hook: JObject::null(),
            backup: JObject::null(),
        };

        for index in 0..declared.len(env)? {
            let method = declared.get_element(env, index)?;

            match text(env, &method, "getName")?.as_str() {
                hooker_class::HOOK_METHOD => generated.hook = method,
                hooker_class::BACKUP_METHOD => generated.backup = method,
                _ => {}
            }
        }

        Ok(generated)
    }

    fn generate<'local>(
        env: &mut Env<'local>,
        target: &JObject,
        hooker: &JObject,
        callback: &JObject,
    ) -> Result<Generated<'local>> {
        let modifiers = env
            .call_method(
                target,
                jni::jni_str!("getModifiers"),
                jni::jni_sig!("()I"),
                &[],
            )?
            .i()?;
        let shorty = shorty(env, target)?;
        let signature = Signature::new(&shorty, modifiers & STATIC != 0)
            .ok_or(Error::NullPtr("the method has no signature"))?;
        let callback_class = env
            .call_method(
                callback,
                jni::jni_str!("getDeclaringClass"),
                crate::runtime::java::signature(format!("(){CLASS}"))?.method_signature(),
                &[],
            )?
            .l()?;
        let descriptor = hooker_class::hooker_descriptor(&text(env, &callback_class, "getName")?);
        let callback_name = text(env, callback, "getName")?;
        let parent = env
            .call_method(
                &callback_class,
                jni::jni_str!("getClassLoader"),
                jni::jni_sig!("()Ljava/lang/ClassLoader;"),
                &[],
            )?
            .l()?;
        let mut dex = hooker_class::build(&signature, &descriptor, &callback_name)
            .map_err(|error| failed(&format!("Failed to build a hook class: {error}")))?;
        let class = load_class(env, &mut dex, &parent)?;
        env.set_static_field(
            &class,
            java::name(hooker_class::HOOKER_FIELD),
            java::field_signature(descriptor)?.field_signature(),
            JValue::Object(hooker),
        )?;
        methods(env, &class)
    }

    pub fn hook<'local>(
        env: &mut Env<'local>,
        target: &JObject,
        hooker: &JObject,
        callback: &JObject,
    ) -> Result<JObject<'local>> {
        let generated = generate(env, target, hooker, callback)?;
        env.call_method(
            &generated.backup,
            jni::jni_str!("setAccessible"),
            jni::jni_sig!("(Z)V"),
            &[JValue::Bool(true)],
        )?;
        let target = art_method(env, target)?;
        let hook = art_method(env, &generated.hook)?;
        let backup = art_method(env, &generated.backup)?;
        std::mem::forget(java::keep(env, &generated.backup)?);
        astral_art::hook(target, hook, backup)
            .map_err(|error| failed(&format!("Failed to hook a method: {error}")))?;

        Ok(generated.backup)
    }
}
