use core::any::Any;
use core::ffi::{c_int, c_void};
use std::rc::Rc;

use astral_pluto_vm::{Kind, Userdata, Value as Held};

use super::Lua;
use crate::api::REGISTRYINDEX;

impl Lua {
    pub fn push_object<T: Any>(&mut self, value: T) {
        self.push_sized_object(value, 0);
    }

    /// Pushes a value that keeps `bytes` more outside of Lua.
    pub fn push_sized_object<T: Any>(&mut self, value: T, bytes: usize) {
        let userdata = Userdata::holding_sized(value, bytes);
        self.push(Held::Userdata(Rc::new(userdata)));
    }

    /// Counts the bytes a value keeps outside of Lua again, after it changed.
    pub fn resize_object<T: Any>(&mut self, index: c_int, bytes: usize) {
        if let Some(Kind::Userdata(userdata)) = self.at(index).map(Held::kind) {
            userdata.resize(size_of::<T>() + bytes);
        }
    }

    pub fn object<T: Any>(&self, index: c_int) -> Option<Rc<T>> {
        match self.at(index)?.kind() {
            Kind::Userdata(userdata) => userdata.object(),
            _ => None,
        }
    }

    /// Pushes `value`'s address; reading it back is the caller's unsafe step.
    pub fn push_address<T>(&mut self, value: *const T) {
        self.push(Held::LightUserdata(value as usize));
    }

    pub fn address_at(&self, index: c_int) -> *mut c_void {
        match self.at(index).map(Held::kind) {
            Some(Kind::LightUserdata(address)) => address as *mut c_void,
            _ => core::ptr::null_mut(),
        }
    }

    /// Pushes the metatable of the value at `index`, or pushes nothing and returns `false`.
    pub fn get_metatable(&mut self, index: c_int) -> bool {
        let value = self.held(index);

        let Some(meta) = self.vm().metatable(&value) else {
            return false;
        };

        self.push(Held::Table(meta));

        true
    }

    /// Pops a table or nil and sets it as the metatable of the value at `index`.
    pub fn set_metatable(&mut self, index: c_int) {
        let object = self.held(index);
        let (state, vm) = self.parts();
        let meta = state.table(-1);
        state.pop();

        match object.kind() {
            Kind::Table(table) => vm.set_metatable(&table, meta),
            Kind::Userdata(userdata) => vm.set_userdata_metatable(&userdata, meta),
            _ => {}
        }
    }

    pub fn new_metatable(&mut self, name: &str) -> bool {
        self.push_str(name);
        self.raw_get(REGISTRYINDEX);

        if !self.is_none_or_nil(-1) {
            return false;
        }

        self.pop(1);
        self.new_table();
        self.push_str(name);
        self.set_field(-2, "__name");
        self.push_value(-1);
        self.set_field(REGISTRYINDEX, name);

        true
    }
}
