use core::ffi::{CStr, c_int};
use core::marker::PhantomData;

use crate::api::{self as lua, CFunction, LuaState};
use crate::handle::Lua;
use crate::host::api::{Outcome, type_name};

/// A Rust value that Lua owns as userdata and drops when it collects it.
pub struct Resource<T> {
    name: &'static CStr,
    label: &'static str,
    value: PhantomData<T>,
}

impl<T> Resource<T> {
    pub const fn new(name: &'static CStr, label: &'static str) -> Self {
        Resource {
            name,
            label,
            value: PhantomData,
        }
    }

    /// Pushes a library whose functions double as the methods of its values.
    pub fn open(
        &self,
        lua: &mut Lua,
        functions: &[(&CStr, CFunction)],
        metamethods: &[(&CStr, CFunction)],
    ) -> c_int {
        let state = lua.as_ptr();

        unsafe {
            super::library(state, functions);
            lua::luaL_newmetatable(state, self.name.as_ptr());
            lua::lua_pushvalue(state, -2);
            lua::lua_setfield(state, -2, c"__index".as_ptr());

            for (name, function) in metamethods
                .iter()
                .copied()
                .chain([(c"__gc", release::<T> as CFunction)])
            {
                lua::lua_pushcclosure(state, function, 0);
                lua::lua_setfield(state, -2, name.as_ptr());
            }

            lua::pop(state, 1);
        }

        1
    }

    pub fn push(&self, lua: &mut Lua, value: T) {
        let state = lua.as_ptr();

        unsafe {
            let slot = lua::lua_newuserdatauv(state, size_of::<Option<Box<T>>>(), 0)
                .cast::<Option<Box<T>>>();
            slot.write(Some(Box::new(value)));
            lua::luaL_newmetatable(state, self.name.as_ptr());
            lua::lua_setmetatable(state, -2);
        }
    }

    pub fn view<'a>(&self, lua: &'a Lua, index: c_int) -> Result<&'a T, String> {
        unsafe { self.slot(lua, index).as_ref() }
            .and_then(Option::as_deref)
            .ok_or_else(|| self.mismatch(lua, index))
    }

    pub fn at<'a>(&self, lua: &'a mut Lua, index: c_int) -> Result<&'a mut T, String> {
        unsafe { self.slot(lua, index).as_mut() }
            .and_then(Option::as_deref_mut)
            .ok_or_else(|| self.mismatch(lua, index))
    }

    fn slot(&self, lua: &Lua, index: c_int) -> *mut Option<Box<T>> {
        unsafe { lua::luaL_testudata(lua.as_ptr(), index, self.name.as_ptr()) }.cast()
    }

    fn mismatch(&self, lua: &Lua, index: c_int) -> String {
        format!(
            "bad argument #{index} ({} expected, got {})",
            self.label,
            type_name(lua.kind(index))
        )
    }
}

unsafe extern "C" fn release<T>(state: *mut LuaState) -> c_int {
    if let Some(slot) = unsafe {
        lua::lua_touserdata(state, 1)
            .cast::<Option<Box<T>>>()
            .as_mut()
    } {
        drop(slot.take());
    }

    0
}

macro_rules! host_functions {
    ($($name:ident => $body:path;)*) => {
        $(
            unsafe extern "C" fn $name(state: *mut crate::api::LuaState) -> core::ffi::c_int {
                unsafe { crate::host::api::guarded(state, $body) }
            }
        )*
    };
}

pub(super) use host_functions;

pub fn push_bytes(lua: &mut Lua, bytes: &[u8]) -> Outcome {
    unsafe { lua::push_bytes(lua.as_ptr(), bytes) };
    Ok(1)
}

pub fn argument_bytes(lua: &Lua, index: c_int) -> Result<&[u8], String> {
    unsafe { crate::host::api::check_bytes(lua.as_ptr(), index) }
}

pub fn argument_integer(lua: &Lua, index: c_int) -> Result<i64, String> {
    unsafe { crate::host::api::check_integer(lua.as_ptr(), index) }
}
