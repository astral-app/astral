use jni::Env;
use jni::errors::Result;
use jni::objects::{JByteArray, JObject, JValue};

use crate::{host::content, runtime::java};

const PREFERENCES: &str = "astral.plugin-secrets";
const KEY_ALIAS: &str = "astral-plugin-secrets";
const KEYSTORE: &str = "AndroidKeyStore";
const TRANSFORMATION: &str = "AES/GCM/NoPadding";
const IV_LENGTH: i32 = 12;
const TAG_BITS: i32 = 128;
const BASE64_NO_WRAP: i32 = 2;
const PURPOSE_ENCRYPT_DECRYPT: i32 = 1 | 2;
const ENCRYPT_MODE: i32 = 1;
const DECRYPT_MODE: i32 = 2;

fn key<'local>(env: &mut Env<'local>) -> Result<JObject<'local>> {
    let keystore = env.new_string(KEYSTORE)?;
    let store = env
        .call_static_method(
            jni::jni_str!("java/security/KeyStore"),
            jni::jni_str!("getInstance"),
            jni::jni_sig!("(Ljava/lang/String;)Ljava/security/KeyStore;"),
            &[JValue::Object(&keystore)],
        )?
        .l()?;
    env.call_method(
        &store,
        jni::jni_str!("load"),
        jni::jni_sig!("(Ljava/security/KeyStore$LoadStoreParameter;)V"),
        &[JValue::Object(&JObject::null())],
    )?;
    let alias = env.new_string(KEY_ALIAS)?;
    let existing = env
        .call_method(
            &store,
            jni::jni_str!("getKey"),
            jni::jni_sig!("(Ljava/lang/String;[C)Ljava/security/Key;"),
            &[JValue::Object(&alias), JValue::Object(&JObject::null())],
        )?
        .l()?;

    if !existing.is_null() {
        return Ok(existing);
    }

    let algorithm = env.new_string("AES")?;
    let generator = env
        .call_static_method(
            jni::jni_str!("javax/crypto/KeyGenerator"),
            jni::jni_str!("getInstance"),
            jni::jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Ljavax/crypto/KeyGenerator;"),
            &[JValue::Object(&algorithm), JValue::Object(&keystore)],
        )?
        .l()?;
    let builder = env.new_object(
        jni::jni_str!("android/security/keystore/KeyGenParameterSpec$Builder"),
        jni::jni_sig!("(Ljava/lang/String;I)V"),
        &[JValue::Object(&alias), JValue::Int(PURPOSE_ENCRYPT_DECRYPT)],
    )?;
    let modes = content::strings(env, &["GCM"])?;
    env.call_method(
        &builder,
        jni::jni_str!("setBlockModes"),
        jni::jni_sig!(
            "([Ljava/lang/String;)Landroid/security/keystore/KeyGenParameterSpec$Builder;"
        ),
        &[JValue::Object(&modes)],
    )?;
    let paddings = content::strings(env, &["NoPadding"])?;
    env.call_method(
        &builder,
        jni::jni_str!("setEncryptionPaddings"),
        jni::jni_sig!(
            "([Ljava/lang/String;)Landroid/security/keystore/KeyGenParameterSpec$Builder;"
        ),
        &[JValue::Object(&paddings)],
    )?;
    let spec = env
        .call_method(
            &builder,
            jni::jni_str!("build"),
            jni::jni_sig!("()Landroid/security/keystore/KeyGenParameterSpec;"),
            &[],
        )?
        .l()?;
    env.call_method(
        &generator,
        jni::jni_str!("init"),
        jni::jni_sig!("(Ljava/security/spec/AlgorithmParameterSpec;)V"),
        &[JValue::Object(&spec)],
    )?;

    env.call_method(
        &generator,
        jni::jni_str!("generateKey"),
        jni::jni_sig!("()Ljavax/crypto/SecretKey;"),
        &[],
    )?
    .l()
}

fn cipher<'local>(env: &mut Env<'local>) -> Result<JObject<'local>> {
    let transformation = env.new_string(TRANSFORMATION)?;

    env.call_static_method(
        jni::jni_str!("javax/crypto/Cipher"),
        jni::jni_str!("getInstance"),
        jni::jni_sig!("(Ljava/lang/String;)Ljavax/crypto/Cipher;"),
        &[JValue::Object(&transformation)],
    )?
    .l()
}

