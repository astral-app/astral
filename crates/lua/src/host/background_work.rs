use core::ffi::c_int;

use crate::api::Type;
use crate::enums::BackgroundWork;
use crate::handle::Lua;
use crate::host::api::Outcome;
use crate::plugins::capability::Capability;

use super::platform_call::Call;
use super::ui::letters;
use super::{Callback, Plugin, lock, next_request, platform_flag, running_callback, take_callback};

const MAX_WORKS: usize = 4;
const MAX_TITLE: usize = 128;
const MAX_SUBTITLE: usize = 256;
const PERMILLE: f64 = 1000.0;

pub struct BackgroundJob {
    title: String,
    start: Option<Callback>,
    stopped: Option<Callback>,
}

impl BackgroundJob {
    pub fn references(&self) -> impl Iterator<Item = c_int> + use<> {
        [&self.start, &self.stopped]
            .map(|callback| callback.as_ref().map(|callback| callback.reference))
            .into_iter()
            .flatten()
    }
}

fn me(lua: &Lua) -> &'static mut Plugin {
    unsafe { &mut *super::plugin_of(lua) }
}

pub fn continue_work(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    lua.require_permission(Capability::Background)?;
    let title = lua.check_text(1)?;
    lua.check_type(2, Type::Function)?;

    if title.trim().is_empty() || letters(title.as_bytes()) > MAX_TITLE {
        return Err(format!(
            "astral.background.continue: title is 1 to {MAX_TITLE} characters"
        ));
    }

    let has_stopped = !lua.is_none_or_nil(3);

    if has_stopped {
        lua.check_type(3, Type::Function)?;
    }

    if plugin.background_works.len() >= MAX_WORKS {
        return Err(format!(
            "astral.background.continue: at most {MAX_WORKS} jobs run at once"
        ));
    }

    let request = next_request();

    let job = BackgroundJob {
        title: title.clone(),
        start: Some(Callback::at(lua, plugin, 2)),
        stopped: has_stopped.then(|| Callback::at(lua, plugin, 3)),
    };

    plugin.background_works.insert(request, job);

    if !platform_flag(Call::ContinueWork {
        request,
        title: &title,
    }) {
        crate::support::executor::spawn(move || started(request, BackgroundWork::None));
    }

    lua.push_integer(request as i64);

    Ok(1)
}

pub fn progress(lua: &mut Lua) -> Outcome {
    let plugin = me(lua);
    lua.require_permission(Capability::Background)?;
    let token = lua.check_integer(1)?;
    lua.check_type(2, Type::Number)?;
    let fraction = lua.to_number(2);
    let subtitle = lua.opt_text(3, "")?;

    if !fraction.is_finite() {
        return Err("astral.background.progress: fraction is a number from 0 to 1".into());
    }

    if letters(subtitle.as_bytes()) > MAX_SUBTITLE {
        return Err(format!(
            "astral.background.progress: subtitle is at most {MAX_SUBTITLE} characters"
        ));
    }

    let found = u64::try_from(token)
        .ok()
        .and_then(|token| Some((token, plugin.background_works.get(&token)?)));

    if let Some((request, job)) = found {
        platform_flag(Call::ReportWork {
            request,
            title: &job.title,
            permille: (fraction.clamp(0.0, 1.0) * PERMILLE) as i64,
            subtitle: &subtitle,
        });
    }

    lua.push_bool(found.is_some());

    Ok(1)
}

pub fn finish(lua: &mut Lua, request: u64, success: bool) -> bool {
    let plugin = me(lua);

    let Some(job) = plugin.background_works.remove(&request) else {
        return false;
    };

    for reference in job.references() {
        lua.release(reference);
    }

    platform_flag(Call::EndWork { request, success });

    true
}

pub fn started(request: u64, kind: BackgroundWork) {
    let _held = lock();

    let Some((plugin, callback)) = take_callback(|plugin| {
        plugin
            .background_works
            .get_mut(&request)
            .and_then(|job| job.start.take())
    }) else {
        return;
    };

    let Some(mut lua) = running_callback(plugin, callback.reference, true) else {
        return;
    };

    lua.push_str(kind.value());
    lua.push_integer(request as i64);
    callback.call_or_stop(plugin, 2, 0, "background job");
}

pub fn stopped(request: u64) {
    let _held = lock();

    let Some((plugin, job)) = super::plugins().into_iter().find_map(|plugin| {
        let job = unsafe { &mut *plugin }.background_works.remove(&request)?;
        Some((plugin, job))
    }) else {
        return;
    };

    let Some(mut lua) = (unsafe { &*plugin }).lua() else {
        return;
    };

    if let Some(unused) = job.start {
        lua.release(unused.reference);
    }

    let Some(callback) = job.stopped else {
        return;
    };

    let Some(mut lua) = running_callback(plugin, callback.reference, true) else {
        return;
    };

    lua.push_integer(request as i64);
    callback.call_or_stop(plugin, 1, 0, "background job stop");
}
