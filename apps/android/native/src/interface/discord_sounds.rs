use std::collections::BTreeMap;
use std::sync::Mutex;

use astral_core::app;
use jni::JNIEnv;
use jni::errors::Result;
use jni::objects::JObject;

use crate::runtime::java;

const SOUND_MANAGER: &str = "com.discord.sounds.SoundManagerModule";

static PREPARED: Mutex<BTreeMap<i32, String>> = Mutex::new(BTreeMap::new());

fn prepared() -> std::sync::MutexGuard<'static, BTreeMap<i32, String>> {
    PREPARED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn integer(env: &mut JNIEnv, value: &JObject) -> Result<i32> {
    env.call_method(value, "intValue", "()I", &[])?.i()
}

fn remember<'local>(env: &mut JNIEnv<'local>, chain: &JObject<'local>) -> Result<JObject<'local>> {
    let name = java::argument(env, chain, 0)?;
    let name = java::text(env, &name)?;
    let key = java::argument(env, chain, 2)?;
    let key = integer(env, &key)?;
    prepared().insert(key, name);

    java::proceed(env, chain)
}

fn play_unless_silenced<'local>(
    env: &mut JNIEnv<'local>,
    chain: &JObject<'local>,
) -> Result<JObject<'local>> {
    let key = java::argument(env, chain, 0)?;
    let key = integer(env, &key)?;
    let sound = prepared().get(&key).cloned();

    if sound.is_some_and(|sound| app::discord_sound_silenced(&sound)) {
        return Ok(JObject::null());
    }

    java::proceed(env, chain)
}

fn forget<'local>(env: &mut JNIEnv<'local>, chain: &JObject<'local>) -> Result<JObject<'local>> {
    let key = java::argument(env, chain, 0)?;
    let key = integer(env, &key)?;
    prepared().remove(&key);

    java::proceed(env, chain)
}

pub fn install(env: &mut JNIEnv) -> Result<()> {
    let Some(manager) = java::discord_class(env, SOUND_MANAGER, false)? else {
        return Ok(());
    };

    for (name, method) in
        java::declared_methods_named(env, &manager, &["prepare", "play", "release"])?
    {
        match name.as_str() {
            "prepare" => java::hook(env, &method, remember)?,
            "play" => java::hook(env, &method, play_unless_silenced)?,
            _ => java::hook(env, &method, forget)?,
        }
    }

    Ok(())
}
