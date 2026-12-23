use std::ffi::c_int;

use crate::api::TFUNCTION;
use crate::handle::Lua;
use crate::host::Plugin;
use crate::host::api::Outcome;
use crate::host::permission_prompt::{self, Decision};
use crate::host::platform_call::Call;
use crate::plugins::capability::Capability;

pub const MAX_BYTES: usize = 4 << 20;
pub const TOO_LARGE: &str = "the capture exceeds 4 MiB";
const DEFAULT_SIDE: i64 = 2048;
const SIDES: std::ops::RangeInclusive<i64> = 64..=4096;
const DEFAULT_SECONDS: i64 = 30;
const SECONDS: std::ops::RangeInclusive<i64> = 1..=120;

pub struct Captured<'a> {
    pub data: &'a [u8],
    pub format: &'a str,
    pub width: i64,
    pub height: i64,
    pub duration_ms: i64,
}

fn me(lua: &Lua) -> &'static mut Plugin {
    unsafe { &mut *super::plugin_of(lua.as_ptr()) }
}

fn whole_option(lua: &mut Lua, name: &str, fallback: i64) -> i64 {
    lua.get_field(1, name);
    let value = lua.integer(-1).unwrap_or(fallback);
    lua.pop(1);

    value
}

fn begin(
    lua: &mut Lua,
    name: &str,
    decision: Decision,
    call: impl FnOnce(u64) -> Call<'static> + Send + 'static,
) -> Outcome {
    let request = super::next_request();
    let plugin = me(lua);
    let callback = super::Callback::at(lua, plugin, 2);
    plugin.captures.insert(request, callback);
    let problem = if decision == Decision::Ask {
        let held = permission_prompt::hold(me(lua), request, move |allowed| {
            if !allowed {
                complete(request, Err("denied"));
            } else if !super::platform_flag(call(request)) {
                complete(request, Err("unavailable"));
            }
        });

        (!held).then_some("too many requests wait for a permission")
    } else {
        (!super::platform_flag(call(request))).then_some("unavailable on this device")
    };

    if let Some(problem) = problem {
        if let Some(callback) = me(lua).captures.remove(&request) {
            lua.release(callback.reference);
        }

        return Err(format!("{name}: {problem}"));
    }

    lua.push_integer(request as i64);

    Ok(1)
}

pub fn photo(lua: &mut Lua) -> Outcome {
    let decision = lua.require_declared(Capability::Camera)?;
    lua.check_type(1, crate::api::TTABLE)?;
    lua.check_type(2, TFUNCTION)?;
    lua.get_field(1, "facing");
    let facing = lua.opt_text(-1, "back");
    lua.pop(1);
    let front = match facing?.as_str() {
        "front" => true,
        "back" => false,
        _ => return Err("astral.camera.capture: facing is \"front\" or \"back\"".into()),
    };
    let max_side = whole_option(lua, "max_size", DEFAULT_SIDE);

    if !SIDES.contains(&max_side) {
        return Err("astral.camera.capture: max_size is 64 to 4096 pixels".into());
    }

    begin(lua, "astral.camera.capture", decision, move |request| {
        Call::CapturePhoto {
            request,
            front,
            max_side,
        }
    })
}

pub fn record(lua: &mut Lua) -> Outcome {
    let decision = lua.require_declared(Capability::Microphone)?;
    lua.check_type(1, crate::api::TTABLE)?;
    lua.check_type(2, TFUNCTION)?;
    let seconds = whole_option(lua, "seconds", DEFAULT_SECONDS);

    if !SECONDS.contains(&seconds) {
        return Err("astral.microphone.record: seconds is 1 to 120".into());
    }

    begin(lua, "astral.microphone.record", decision, move |request| {
        Call::RecordAudio { request, seconds }
    })
}

pub fn stop_recording(lua: &mut Lua) -> Outcome {
    lua.require_declared(Capability::Microphone)?;
    let request = u64::try_from(lua.check_integer(1)?).unwrap_or(0);
    let known = me(lua).captures.contains_key(&request);

    if known {
        super::platform(Call::StopRecording { request });
    }

    lua.push_bool(known);

    Ok(1)
}

pub fn cancel_all(captures: std::collections::BTreeMap<u64, super::Callback>) -> Vec<c_int> {
    captures
        .into_iter()
        .map(|(request, callback)| {
            super::platform(Call::CancelCapture { request });
            callback.reference
        })
        .collect()
}

fn push(lua: &mut Lua, captured: &Captured) {
    lua.create_table(0, 4);
    lua.push_bytes(captured.data);
    lua.set_field(-2, "data");
    lua.set_text("format", captured.format);

    for (name, value) in [
        ("width", captured.width),
        ("height", captured.height),
        ("duration_ms", captured.duration_ms),
    ] {
        if value > 0 {
            lua.push_integer(value);
            lua.set_field(-2, name);
        }
    }
}

pub fn complete(request: u64, outcome: Result<Captured, &str>) {
    let _held = super::lock();

    let Some((plugin, callback)) = super::take_callback(|plugin| plugin.captures.remove(&request))
    else {
        return;
    };

    let Some(mut lua) = super::running_callback(plugin, callback.reference, true) else {
        return;
    };

    let outcome = outcome.and_then(|captured| {
        if captured.data.len() > MAX_BYTES {
            Err(TOO_LARGE)
        } else {
            Ok(captured)
        }
    });

    let arguments = match outcome {
        Ok(captured) => {
            push(&mut lua, &captured);
            1
        }
        Err(reason) => {
            lua.push_nil();
            lua.push_bytes(reason.as_bytes());
            2
        }
    };

    callback.call_or_stop(plugin, arguments, 0, "capture callback");
}
