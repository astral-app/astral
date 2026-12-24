use crate::api as lua;
use crate::handle::Lua;
use crate::host::hooks::running_plugins;
use crate::host::{self as host};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetStyle {
    pub background: Option<u32>,
    pub gradient: Option<(f64, Vec<u32>)>,
}

#[optimize(size)]
fn color_at(lua: &Lua, index: i32) -> Option<u32> {
    if lua.kind(index) != lua::Type::Number {
        return None;
    }

    u32::try_from(lua.to_integer(index)).ok()
}

#[optimize(size)]
fn read_gradient(lua: &mut Lua) -> Option<(f64, Vec<u32>)> {
    if lua.kind(-1) != lua::Type::Table {
        return None;
    }

    lua.get_field(-1, "angle");
    let angle = lua.to_number(-1);
    lua.pop(1);
    lua.get_field(-1, "colors");
    let mut colors = Vec::new();

    if lua.kind(-1) == lua::Type::Table {
        for index in 1..=crate::wire::abi::PATCH_GRADIENT_STOPS as i64 {
            lua.raw_get_index(-1, index);
            let color = color_at(lua, -1);
            lua.pop(1);

            match color {
                Some(color) => colors.push(color),
                None => break,
            }
        }
    }

    lua.pop(1);

    (colors.len() >= 2).then_some((angle, colors))
}

#[optimize(size)]
fn merge(lua: &mut Lua, style: &mut SheetStyle) -> bool {
    if lua.kind(-1) != lua::Type::Table {
        return false;
    }

    lua.get_field(-1, "background");
    let background = color_at(lua, -1);
    lua.pop(1);
    lua.get_field(-1, "gradient");
    let gradient = read_gradient(lua);
    lua.pop(1);
    style.background = background.or(style.background);
    style.gradient = gradient.or(style.gradient.take());

    background.is_some() || style.gradient.is_some()
}

#[optimize(size)]
pub fn style() -> Option<SheetStyle> {
    let mut style = SheetStyle::default();
    let mut styled = false;

    for plugin in running_plugins() {
        let stylers = unsafe { &*plugin }.sheet_stylers.clone();

        for reference in stylers {
            let mut lua = unsafe { Lua::from_raw((*plugin).state()) };
            lua.push_reference(reference);

            if host::call(plugin, 0, 1, "style_sheets") {
                styled |= merge(&mut lua, &mut style);
                lua.pop(1);
            }

            if unsafe { (*plugin).failed } {
                break;
            }
        }

        if unsafe { (*plugin).failed } {
            host::draw_failed(plugin);
        }
    }

    styled.then_some(style)
}