fn base64_decode(env: &mut Env, text: &str) -> Result<Vec<u8>> {
    let text = env.new_string(text)?;
    let bytes = env
        .call_static_method(
            jni::jni_str!("android/util/Base64"),
            jni::jni_str!("decode"),
            jni::jni_sig!("(Ljava/lang/String;I)[B"),
            &[JValue::Object(&text), JValue::Int(BASE64_NO_WRAP)],
        )?
        .l()?;

    env.convert_byte_array(crate::runtime::java::typed::<JByteArray>(bytes))
}

fn base64_encode(env: &mut Env, bytes: &[u8]) -> Result<String> {
    let bytes = env.byte_array_from_slice(bytes)?;
    let text = env
        .call_static_method(
            jni::jni_str!("android/util/Base64"),
            jni::jni_str!("encodeToString"),
            jni::jni_sig!("([BI)Ljava/lang/String;"),
            &[JValue::Object(&bytes), JValue::Int(BASE64_NO_WRAP)],
        )?
        .l()?;

    java::text(env, &text)
}

fn open(env: &mut Env, sealed: &str) -> Result<String> {
    let bytes = base64_decode(env, sealed)?;
    let array = env.byte_array_from_slice(&bytes)?;
    let cipher = cipher(env)?;
    let key = key(env)?;
    let parameters = env.new_object(
        jni::jni_str!("javax/crypto/spec/GCMParameterSpec"),
        jni::jni_sig!("(I[BII)V"),
        &[
            JValue::Int(TAG_BITS),
            JValue::Object(&array),
            JValue::Int(0),
            JValue::Int(IV_LENGTH),
        ],
    )?;
    env.call_method(
        &cipher,
        jni::jni_str!("init"),
        jni::jni_sig!("(ILjava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;)V"),
        &[
            JValue::Int(DECRYPT_MODE),
            JValue::Object(&key),
            JValue::Object(&parameters),
        ],
    )?;
    let length = i32::try_from(bytes.len()).unwrap_or(i32::MAX) - IV_LENGTH;
    let plain = env
        .call_method(
            &cipher,
            jni::jni_str!("doFinal"),
            jni::jni_sig!("([BII)[B"),
            &[
                JValue::Object(&array),
                JValue::Int(IV_LENGTH),
                JValue::Int(length),
            ],
        )?
        .l()?;
    let plain = env.convert_byte_array(crate::runtime::java::typed::<JByteArray>(plain))?;

    Ok(String::from_utf8_lossy(&plain).into_owned())
}

fn seal(env: &mut Env, value: &str) -> Result<String> {
    let cipher = cipher(env)?;
    let key = key(env)?;
    env.call_method(
        &cipher,
        jni::jni_str!("init"),
        jni::jni_sig!("(ILjava/security/Key;)V"),
        &[JValue::Int(ENCRYPT_MODE), JValue::Object(&key)],
    )?;
    let iv = env
        .call_method(&cipher, jni::jni_str!("getIV"), jni::jni_sig!("()[B"), &[])?
        .l()?;
    let mut sealed = env.convert_byte_array(crate::runtime::java::typed::<JByteArray>(iv))?;
    let plain = env.byte_array_from_slice(value.as_bytes())?;
    let encrypted = env
        .call_method(
            &cipher,
            jni::jni_str!("doFinal"),
            jni::jni_sig!("([B)[B"),
            &[JValue::Object(&plain)],
        )?
        .l()?;
    sealed.extend(env.convert_byte_array(crate::runtime::java::typed::<JByteArray>(encrypted))?);

    base64_encode(env, &sealed)
}

pub fn read(env: &mut Env, name: &str) -> Option<String> {
    java::attempt(env, |env| {
        let context = content::application(env)?;
        let preferences = content::preferences(env, &context, PREFERENCES)?;

        match content::preference(env, &preferences, name)? {
            Some(sealed) => open(env, &sealed).map(Some),
            None => Ok(None),
        }
    })
    .flatten()
}

pub fn write(env: &mut Env, name: &str, value: &str) -> bool {
    java::attempt(env, |env| {
        let context = content::application(env)?;
        let preferences = content::preferences(env, &context, PREFERENCES)?;

        if value.is_empty() {
            return content::edit_preference(env, &preferences, name, None);
        }

        let sealed = seal(env, value)?;
        content::edit_preference(env, &preferences, name, Some(&sealed))
    })
    .unwrap_or(false)
}
