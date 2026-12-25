use astral_core::app;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

const NORMAL_SPEED: f32 = 1.0;

fn animator_scale(env: &mut Env, context: &JObject) -> Result<f32> {
    let resolver = env
        .call_method(
            context,
            jni::jni_str!("getContentResolver"),
            jni::jni_sig!("()Landroid/content/ContentResolver;"),
            &[],
        )?
        .l()?;
    let setting = JObject::from(env.new_string("animator_duration_scale")?);

    env.call_static_method(
        jni::jni_str!("android/provider/Settings$Global"),
        jni::jni_str!("getFloat"),
        jni::jni_sig!("(Landroid/content/ContentResolver;Ljava/lang/String;F)F"),
        &[
            JValue::Object(&resolver),
            JValue::Object(&setting),
            JValue::Float(NORMAL_SPEED),
        ],
    )?
    .f()
}

pub fn read(env: &mut Env, context: &JObject) -> Result<()> {
    let scale = animator_scale(env, context)?;
    app::set_reduced_motion(scale == 0.0);

    Ok(())
}
