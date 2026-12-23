//! A safe handle around a `*mut LuaState`.
//!
//! Every `unsafe` call into the Lua C API that host code needs lives here, so call sites read as
//! plain Rust. The invariants the handle relies on:
//!
//! - A `Lua` is only built by [`Lua::from_raw`] from a state the caller owns for the handle's
//!   lifetime: a host function's state while it runs, or a state the host created and has not
//!   closed. The handle never outlives that call and is neither `Send` nor `Sync`.
//! - Stack indices are not range checked by Lua. Callers pass indices that are valid or
//!   acceptable (argument slots, `-1` after a push, pseudo indices); reading an absent argument
//!   yields `TNONE`, which every accessor handles.
//! - Methods that change the stack take `&mut self`, so a string slice borrowed from the stack
//!   with [`Lua::bytes`] cannot outlive the pop that would free it.
//! - Lua errors raised inside the C API (out of memory, metamethod errors) longjmp exactly as
//!   they did when call sites made the raw calls; the handle adds no new unwinding paths.

use core::ffi::{CStr, c_int};
use core::marker::PhantomData;
use core::ptr::NonNull;

use serde_json::Value;

use crate::api::{self as lua, Integer, LuaState, Number};
use crate::host::Plugin;
use crate::host::api as host_api;
use crate::plugins::capability::Capability;

// Each area adds the methods it needs in its own file, so parallel work does not collide.
mod api;
mod host_flow;
mod host_mod;
mod host_small;
mod nodes;
mod stack;
mod ui;

pub struct Lua {
    state: NonNull<LuaState>,
    _not_send: PhantomData<*mut LuaState>,
}

impl Lua {
    /// # Safety
    ///
    /// `state` must be a live Lua state that stays open, and is not used through another
    /// handle at the same time, for as long as the returned handle exists.
    pub unsafe fn from_raw(state: *mut LuaState) -> Self {
        Self {
            state: NonNull::new(state).expect("Lua::from_raw: null state"),
            _not_send: PhantomData,
        }
    }

    /// The raw state, for calls the handle does not wrap yet.
    pub fn as_ptr(&self) -> *mut LuaState {
        self.state.as_ptr()
    }

    pub fn top(&self) -> c_int {
        unsafe { lua::lua_gettop(self.as_ptr()) }
    }

    pub fn set_top(&mut self, index: c_int) {
        unsafe { lua::lua_settop(self.as_ptr(), index) }
    }

    pub fn pop(&mut self, count: c_int) {
        unsafe { lua::pop(self.as_ptr(), count) }
    }

    pub fn absolute(&self, index: c_int) -> c_int {
        unsafe { lua::lua_absindex(self.as_ptr(), index) }
    }

    pub fn check_stack(&mut self, slots: c_int) -> bool {
        unsafe { lua::lua_checkstack(self.as_ptr(), slots) != 0 }
    }

    pub fn kind(&self, index: c_int) -> c_int {
        unsafe { lua::lua_type(self.as_ptr(), index) }
    }

    pub fn is_table(&self, index: c_int) -> bool {
        self.kind(index) == lua::TTABLE
    }

    pub fn is_function(&self, index: c_int) -> bool {
        self.kind(index) == lua::TFUNCTION
    }

    pub fn is_none_or_nil(&self, index: c_int) -> bool {
        self.kind(index) <= lua::TNIL
    }

    /// True for strings and numbers, which Lua converts to strings.
    pub fn is_string(&self, index: c_int) -> bool {
        unsafe { lua::lua_isstring(self.as_ptr(), index) != 0 }
    }

    /// True for numbers and strings convertible to numbers.
    pub fn is_number(&self, index: c_int) -> bool {
        unsafe { lua::lua_isnumber(self.as_ptr(), index) != 0 }
    }

    pub fn is_integer(&self, index: c_int) -> bool {
        unsafe { lua::lua_isinteger(self.as_ptr(), index) != 0 }
    }

    pub fn to_bool(&self, index: c_int) -> bool {
        unsafe { lua::lua_toboolean(self.as_ptr(), index) != 0 }
    }

    pub fn to_integer(&self, index: c_int) -> Integer {
        unsafe { lua::to_integer(self.as_ptr(), index) }
    }

