use crate::lua::api as lua;
use crate::lua::host::hooks::running_plugins;
use crate::lua::host::{self as host};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetStyle {
    pub background: Option<u32>,
    pub gradient: Option<(f64, Vec<u32>)>,
}

unsafe fn color_at(state: *mut lua::LuaState, index: i32) -> Option<u32> {
    if unsafe { lua::lua_type(state, index) } != lua::TNUMBER {
        return None;
    }
    u32::try_from(unsafe { lua::lua_tointegerx(state, index, core::ptr::null_mut()) }).ok()
}

unsafe fn read_gradient(state: *mut lua::LuaState) -> Option<(f64, Vec<u32>)> {
    if unsafe { lua::lua_type(state, -1) } != lua::TTABLE {
        return None;
    }
    unsafe { lua::get_field(state, -1, "angle") };
    let angle = unsafe { lua::lua_tonumberx(state, -1, core::ptr::null_mut()) };
    unsafe { lua::pop(state, 1) };
    unsafe { lua::get_field(state, -1, "colors") };
    let mut colors = Vec::new();
    if unsafe { lua::lua_type(state, -1) } == lua::TTABLE {
        for index in 1..=crate::wire::abi::PATCH_GRADIENT_STOPS as i64 {
            unsafe { lua::lua_rawgeti(state, -1, index) };
            let color = unsafe { color_at(state, -1) };
            unsafe { lua::pop(state, 1) };
            match color {
                Some(color) => colors.push(color),
                None => break,
            }
        }
    }
    unsafe { lua::pop(state, 1) };
    (colors.len() >= 2).then_some((angle, colors))
}

unsafe fn merge(state: *mut lua::LuaState, style: &mut SheetStyle) -> bool {
    if unsafe { lua::lua_type(state, -1) } != lua::TTABLE {
        return false;
    }
    unsafe { lua::get_field(state, -1, "background") };
    let background = unsafe { color_at(state, -1) };
    unsafe { lua::pop(state, 1) };
    unsafe { lua::get_field(state, -1, "gradient") };
    let gradient = unsafe { read_gradient(state) };
    unsafe { lua::pop(state, 1) };
    style.background = background.or(style.background);
    style.gradient = gradient.or(style.gradient.take());
    background.is_some() || style.gradient.is_some()
}

pub fn style() -> Option<SheetStyle> {
    let mut style = SheetStyle::default();
    let mut styled = false;
    for plugin in running_plugins() {
        let stylers = unsafe { &*plugin }.sheet_stylers.clone();
        for reference in stylers {
            let state = unsafe { (*plugin).state() };
            unsafe { lua::push_reference(state, reference) };
            if host::call(plugin, 0, 1, "style_sheets") {
                styled |= unsafe { merge(state, &mut style) };
                unsafe { lua::pop(state, 1) };
            }
            if unsafe { (*plugin).failed } {
                break;
            }
        }
        if unsafe { (*plugin).failed } {
            host::stop_plugin(plugin);
        }
    }
    styled.then_some(style)
}
