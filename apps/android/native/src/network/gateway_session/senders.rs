use crate::runtime::java::GlobalRef;
use astral_core::app;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JClass, JObject};

use crate::runtime::bridge::log;
use crate::runtime::{java, reflection};

use super::HOOKED_SENDERS;
use super::delivery::is_gateway;
use super::voice::is_voice;

fn outgoing_frame<'local>(
    env: &mut Env<'local>,
    chain: &JObject<'local>,
) -> Result<JObject<'local>> {
    let message = java::argument(env, chain, 0)?;

    if message.is_null() || !env.is_instance_of(&message, jni::jni_str!("java/lang/String"))? {
        return java::proceed(env, chain);
    }

    let socket = java::this_object(env, chain)?;
    let voice = is_voice(env, &socket)?;

    if !voice && !is_gateway(env, &socket)? {
        return java::proceed(env, chain);
    }

    let frame = java::text(env, &message)?;

    let processed = if voice {
        app::process_outgoing_voice_gateway(&frame)
    } else {
        app::process_outgoing_gateway(&frame)
    };

    let Some(outgoing) = processed else {
        return java::proceed(env, chain);
    };

    if outgoing.is_empty() {
        return java::boxed_bool(env, true);
    }

    let outgoing = java::string(env, &outgoing)?;

    reflection::proceed_replacing(env, chain, 0, &outgoing)
}

fn text_sender<'local>(
    env: &mut Env<'local>,
    socket_class: &JClass,
) -> Result<Option<JObject<'local>>> {
    let string = env.find_class(jni::jni_str!("java/lang/String"))?;
    let boolean = reflection::primitive(env, "java/lang/Boolean")?;
    let mut found = Vec::new();
    let mut current = Some(crate::runtime::java::typed::<JClass>(
        env.new_local_ref(socket_class)?,
    ));

    while let Some(class) = current {
        for method in reflection::declared_methods(env, &class)? {
            if reflection::is_static(env, &method)? || reflection::is_abstract(env, &method)? {
                continue;
            }

            let parameters = reflection::parameter_types(env, &method)?;
            let returned = reflection::return_type(env, &method)?;

            if parameters.len() == 1
                && reflection::same(env, &parameters[0], &string)?
                && reflection::same(env, &returned, &boolean)?
            {
                found.push(method);
            }
        }

        current = reflection::superclass(env, &class)?;
    }

    Ok((found.len() == 1).then(|| found.remove(0)))
}

pub(super) fn hook_sender(env: &mut Env, socket_class: &JClass) -> Result<Option<GlobalRef>> {
    let Some(sender) = text_sender(env, socket_class)? else {
        let name = reflection::class_name(env, socket_class)?;
        log(&format!(
            "{name} has no single text send method; outgoing gateway frames are not processed"
        ));
        return Ok(None);
    };

    let key = reflection::to_text(env, &sender)?;

    if HOOKED_SENDERS.first(key.clone()) {
        java::hook(env, &sender, outgoing_frame)?;
        log(&format!("Hooked outgoing gateway frames through {key}"));
    }

    Ok(Some(java::keep(env, sender)?))
}