    /// The integer at `index`, or `None` when it is not convertible.
    pub fn integer(&self, index: c_int) -> Option<Integer> {
        let mut converted = 0;
        let value = unsafe { lua::lua_tointegerx(self.as_ptr(), index, &mut converted) };

        (converted != 0).then_some(value)
    }

    pub fn to_number(&self, index: c_int) -> Number {
        unsafe { lua::to_number(self.as_ptr(), index) }
    }

    /// The string at `index`, borrowed from the stack. Numbers are converted in place, as
    /// `lua_tolstring` does; do not call it on a key during `next` traversal.
    pub fn bytes(&self, index: c_int) -> Option<&[u8]> {
        unsafe { lua::to_bytes(self.as_ptr(), index) }
    }

    /// The string at `index`, decoded lossily, or `None` when it is not a string or number.
    pub fn text(&self, index: c_int) -> Option<String> {
        self.bytes(index)
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
    }

    /// Any value rendered the way Lua's `tostring` does, `__tostring` included.
    pub fn display(&mut self, index: c_int) -> String {
        let mut length = 0;
        let text = unsafe { lua::luaL_tolstring(self.as_ptr(), index, &mut length) };
        let display = crate::support::bridge::text(text, length);
        self.pop(1);

        display
    }

    pub fn raw_len(&self, index: c_int) -> u64 {
        unsafe { lua::lua_rawlen(self.as_ptr(), index) }
    }

    pub fn len(&mut self, index: c_int) -> Integer {
        unsafe { lua::luaL_len(self.as_ptr(), index) }
    }

    pub fn raw_equal(&self, left: c_int, right: c_int) -> bool {
        unsafe { lua::lua_rawequal(self.as_ptr(), left, right) != 0 }
    }

    pub fn push_nil(&mut self) {
        unsafe { lua::lua_pushnil(self.as_ptr()) }
    }

    pub fn push_bool(&mut self, value: bool) {
        unsafe { lua::lua_pushboolean(self.as_ptr(), c_int::from(value)) }
    }

    pub fn push_integer(&mut self, value: Integer) {
        unsafe { lua::lua_pushinteger(self.as_ptr(), value) }
    }

    pub fn push_number(&mut self, value: Number) {
        unsafe { lua::lua_pushnumber(self.as_ptr(), value) }
    }

    pub fn push_bytes(&mut self, bytes: &[u8]) {
        unsafe { lua::push_bytes(self.as_ptr(), bytes) }
    }

    /// Pushes `bytes` without copying long ones; they count against the sandbox's memory limit.
    pub fn push_owned_bytes(&mut self, bytes: Vec<u8>) {
        unsafe { crate::shared_text::push_owned(self.as_ptr(), bytes) }
    }

    pub fn push_str(&mut self, text: &str) {
        unsafe { lua::push_str(self.as_ptr(), text) }
    }

    pub fn push_value(&mut self, index: c_int) {
        unsafe { lua::lua_pushvalue(self.as_ptr(), index) }
    }

    pub fn new_table(&mut self) {
        unsafe { lua::new_table(self.as_ptr()) }
    }

    pub fn create_table(&mut self, array: c_int, record: c_int) {
        unsafe { lua::lua_createtable(self.as_ptr(), array, record) }
    }

    pub fn push_json(&mut self, value: &Value, depth: i32) {
        unsafe { crate::json::push_json(self.as_ptr(), value, depth) }
    }

    pub fn to_json(&mut self, index: c_int, depth: i32) -> Option<Value> {
        unsafe { crate::json::to_json(self.as_ptr(), index, depth) }
    }

    /// Pushes `table[key]` and returns its type.
    pub fn get_field(&mut self, index: c_int, key: &str) -> c_int {
        unsafe { lua::get_field(self.as_ptr(), index, key) }
    }

    /// Pushes `table[key]` for a static key, without allocating, and returns its type.
    pub fn get_field_c(&mut self, index: c_int, key: &CStr) -> c_int {
        unsafe { lua::lua_getfield(self.as_ptr(), index, key.as_ptr()) }
    }

    /// Pops a value and stores it as `table[key]`.
    pub fn set_field(&mut self, index: c_int, key: &str) {
        unsafe { lua::set_field(self.as_ptr(), index, key) }
    }

    pub fn get_global(&mut self, name: &CStr) -> c_int {
        unsafe { lua::lua_getglobal(self.as_ptr(), name.as_ptr()) }
    }

