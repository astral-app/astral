use crate::runtime::java::GlobalRef;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JClass, JObject};

use crate::phoenix::classes::local;
use crate::runtime::{java, reflection};

use super::delivery::{opened, prepare_stream};
use super::listeners::hook_listener;
use super::senders::hook_sender;
use super::voice::{is_voice_request, remember_voice};

pub(super) fn opened_socket<'local>(
    env: &mut Env<'local>,
    chain: &JObject<'local>,
    socket_type: &GlobalRef,
) -> Result<JObject<'local>> {
    let listener = java::argument(env, chain, 1)?;

    if !listener.is_null() {
        let listener_class = reflection::class_of(env, &listener)?;
        let socket_type = local(env, socket_type)?;
        let hooked = hook_listener(env, &listener_class, &socket_type);
        java::log_failure(env, "hook a WebSocket listener", hooked);
    }

    let request = java::argument(env, chain, 0)?;
    let described = reflection::to_text(env, &request)?;
    let gateway = !listener.is_null() && described.contains("://gateway");
    let voice = !listener.is_null() && is_voice_request(&described);

    let uncompressed = if gateway {
        prepare_stream(env, &listener, &described)?
    } else {
        false
    };

    let socket = java::proceed(env, chain)?;

    if !socket.is_null() && voice {
        let followed = (|| {
            let socket_class = reflection::class_of(env, &socket)?;
            hook_sender(env, &socket_class)?;
            remember_voice(env, &socket)
        })();
        java::log_failure(env, "follow a voice gateway socket", followed);
    }

    if socket.is_null() || !gateway {
        return Ok(socket);
    }

    let followed = (|| {
        let socket_class = reflection::class_of(env, &socket)?;
        let sender = hook_sender(env, &socket_class)?;
        opened(env, &socket, &listener, uncompressed, sender)
    })();
    java::log_failure(env, "follow the gateway socket", followed);

    Ok(socket)
}

pub(super) fn opener<'local>(
    env: &mut Env<'local>,
    client: &JClass,
    request: &JClass,
) -> Result<JObject<'local>> {
    let void = reflection::primitive(env, "java/lang/Void")?;
    let mut openers = Vec::new();

    for method in reflection::declared_methods(env, client)? {
        if reflection::is_static(env, &method)? {
            continue;
        }

        let parameters = reflection::parameter_types(env, &method)?;
        let returned = reflection::return_type(env, &method)?;

        if parameters.len() == 2
            && reflection::same(env, &parameters[0], request)?
            && !reflection::is_primitive(env, &parameters[1])?
            && !reflection::same(env, &returned, &void)?
        {
            openers.push(method);
        }
    }

    if openers.len() != 1 {
        let name = reflection::class_name(env, client)?;
        return Err(reflection::missing(&format!(
            "{name} has {} WebSocket openers; expected one",
            openers.len()
        )));
    }

    Ok(openers.remove(0))
}
