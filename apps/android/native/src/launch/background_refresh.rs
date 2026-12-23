use jni::Env;
use jni::errors::Result;

use crate::runtime::java;

const BACKGROUND_SYNC_SERVICE: &str = "com.discord.nativeapp.modules.BackgroundSyncService";

pub fn install(env: &mut Env) -> Result<()> {
    let service = env.find_class(jni::jni_str!("android/app/Service"))?;
    let create = java::declared_method(env, &service, "onCreate", &[])?;

    java::hook(env, &create, |env, chain| {
        let service = java::this_object(env, chain)?;
        let name = java::class_name(env, &service)?;

        if name == BACKGROUND_SYNC_SERVICE {
            astral_core::app::background::refresh(|| {});
        }

        java::proceed(env, chain)
    })
}
