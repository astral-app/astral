use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

use super::{content, intents};
use crate::launch::activities;
use crate::runtime::java;

const ANDROID_12: i32 = 31;
const DISCORD_HOST: &str = "discord.com";
const DOMAIN_STATE_NONE: i32 = 0;
const DOMAIN_VERIFICATION: &str = "domain_verification";
const OPEN_BY_DEFAULT_SETTINGS: &str = "android.settings.APP_OPEN_BY_DEFAULT_SETTINGS";
const APP_SETTINGS: &str = "android.settings.APPLICATION_DETAILS_SETTINGS";

pub fn opens_elsewhere(env: &mut Env) -> Result<bool> {
    if java::sdk_level(env)? < ANDROID_12 {
        return Ok(false);
    }

    let Some(activity) = activities::main(env)? else {
        return Ok(false);
    };

    let manager = intents::system_service(env, &activity, DOMAIN_VERIFICATION)?;

    if manager.is_null() {
        return Ok(false);
    }

    let package = intents::package_name(env, &activity)?;
    let state = env
        .call_method(
            &manager,
            jni::jni_str!("getDomainVerificationUserState"),
            jni::jni_sig!(
                "(Ljava/lang/String;)Landroid/content/pm/verify/domain/DomainVerificationUserState;"
            ),
            &[JValue::Object(&package)],
        )?
        .l()?;

    if state.is_null() {
        return Ok(false);
    }

    let allowed = env
        .call_method(
            &state,
            jni::jni_str!("isLinkHandlingAllowed"),
            jni::jni_sig!("()Z"),
            &[],
        )?
        .z()?;

    Ok(!allowed || discord_host_state(env, &state)? == Some(DOMAIN_STATE_NONE))
}

fn discord_host_state(env: &mut Env, state: &JObject) -> Result<Option<i32>> {
    let hosts = env
        .call_method(
            state,
            jni::jni_str!("getHostToStateMap"),
            jni::jni_sig!("()Ljava/util/Map;"),
            &[],
        )?
        .l()?;
    let host = env.new_string(DISCORD_HOST)?;
    let boxed = env
        .call_method(
            &hosts,
            jni::jni_str!("get"),
            jni::jni_sig!("(Ljava/lang/Object;)Ljava/lang/Object;"),
            &[JValue::Object(&host)],
        )?
        .l()?;

    if boxed.is_null() {
        return Ok(None);
    }

    env.call_method(&boxed, jni::jni_str!("intValue"), jni::jni_sig!("()I"), &[])?
        .i()
        .map(Some)
}

pub fn open_settings(env: &mut Env) -> Result<()> {
    java::on_main(env, |env| {
        let Some(activity) = activities::main(env)? else {
            return Ok(());
        };

        if java::attempt(env, |env| open(env, &activity, OPEN_BY_DEFAULT_SETTINGS)).is_some() {
            return Ok(());
        }

        open(env, &activity, APP_SETTINGS)
    })
}

fn open(env: &mut Env, activity: &JObject, action: &str) -> Result<()> {
    let intent = intents::new(env, action)?;
    let package = intents::package_name(env, activity)?;
    let package = java::text(env, &package)?;
    let uri = content::parse_uri(env, &format!("package:{package}"))?;
    env.call_method(
        &intent,
        jni::jni_str!("setData"),
        jni::jni_sig!("(Landroid/net/Uri;)Landroid/content/Intent;"),
        &[JValue::Object(&uri)],
    )?;

    intents::start(env, activity, &intent)
}
