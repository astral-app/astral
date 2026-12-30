use core::ffi::c_int;
use std::rc::Rc;

use astral_pluto_vm::chunk_id;

use super::api::Outcome;
use super::{Plugin, plugin_of};
use crate::handle::Lua;

const MAX_FRAMES: c_int = 12;
const MAX_STEPS: usize = 3;
const STEP: &str = ", from ";
const OWN_CHUNKS: [&str; 2] = ["astral", "astral.type_checks"];

/// Where work that runs later was started, such as `astral.example:12, from astral.example:4`.
pub type Started = Rc<str>;

/// A function a plugin gave to work that answers later.
#[derive(Clone)]
pub struct Callback {
    pub reference: c_int,
    pub started: Option<Started>,
}

impl Callback {
    /// Keeps the function at `index` with the line that is running.
    pub fn at(lua: &mut Lua, plugin: &Plugin, index: c_int) -> Callback {
        Callback {
            started: here(lua, plugin),
            reference: lua.reference_at(index),
        }
    }

    pub(crate) fn call_or_stop(
        &self,
        plugin: *mut Plugin,
        arguments: c_int,
        results: c_int,
        stage: &str,
    ) -> bool {
        if super::call_started(plugin, self.started.as_ref(), arguments, results, stage) {
            return true;
        }

        super::callback_failed(plugin);

        false
    }
}

pub(super) fn running_line(lua: &mut Lua) -> Option<String> {
    for level in 0..MAX_FRAMES {
        let frame = lua.frame(level)?;

        let Some(info) = lua.frame_info(frame).filter(|info| info.current_line > 0) else {
            continue;
        };

        let source = chunk_id(&info.source);

        if !OWN_CHUNKS.contains(&source.as_str()) {
            return Some(format!("{source}:{}", info.current_line));
        }
    }

    None
}

fn joined(line: &str, outer: &str) -> Started {
    let steps = std::iter::once(line)
        .chain(outer.split(STEP).filter(|step| *step != line))
        .take(MAX_STEPS)
        .collect::<Vec<_>>();

    steps.join(STEP).into()
}

/// The plugin line that is running, and what started the work it is part of.
pub fn here(lua: &mut Lua, plugin: &Plugin) -> Option<Started> {
    match (running_line(lua), &plugin.started) {
        (Some(line), Some(outer)) => Some(joined(&line, outer)),
        (Some(line), None) => Some(line.into()),
        (None, outer) => outer.clone(),
    }
}

pub fn enter_task(lua: &mut Lua) -> Outcome {
    let plugin = unsafe { &mut *plugin_of(lua) };
    let started = here(lua, plugin);
    let outer = core::mem::replace(&mut plugin.started, started);
    lua.push_optional(outer.as_deref());

    Ok(1)
}

pub fn leave_task(lua: &mut Lua) -> Outcome {
    let plugin = unsafe { &mut *plugin_of(lua) };
    plugin.started = lua.text(1).map(Started::from);

    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::joined;

    #[test]
    fn keeps_the_newest_steps_and_each_line_once() {
        assert_eq!(&*joined("a:1", "b:2"), "a:1, from b:2");
        assert_eq!(&*joined("a:1", "a:1"), "a:1");
        assert_eq!(&*joined("a:1", "b:2, from a:1"), "a:1, from b:2");
        assert_eq!(
            &*joined("d:4", "c:3, from b:2, from a:1"),
            "d:4, from c:3, from b:2"
        );
    }
}
