use std::sync::Mutex;

use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;

const VOICE_HOST_SUFFIX: &str = ".discord.media";
const MAX_VOICE_SOCKETS: usize = 4;

struct VoiceSocket(Weak<AnyObject>);

unsafe impl Send for VoiceSocket {}

static VOICE_SOCKETS: Mutex<Vec<VoiceSocket>> = Mutex::new(Vec::new());

pub(super) fn is_voice_host(host: &str) -> bool {
    host.ends_with(VOICE_HOST_SUFFIX)
}

pub(super) fn remember_voice_task(task: &Retained<AnyObject>) {
    let Ok(mut sockets) = VOICE_SOCKETS.lock() else {
        return;
    };

    sockets.retain(|socket| socket.0.load().is_some());

    if sockets.len() >= MAX_VOICE_SOCKETS {
        sockets.remove(0);
    }

    sockets.push(VoiceSocket(Weak::from_retained(task)));
}

pub(super) fn is_voice_task(task: *mut AnyObject) -> bool {
    if task.is_null() {
        return false;
    }

    VOICE_SOCKETS.lock().is_ok_and(|sockets| {
        sockets.iter().any(|socket| {
            socket
                .0
                .load()
                .is_some_and(|loaded| Retained::as_ptr(&loaded).cast_mut() == task)
        })
    })
}
