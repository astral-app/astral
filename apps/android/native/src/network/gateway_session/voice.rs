use std::sync::Mutex;

use jni::Env;
use jni::errors::Result;
use crate::runtime::java::GlobalRef;
use jni::objects::{JObject};

const VOICE_HOST_SUFFIX: &str = ".discord.media";
const MAX_VOICE_SOCKETS: usize = 4;

static VOICE_SOCKETS: Mutex<Vec<GlobalRef>> = Mutex::new(Vec::new());

fn voice_sockets() -> std::sync::MutexGuard<'static, Vec<GlobalRef>> {
    VOICE_SOCKETS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) fn is_voice_request(described: &str) -> bool {
    described
        .split("://")
        .nth(1)
        .and_then(|rest| rest.split(['/', '?', ':', ',', ' ']).next())
        .is_some_and(|host| host.ends_with(VOICE_HOST_SUFFIX))
}

pub(super) fn remember_voice(env: &mut Env, socket: &JObject) -> Result<()> {
    let socket = crate::runtime::java::keep(env, socket)?;
    let mut sockets = voice_sockets();

    if sockets.len() >= MAX_VOICE_SOCKETS {
        sockets.remove(0);
    }

    sockets.push(socket);

    Ok(())
}

pub(super) fn is_voice(env: &mut Env, candidate: &JObject) -> Result<bool> {
    if candidate.is_null() {
        return Ok(false);
    }

    let sockets = voice_sockets().clone();

    for socket in &sockets {
        if env.is_same_object(socket.as_obj(), candidate)? {
            return Ok(true);
        }
    }

    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::is_voice_request;

    #[test]
    fn voice_servers_are_recognised_by_host() {
        assert!(is_voice_request(
            "Request{method=GET, url=wss://c-ams12-1a2b.discord.media/?v=8}"
        ));
        assert!(!is_voice_request(
            "Request{method=GET, url=wss://gateway.discord.gg/?v=9}"
        ));
        assert!(!is_voice_request(
            "Request{method=GET, url=https://example.com/discord.media}"
        ));
    }
}
