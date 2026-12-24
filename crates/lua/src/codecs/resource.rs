use core::cell::RefCell;
use core::ffi::c_int;
use core::marker::PhantomData;
use std::rc::Rc;

use crate::api::{HostFunction, Outcome};
use crate::handle::Lua;

/// A Rust value that Lua owns as userdata and drops when it collects it.
pub struct Resource<T> {
    name: &'static str,
    label: &'static str,
    value: PhantomData<T>,
}

impl<T: 'static> Resource<T> {
    pub const fn new(name: &'static str, label: &'static str) -> Self {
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
        functions: &[(&str, HostFunction)],
        metamethods: &[(&str, HostFunction)],
    ) -> Outcome {
        super::library(lua, functions)?;
        lua.new_metatable(self.name);
        lua.push_value(-2);
        lua.set_field(-2, "__index");

        for (name, function) in metamethods {
            lua.push_function(*function);
            lua.set_field(-2, name);
        }

        lua.pop(1);

        Ok(1)
    }

    /// Pushes a value that keeps `bytes` more outside of Lua, if they fit in the plugin's memory.
    pub fn push(&self, lua: &mut Lua, value: T, bytes: usize) -> Result<(), String> {
        lua.reserve(bytes)?;
        lua.push_sized_object(RefCell::new(value), bytes);
        lua.new_metatable(self.name);
        lua.set_metatable(-2);

        Ok(())
    }

    /// Counts what the value at `index` keeps after it changed.
    pub fn resized(&self, lua: &mut Lua, index: c_int, bytes: usize) {
        lua.resize_object::<RefCell<T>>(index, bytes);
    }

    pub fn at(&self, lua: &Lua, index: c_int) -> Result<Rc<RefCell<T>>, String> {
        lua.object(index).ok_or_else(|| {
            format!(
                "bad argument #{index} ({} expected, got {})",
                self.label,
                lua.kind(index).name()
            )
        })
    }
}