    pub fn set_global(&mut self, name: &CStr) {
        unsafe { lua::lua_setglobal(self.as_ptr(), name.as_ptr()) }
    }

    /// Pushes `table[position]` without metamethods and returns its type.
    pub fn raw_get_index(&mut self, index: c_int, position: Integer) -> c_int {
        unsafe { lua::lua_rawgeti(self.as_ptr(), index, position) }
    }

    /// Pops a value and stores it as `table[position]` without metamethods.
    pub fn raw_set_index(&mut self, index: c_int, position: Integer) {
        unsafe { lua::lua_rawseti(self.as_ptr(), index, position) }
    }

    pub fn raw_get(&mut self, index: c_int) -> c_int {
        unsafe { lua::lua_rawget(self.as_ptr(), index) }
    }

    pub fn raw_set(&mut self, index: c_int) {
        unsafe { lua::lua_rawset(self.as_ptr(), index) }
    }

    /// One `lua_next` step over the table at `index`: pops a key, pushes the next key and value.
    /// Start with [`Lua::push_nil`].
    pub fn next(&mut self, index: c_int) -> bool {
        unsafe { lua::lua_next(self.as_ptr(), index) != 0 }
    }

    pub fn insert(&mut self, index: c_int) {
        unsafe { lua::insert(self.as_ptr(), index) }
    }

    pub fn remove(&mut self, index: c_int) {
        unsafe { lua::remove(self.as_ptr(), index) }
    }

    /// Pops the top value into the registry and returns its reference.
    pub fn reference(&mut self) -> c_int {
        unsafe { lua::reference(self.as_ptr()) }
    }

    /// Stores a copy of the value at `index` in the registry.
    pub fn reference_at(&mut self, index: c_int) -> c_int {
        self.push_value(index);

        self.reference()
    }

    pub fn push_reference(&mut self, reference: c_int) {
        unsafe { lua::push_reference(self.as_ptr(), reference) }
    }

    pub fn release(&mut self, reference: c_int) {
        unsafe { lua::release(self.as_ptr(), reference) }
    }

    /// Calls the function below `arguments` values, catching errors; returns the Lua status.
    pub fn pcall(&mut self, arguments: c_int, results: c_int) -> c_int {
        unsafe { lua::pcall(self.as_ptr(), arguments, results) }
    }

    /// The plugin that owns the running host function, if any.
    pub fn plugin(&self) -> Option<&Plugin> {
        unsafe { crate::host::plugin_of(self.as_ptr()).as_ref() }
    }

    pub fn plugin_mut(&mut self) -> Option<&mut Plugin> {
        unsafe { crate::host::plugin_of(self.as_ptr()).as_mut() }
    }

    pub fn has_permission(&self, capability: Capability) -> bool {
        unsafe { host_api::has_permission(self.as_ptr(), capability) }
    }

    pub fn require_permission(&self, capability: Capability) -> Result<(), String> {
        unsafe { host_api::require_permission(self.as_ptr(), capability) }
    }

    pub fn require_declared(
        &self,
        capability: Capability,
    ) -> Result<crate::host::permission_prompt::Decision, String> {
        unsafe { host_api::require_declared(self.as_ptr(), capability) }
    }

    pub fn require_internal(&self, call: &str) -> Result<(), String> {
        unsafe { host_api::require_internal(self.as_ptr(), call) }
    }

    pub fn check_type(&self, index: c_int, kind: c_int) -> Result<(), String> {
        unsafe { host_api::check_type(self.as_ptr(), index, kind) }
    }

    pub fn check_integer(&self, index: c_int) -> Result<i64, String> {
        unsafe { host_api::check_integer(self.as_ptr(), index) }
    }

    pub fn check_bytes(&self, index: c_int) -> Result<&[u8], String> {
        unsafe { host_api::check_bytes(self.as_ptr(), index) }
    }

    pub fn check_text(&self, index: c_int) -> Result<String, String> {
        unsafe { host_api::check_text(self.as_ptr(), index) }
    }

    pub fn opt_text(&self, index: c_int, fallback: &str) -> Result<String, String> {
        unsafe { host_api::opt_text(self.as_ptr(), index, fallback) }
    }

    pub fn table_flag(&mut self, index: c_int, field: &CStr) -> bool {
        unsafe { host_api::table_flag(self.as_ptr(), index, field) }
    }
}
