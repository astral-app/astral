use core::ffi::c_int;

pub use astral_base::enums::*;

use crate::handle::Lua;

fn slots(count: usize) -> c_int {
    c_int::try_from(count).unwrap_or(0)
}

fn push_group<T: Copy>(
    lua: &mut Lua,
    name: &str,
    members: &[(&str, T)],
    push: impl Fn(&mut Lua, T),
) {
    lua.create_table(0, slots(members.len()));

    for (member, value) in members {
        push(lua, *value);
        lua.set_field(-2, member);
    }

    lua.set_field(-2, name);
}

pub(crate) fn push_all(lua: &mut Lua) {
    lua.create_table(0, slots(ALL.len() + ALL_NUMBERS.len()));

    for (name, members) in ALL {
        push_group(lua, name, members, Lua::push_str);
    }

    for (name, members) in ALL_NUMBERS {
        push_group(lua, name, members, Lua::push_integer);
    }
}
