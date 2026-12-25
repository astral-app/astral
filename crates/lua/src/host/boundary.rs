use std::collections::BTreeMap;
use std::ffi::c_int;
use std::sync::Mutex;

use serde_json::json;

use super::{Plugin, Stage, drawing};
use crate::support::translations::tr_with;

pub const CONSECUTIVE_FAILURES: u32 = 3;

#[derive(Default)]
pub struct Boundary {
    failures: BTreeMap<(String, c_int), u32>,
}

impl Boundary {
    pub const fn new() -> Boundary {
        Boundary {
            failures: BTreeMap::new(),
        }
    }

    pub fn tripped(&self, plugin: &str, reference: c_int) -> bool {
        self.failures
            .get(&(plugin.to_owned(), reference))
            .is_some_and(|failures| *failures >= CONSECUTIVE_FAILURES)
    }

    pub fn record(&mut self, plugin: &str, reference: c_int, succeeded: bool) -> bool {
        let key = (plugin.to_owned(), reference);

        if succeeded {
            self.failures.remove(&key);
            return false;
        }

        let failures = self.failures.entry(key).or_default();
        *failures += 1;
        *failures == CONSECUTIVE_FAILURES
    }

    pub fn forget_reference(&mut self, plugin: &str, reference: c_int) {
        self.failures.remove(&(plugin.to_owned(), reference));
    }

    pub fn forget(&mut self, plugin: &str) {
        self.failures.retain(|(owner, _), _| owner != plugin);
    }
}

static BOUNDARY: Mutex<Boundary> = Mutex::new(Boundary::new());

fn with_boundary<T>(work: impl FnOnce(&mut Boundary) -> T) -> T {
    work(
        &mut BOUNDARY
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    )
}

pub(crate) fn tripped(plugin: *mut Plugin, reference: c_int) -> bool {
    let identifier = unsafe { (*plugin).identifier() };
    with_boundary(|boundary| boundary.tripped(identifier, reference))
}

fn announce(plugin: &Plugin, stage: &str) {
    let title = tr_with(
        "ASTRAL_PLUGIN_PART_TURNED_OFF",
        &[("plugin", plugin.package.name.clone())],
    );
    let content = tr_with(
        "ASTRAL_PLUGIN_PART_TURNED_OFF_DETAIL",
        &[
            ("part", stage.to_owned()),
            ("count", CONSECUTIVE_FAILURES.to_string()),
        ],
    );
    super::platform(super::platform_call::Call::ShowToast {
        toast: 0,
        spec: &json!({"title": title, "content": content}),
    });
    super::developer_log(&format!(
        "{} {stage} turned off after {CONSECUTIVE_FAILURES} errors in a row",
        plugin.identifier()
    ));
}

pub(crate) fn call(
    plugin: *mut Plugin,
    reference: c_int,
    arguments: c_int,
    results: c_int,
    stage: &str,
) -> bool {
    let succeeded = super::call(plugin, arguments, results, stage);
    record(plugin, reference, stage, succeeded);

    succeeded
}

/// Calls like `call`, for a part that runs while Discord draws. A call that goes on after the
/// frame is recorded when it is over.
pub(crate) fn draw(
    plugin: *mut Plugin,
    reference: c_int,
    arguments: c_int,
    part: drawing::Part,
) -> bool {
    let ran = drawing::call(plugin, reference, arguments, part);

    if ran != Stage::Paused {
        record(plugin, reference, part.stage(), ran == Stage::Finished);
    }

    ran != Stage::Failed
}

pub(crate) fn record(plugin: *mut Plugin, reference: c_int, stage: &str, succeeded: bool) {
    let plugin = unsafe { &*plugin };
    let counted = succeeded || plugin.refused;
    let tripped_now =
        with_boundary(|boundary| boundary.record(plugin.identifier(), reference, counted));

    if tripped_now {
        announce(plugin, stage);
    }
}

pub(crate) fn forget_reference(plugin: &str, reference: c_int) {
    with_boundary(|boundary| boundary.forget_reference(plugin, reference));
}

pub(crate) fn forget(plugin: *mut Plugin) {
    let identifier = unsafe { (*plugin).identifier() };
    with_boundary(|boundary| boundary.forget(identifier));
}
