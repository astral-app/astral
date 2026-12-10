use std::fs::File;

use jni::JNIEnv;
use jni::errors::{Error, Result};
use jni::objects::{GlobalRef, JByteArray, JClass, JObject, JObjectArray, JValue};

use crate::runtime::{apk_signer, java};

const SIGNATURE: &str = "android/content/pm/Signature";
const SIGNATURES: &str = "[Landroid/content/pm/Signature;";
const SIGNING_GETTERS: [&str; 2] = ["getApkContentsSigners", "getSigningCertificateHistory"];

struct Spoof {
    patched: Vec<u8>,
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
    env: &mut JNIEnv<'local>,
    certificate: &[u8],
) -> Result<JObjectArray<'local>> {
    let bytes = env.byte_array_from_slice(certificate)?;
    let signature = env.new_object(SIGNATURE, "([B)V", &[JValue::Object(&bytes)])?;
    env.new_object_array(1, SIGNATURE, &signature)
}

fn holds_patched(env: &mut JNIEnv, signatures: &JObject, patched: &[u8]) -> Result<bool> {
    if signatures.is_null() {
        return Ok(false);
    }

    let array = JObjectArray::from(env.new_local_ref(signatures)?);

    for index in 0..env.get_array_length(&array)? {
        let signature = env.get_object_array_element(&array, index)?;
        let bytes = JByteArray::from(
            env.call_method(&signature, "toByteArray", "()[B", &[])?
                .l()?,
        );

        if env.convert_byte_array(&bytes)? == patched {
            return Ok(true);
        }
    }

    Ok(false)
}

fn replaced<'local>(
    env: &mut JNIEnv<'local>,
    spoof: &Spoof,
    signatures: JObject<'local>,
) -> Result<JObject<'local>> {
    if holds_patched(env, &signatures, &spoof.patched)? {
        return env.new_local_ref(spoof.original.as_obj());
    }

    Ok(signatures)
}

fn hook_package_info(env: &mut JNIEnv, spoof: std::sync::Arc<Spoof>) -> Result<()> {
    let creator = env
        .get_static_field(
            "android/content/pm/PackageInfo",
            "CREATOR",
            "Landroid/os/Parcelable$Creator;",
        )?
        .l()?;
    let class = JClass::from(
        env.call_method(&creator, "getClass", "()Ljava/lang/Class;", &[])?
            .l()?,
    );
    let parcel = env.find_class("android/os/Parcel")?;
    let method = java::declared_method(env, &class, "createFromParcel", &[&parcel])?;
    java::hook(env, &method, move |env, chain| {
        let info = java::proceed(env, chain)?;

        if info.is_null() {
            return Ok(info);
        }

        let signatures = env.get_field(&info, "signatures", SIGNATURES)?.l()?;
        let signatures = replaced(env, &spoof, signatures)?;
        env.set_field(&info, "signatures", SIGNATURES, JValue::Object(&signatures))?;
        Ok(info)
    })
}

fn hook_signing_info(env: &mut JNIEnv, spoof: &std::sync::Arc<Spoof>) -> Result<()> {
    let class = env.find_class("android/content/pm/SigningInfo")?;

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

pub fn install(env: &mut JNIEnv, source_directory: &str, original_hex: &str) -> Result<()> {
    let original =
        hex_bytes(original_hex).ok_or(Error::NullPtr("the original signature is not hex"))?;
    let patched = File::open(source_directory)
        .ok()
        .and_then(|mut file| apk_signer::certificate(&mut file))
        .ok_or(Error::NullPtr("the patched APK has no signing certificate"))?;

    if patched == original {
        return Ok(());
    }

    let array = signature_array(env, &original)?;
    let spoof = std::sync::Arc::new(Spoof {
        patched,
        original: env.new_global_ref(array)?,
    });
    hook_signing_info(env, &spoof)?;
    hook_package_info(env, spoof)
}
