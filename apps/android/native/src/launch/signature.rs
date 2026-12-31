use std::fs::File;

use crate::runtime::java::GlobalRef;
use jni::Env;
use jni::errors::{Error, Result};
use jni::objects::{JByteArray, JClass, JObject, JObjectArray, JValue};

use crate::runtime::{apk_signer, java};

const SIGNATURE: &str = "android/content/pm/Signature";
const SIGNATURES: &str = "[Landroid/content/pm/Signature;";
const SIGNING_GETTERS: [&str; 2] = ["getApkContentsSigners", "getSigningCertificateHistory"];

struct Spoof {
    patched: Vec<Vec<u8>>,
    original: GlobalRef,
}

fn hex_bytes(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }

    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(text.get(index..index + 2)?, 16).ok())
        .collect()
}

fn signature_array<'local>(
    env: &mut Env<'local>,
    certificate: &[u8],
) -> Result<JObjectArray<'local>> {
    let bytes = env.byte_array_from_slice(certificate)?;
    let signature = env.new_object(
        crate::runtime::java::name(SIGNATURE),
        jni::jni_sig!("([B)V"),
        &[JValue::Object(&bytes)],
    )?;
    env.new_object_array(1, crate::runtime::java::name(SIGNATURE), &signature)
}

fn holds_patched(env: &mut Env, signatures: &JObject, patched: &[Vec<u8>]) -> Result<bool> {
    if signatures.is_null() {
        return Ok(false);
    }

    let array = crate::runtime::java::typed::<JObjectArray>(env.new_local_ref(signatures)?);

    for index in 0..array.len(env)? {
        let signature = array.get_element(env, index)?;
        let bytes = crate::runtime::java::typed::<JByteArray>(
            env.call_method(
                &signature,
                jni::jni_str!("toByteArray"),
                jni::jni_sig!("()[B"),
                &[],
            )?
            .l()?,
        );

        if patched.contains(&env.convert_byte_array(&bytes)?) {
            return Ok(true);
        }
    }

    Ok(false)
}

fn replaced<'local>(
    env: &mut Env<'local>,
    spoof: &Spoof,
    signatures: JObject<'local>,
) -> Result<JObject<'local>> {
    if holds_patched(env, &signatures, &spoof.patched)? {
        return env.new_local_ref(spoof.original.as_obj());
    }

    Ok(signatures)
}

fn hook_package_info(env: &mut Env, spoof: std::sync::Arc<Spoof>) -> Result<()> {
    let creator = env
        .get_static_field(
            jni::jni_str!("android/content/pm/PackageInfo"),
            jni::jni_str!("CREATOR"),
            jni::jni_sig!("Landroid/os/Parcelable$Creator;"),
        )?
        .l()?;
    let class = crate::runtime::java::typed::<JClass>(
        env.call_method(
            &creator,
            jni::jni_str!("getClass"),
            jni::jni_sig!("()Ljava/lang/Class;"),
            &[],
        )?
        .l()?,
    );
    let parcel = env.find_class(jni::jni_str!("android/os/Parcel"))?;
    let method = java::declared_method(env, &class, "createFromParcel", &[&parcel])?;
    java::hook(env, &method, move |env, chain| {
        let info = java::proceed(env, chain)?;

        if info.is_null() {
            return Ok(info);
        }

        let signatures = env
            .get_field(
                &info,
                jni::jni_str!("signatures"),
                crate::runtime::java::field_signature(SIGNATURES)?.field_signature(),
            )?
            .l()?;
        let signatures = replaced(env, &spoof, signatures)?;
        env.set_field(
            &info,
            jni::jni_str!("signatures"),
            crate::runtime::java::field_signature(SIGNATURES)?.field_signature(),
            JValue::Object(&signatures),
        )?;
        Ok(info)
    })
}

fn hook_signing_info(env: &mut Env, spoof: &std::sync::Arc<Spoof>) -> Result<()> {
    let class = env.find_class(jni::jni_str!("android/content/pm/SigningInfo"))?;

    for name in SIGNING_GETTERS {
        let method = java::declared_method(env, &class, name, &[])?;
        let spoof = std::sync::Arc::clone(spoof);
        java::hook(env, &method, move |env, chain| {
            let signatures = java::proceed(env, chain)?;
            replaced(env, &spoof, signatures)
        })?;
    }

    Ok(())
}

pub fn install(env: &mut Env, source_directory: &str, original_hex: &str) -> Result<()> {
    let original =
        hex_bytes(original_hex).ok_or(Error::NullPtr("the original signature is not hex"))?;
    let patched = File::open(source_directory)
        .ok()
        .map(|mut file| apk_signer::certificates(&mut file))
        .filter(|certificates| !certificates.is_empty())
        .ok_or(Error::NullPtr("the patched APK has no signing certificate"))?;

    if patched.contains(&original) {
        return Ok(());
    }

    let array = signature_array(env, &original)?;
    let spoof = std::sync::Arc::new(Spoof {
        patched,
        original: java::keep(env, array)?,
    });
    hook_signing_info(env, &spoof)?;
    hook_package_info(env, spoof)
}
