use astral_core::support::locale_format::{DayClock, set_phone_clock};
use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

pub(super) fn shows_24_hours(env: &mut Env, context: &JObject) -> Result<bool> {
    env.call_static_method(
        jni::jni_str!("android/text/format/DateFormat"),
        jni::jni_str!("is24HourFormat"),
        jni::jni_sig!("(Landroid/content/Context;)Z"),
        &[JValue::Object(context)],
    )?
    .z()
}

pub fn read(env: &mut Env, context: &JObject) -> Result<()> {
    set_phone_clock(if shows_24_hours(env, context)? {
        DayClock::TwentyFourHours
    } else {
        DayClock::TwelveHours
    });

    Ok(())
}
