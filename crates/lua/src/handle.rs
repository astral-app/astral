use core::ffi::c_int;
use core::ptr::NonNull;

use astral_pluto_vm::{
    Error, Kind, Str, Value as Held, Vm, display, float_to_int,
    marks::{self, Marks},
    origins::{self, Origin},
    parse_number,
};

use serde_json::Value;

use crate::api::{Integer, NOREF, Number, REFNIL, REGISTRYINDEX, State, Type};
use crate::host::Plugin;
use crate::host::api as host_api;
use crate::plugins::capability::Capability;
use crate::state::FrameKind;

// Each area adds the methods it needs in its own file, so parallel work does not collide.
mod api;
mod calls;
mod frames;
mod host_flow;
mod host_mod;
mod host_small;
mod load;
mod nodes;
mod objects;
mod owned;
mod ui;

pub(crate) use calls::Called;
pub use frames::{CallFrame, Hook};
pub use owned::OwnedLua;

pub struct Lua {
    state: NonNull<State>,
}

fn count_of(length: c_int) -> usize {
    usize::try_from(length).unwrap_or(0)
}

fn type_of(value: &Held) -> Type {
    match value.kind() {
        Kind::Nil => Type::Nil,
        Kind::Bool(_) => Type::Boolean,
        Kind::LightUserdata(_) => Type::LightUserdata,
        Kind::Int(_) | Kind::Float(_) => Type::Number,
        Kind::Str(_) => Type::String,
        Kind::Table(_) => Type::Table,
        Kind::Lua(_) | Kind::Native(_) => Type::Function,
        Kind::Userdata(_) => Type::Userdata,
        Kind::Thread(_) => Type::Thread,
    }
}

fn integer_of(value: &Held) -> Option<Integer> {
    match value.kind() {
        Kind::Int(integer) => Some(integer),
        Kind::Float(number) => float_to_int(number),
        Kind::Str(text) => match parse_number(&text)?.kind() {
            Kind::Int(integer) => Some(integer),
            Kind::Float(number) => float_to_int(number),
            _ => None,
        },
        _ => None,
    }
}

fn number_of(value: &Held) -> Option<Number> {
    match value.kind() {
        Kind::Int(integer) => Some(integer as Number),
        Kind::Float(number) => Some(number),
        Kind::Str(text) => match parse_number(&text)?.kind() {
            Kind::Int(integer) => Some(integer as Number),
            Kind::Float(number) => Some(number),
            _ => None,
        },
        _ => None,
    }
}

impl Lua {
    /// # Safety
    ///
    /// `state` must be a live state that stays open, and is not used through another
    /// handle at the same time, for as long as the returned handle exists.
    pub unsafe fn from_raw(state: *mut State) -> Self {
        Self {
            state: NonNull::new(state).expect("Lua::from_raw: null state"),
        }
    }

    pub(crate) fn as_ptr(&self) -> *mut State {
        self.state.as_ptr()
    }

    pub(crate) fn address(&self) -> usize {
        self.state.as_ptr() as usize
    }

    fn state(&self) -> &State {
        unsafe { self.state.as_ref() }
    }

    fn state_mut(&mut self) -> &mut State {
        unsafe { self.state.as_mut() }
    }

    fn vm(&mut self) -> &mut Vm {
        self.parts().1
    }

    /// Takes the work of a host function from the plugin's budget. See `Vm::charge`.
    pub fn charge(&mut self, steps: usize) -> Result<(), String> {
        let outcome = self.vm().charge(steps);
        outcome.map_err(|error| self.told(&error))
    }

    /// Makes sure `bytes` more fit in the plugin's memory.
    pub fn reserve(&mut self, bytes: usize) -> Result<(), String> {
        let outcome = self.vm().reserve(bytes);
        outcome.map_err(|error| self.told(&error))
    }

    /// Charges for work a plugin asked for, and stops the running host function when it is too
    /// much. Work the host does for itself is free.
    pub(crate) fn can_afford(&mut self, steps: usize) -> bool {
        if self.state().frame.kind != FrameKind::Function {
            return true;
        }

        let outcome = self.vm().charge(steps);

        if let Err(error) = &outcome {
            self.state_mut().raise(error);
        }

        outcome.is_ok()
    }

    fn told(&self, error: &Error) -> String {
        display(&error.value())
    }

    fn parts(&mut self) -> (&mut State, &mut Vm) {
        unsafe {
            let state = self.state.as_mut();
            let vm = &mut *state.vm.as_ptr();

            (state, vm)
        }
    }

    fn at(&self, index: c_int) -> Option<&Held> {
        self.state().at(index)
    }

    fn held(&self, index: c_int) -> Held {
        self.at(index).cloned().unwrap_or_default()
    }

    fn push(&mut self, value: Held) {
        self.state_mut().stack.push(value);
    }

    fn push_typed(&mut self, value: Held) -> Type {
        let kind = type_of(&value);
        self.push(value);

        kind
    }

    fn settled(&mut self, outcome: Result<Held, Error>) -> Held {
        outcome.unwrap_or_else(|error| {
            self.state_mut().raise(&error);

            Held::Nil
        })
    }

    pub fn top(&self) -> c_int {
        self.state().top()
    }

    pub fn set_top(&mut self, index: c_int) {
        let state = self.state_mut();
        let base = state.frame.base;

        let length = if index >= 0 {
            base + count_of(index)
        } else {
            (state.stack.len() + 1)
                .saturating_sub(index.unsigned_abs() as usize)
                .max(base)
        };

        state.stack.resize(length, Held::Nil);
    }

    pub fn pop(&mut self, count: c_int) {
        self.set_top(-count - 1);
    }

    pub fn absolute(&self, index: c_int) -> c_int {
        if index > 0 || index <= REGISTRYINDEX {
            index
        } else {
            self.top() + index + 1
        }
    }

    pub fn kind(&self, index: c_int) -> Type {
        self.at(index).map_or(Type::None, type_of)
    }

    pub fn is_table(&self, index: c_int) -> bool {
        self.kind(index) == Type::Table
    }

    pub fn is_function(&self, index: c_int) -> bool {
        self.kind(index) == Type::Function
    }

    pub fn is_none_or_nil(&self, index: c_int) -> bool {
        self.at(index).is_none_or(Held::is_nil)
    }

    /// True for strings and numbers, which Lua converts to strings.
    pub fn is_string(&self, index: c_int) -> bool {
        matches!(self.kind(index), Type::String | Type::Number)
    }

    /// True for numbers and strings convertible to numbers.
    pub fn is_number(&self, index: c_int) -> bool {
        self.at(index).and_then(number_of).is_some()
    }

    pub fn is_integer(&self, index: c_int) -> bool {
        self.at(index)
            .is_some_and(|value| matches!(value.kind(), Kind::Int(_)))
    }

    pub fn to_bool(&self, index: c_int) -> bool {
        self.at(index).is_some_and(Held::truthy)
    }

    pub fn to_integer(&self, index: c_int) -> Integer {
        self.integer(index).unwrap_or(0)
    }

    /// The integer at `index`, or `None` when it is not convertible.
    pub fn integer(&self, index: c_int) -> Option<Integer> {
        self.at(index).and_then(integer_of)
    }

    pub fn to_number(&self, index: c_int) -> Number {
        self.at(index).and_then(number_of).unwrap_or(0.0)
    }

    /// How long the string at `index` is. Unlike `bytes`, it leaves a number a number.
    pub fn text_length(&self, index: c_int) -> usize {
        match self.at(index).map(Held::kind) {
            Some(Kind::Str(text)) => text.len(),
            _ => 0,
        }
    }

    /// What the string at `index` was made from.
    pub fn marks_at(&self, index: c_int) -> Marks {
        match self.at(index).map(Held::kind) {
            Some(Kind::Str(text)) => Str::marks(&text),
            _ => Marks::NONE,
        }
    }

    /// The note that tells where the string at `index` came from.
    pub fn origin_at(&self, index: c_int) -> Origin {
        match self.at(index).map(Held::kind) {
            Some(Kind::Str(text)) => Str::origin(&text),
            _ => Origin::NONE,
        }
    }

    /// The bytes of the string at `index`, read without having what is made next come from it.
    pub(crate) fn raw_bytes(&self, index: c_int) -> Option<&[u8]> {
        match self.at(index)?.kind() {
            Kind::Str(text) => {
                Some(unsafe { core::slice::from_raw_parts(Str::as_ptr(&text), text.len()) })
            }
            _ => None,
        }
    }

    /// Puts another string in the place of the one at `index`.
    pub(crate) fn replace_text(&mut self, index: c_int, replace: impl FnOnce(&Str) -> Str) {
        let Some(replaced) = self.at(index).and_then(|value| match value.kind() {
            Kind::Str(text) => Some(replace(&text)),
            _ => None,
        }) else {
            return;
        };

        let state = self.state_mut();

        if let Some(at) = state.slot(index) {
            state.stack[at] = Held::Str(replaced);
        }
    }

    pub fn bytes(&self, index: c_int) -> Option<&[u8]> {
        let value = self.at(index)?;

        if let Kind::Str(text) = value.kind() {
            marks::add(Str::marks(&text));
            origins::add(&text);

            return Some(unsafe { core::slice::from_raw_parts(Str::as_ptr(&text), text.len()) });
        }

        if type_of(value) != Type::Number {
            return None;
        }

        let text = value.as_bytes()?;
        let bytes = unsafe { core::slice::from_raw_parts(Str::as_ptr(&text), text.len()) };
        let at = self.state().slot(index)?;
        unsafe { (&mut (*self.state.as_ptr()).stack)[at] = Held::Str(text) };

        Some(bytes)
    }

    /// The string at `index`, decoded lossily, or `None` when it is not a string or number.
    pub fn text(&self, index: c_int) -> Option<String> {
        self.bytes(index)
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
    }

    /// Any value rendered the way Lua's `tostring` does, `__tostring` included.
    pub fn display(&mut self, index: c_int) -> String {
        let value = self.held(index);

        let text = match self.vm().tostring(&value) {
            Ok(text) => text,
            Err(error) => {
                self.state_mut().raise(&error);

                return String::new();
            }
        };

        match text.kind() {
            Kind::Str(text) => {
                marks::add(Str::marks(&text));
                origins::add(&text);
                String::from_utf8_lossy(&text).into_owned()
            }
            _ => "'__tostring' must return a string".to_owned(),
        }
    }

    pub fn raw_len(&self, index: c_int) -> u64 {
        self.at(index).map_or(0, |value| match value.kind() {
            Kind::Str(text) => text.len() as u64,
            Kind::Table(table) => table.borrow().length().max(0) as u64,
            Kind::Userdata(userdata) => userdata.size() as u64,
            _ => 0,
        })
    }

    pub fn len(&mut self, index: c_int) -> Integer {
        let value = self.held(index);
        let outcome = self.vm().length(&value);
        let length = self.settled(outcome);

        match length.kind() {
            Kind::Int(length) => length,
            Kind::Float(length) => length as Integer,
            Kind::Nil if self.state().frame.raised.is_some() => 0,
            _ => {
                self.state_mut()
                    .raise_text("object length is not an integer");

                0
            }
        }
    }

    pub fn raw_equal(&self, left: c_int, right: c_int) -> bool {
        match (self.at(left), self.at(right)) {
            (Some(left), Some(right)) => left.raw_equals(right),
            _ => false,
        }
    }

    pub fn identity(&self, index: c_int) -> usize {
        self.at(index).map_or(0, Held::identity)
    }

    pub fn push_nil(&mut self) {
        self.push(Held::Nil);
    }

    pub fn push_bool(&mut self, value: bool) {
        self.push(Held::Bool(value));
    }

    pub fn push_integer(&mut self, value: Integer) {
        self.push(Held::Int(value));
    }

    pub fn push_number(&mut self, value: Number) {
        self.push(Held::Float(value));
    }

    pub fn push_bytes(&mut self, bytes: &[u8]) {
        let (state, vm) = self.parts();
        let text = state.text(vm, bytes);
        state.stack.push(Held::Str(text));
    }

    pub fn push_str(&mut self, text: &str) {
        self.push_bytes(text.as_bytes());
    }

    pub fn push_value(&mut self, index: c_int) {
        let value = self.held(index);
        self.push(value);
    }

    pub fn new_table(&mut self) {
        self.create_table(0, 0);
    }

    pub fn create_table(&mut self, array: c_int, record: c_int) {
        let table = self.vm().fresh_table(count_of(array), count_of(record));
        self.push(Held::Table(table));
    }

    pub fn push_json(&mut self, value: &Value, depth: i32) {
        crate::json::push_json(self, value, depth);
    }

    pub fn to_json(&mut self, index: c_int, depth: i32) -> Option<Value> {
        crate::json::to_json(self, index, depth)
    }

    fn push_member(&mut self, object: &Held, key: &Held) -> Type {
        let outcome = self.vm().index(object, key);
        let value = self.settled(outcome);

        self.push_typed(value)
    }

    fn store_member(&mut self, object: &Held, key: Held, value: Held) {
        if let Err(error) = self.vm().set_index(object, key, value) {
            self.state_mut().raise(&error);
        }
    }

    fn name(&mut self, name: &str) -> Held {
        let (state, vm) = self.parts();

        state.name(vm, name)
    }

    fn globals(&mut self) -> Held {
        Held::Table(self.vm().globals.clone())
    }

    /// Pushes `table[key]` and returns its type.
    pub fn get_field(&mut self, index: c_int, key: &str) -> Type {
        let object = self.held(index);
        let key = self.name(key);

        self.push_member(&object, &key)
    }

    /// Pops a value and stores it as `table[key]`.
    pub fn set_field(&mut self, index: c_int, key: &str) {
        let object = self.held(index);
        let value = self.state_mut().pop();
        let key = self.name(key);
        self.store_member(&object, key, value);
    }

    pub fn get_global(&mut self, name: &str) -> Type {
        let globals = self.globals();
        let name = self.name(name);

        self.push_member(&globals, &name)
    }

    pub fn set_global(&mut self, name: &str) {
        let globals = self.globals();
        let value = self.state_mut().pop();
        let name = self.name(name);
        self.store_member(&globals, name, value);
    }

    fn raw_member(&self, index: c_int, key: &Held) -> Held {
        match self.at(index).map(Held::kind) {
            Some(Kind::Table(table)) => table.borrow().get(key),
            _ => Held::Nil,
        }
    }

    fn raw_store(&mut self, index: c_int, key: impl FnOnce(&mut State) -> Held) {
        let state = self.state_mut();
        let table = state.table(index);
        let value = state.pop();
        let key = key(state);

        if let Some(table) = table
            && let Err(message) = table.borrow_mut().set(key, value)
        {
            state.raise_text(message);
        }
    }

    /// Pushes `table[position]` without metamethods and returns its type.
    pub fn raw_get_index(&mut self, index: c_int, position: Integer) -> Type {
        let value = self.raw_member(index, &Held::Int(position));

        self.push_typed(value)
    }

    /// Pops a value and stores it as `table[position]` without metamethods.
    pub fn raw_set_index(&mut self, index: c_int, position: Integer) {
        self.raw_store(index, |_| Held::Int(position));
    }

    pub fn raw_get(&mut self, index: c_int) -> Type {
        let value = self.raw_member(index, &self.held(-1));
        self.pop(1);

        self.push_typed(value)
    }

    pub fn raw_set(&mut self, index: c_int) {
        self.raw_store(index, State::pop);
    }

    pub fn next(&mut self, index: c_int) -> bool {
        let state = self.state_mut();
        let table = state.table(index);
        let key = state.pop();

        let Some(table) = table else {
            return false;
        };

        match table.borrow().next(&key) {
            Ok(Some((key, value))) => {
                state.stack.extend([key, value]);

                true
            }
            Ok(None) => false,
            Err(message) => {
                state.raise_text(message);

                false
            }
        }
    }

    pub fn insert(&mut self, index: c_int) {
        let state = self.state_mut();

        if let Some(at) = state.slot(index) {
            state.stack[at..].rotate_right(1);
        }
    }

    pub fn remove(&mut self, index: c_int) {
        let state = self.state_mut();

        if let Some(at) = state.slot(index) {
            state.stack.remove(at);
        }
    }

    /// Pops the top value into the registry and returns its reference.
    pub fn reference(&mut self) -> c_int {
        let state = self.state_mut();
        let value = state.pop();

        if value.is_nil() {
            return REFNIL;
        }

        let Some(registry) = state.table(REGISTRYINDEX) else {
            return NOREF;
        };

        let reference = state.take_reference();
        let _ = registry
            .borrow_mut()
            .set(Held::Int(reference.into()), value);

        reference
    }

    /// Stores a copy of the value at `index` in the registry.
    pub fn reference_at(&mut self, index: c_int) -> c_int {
        self.push_value(index);

        self.reference()
    }

    pub fn push_reference(&mut self, reference: c_int) {
        self.raw_get_index(REGISTRYINDEX, reference.into());
    }

    pub fn release(&mut self, reference: c_int) {
        if reference < 0 {
            return;
        }

        let state = self.state_mut();

        if let Some(registry) = state.table(REGISTRYINDEX) {
            let _ = registry
                .borrow_mut()
                .set(Held::Int(reference.into()), Held::Nil);
        }

        state.release_reference(reference);
    }

    /// The plugin that owns the running host function, if any.
    pub fn plugin(&self) -> Option<&Plugin> {
        unsafe { crate::host::plugin_of(self).as_ref() }
    }

    pub fn plugin_mut(&mut self) -> Option<&mut Plugin> {
        unsafe { crate::host::plugin_of(self).as_mut() }
    }

    pub fn has_permission(&self, capability: Capability) -> bool {
        host_api::has_permission(self, capability)
    }

    pub fn require_permission(&self, capability: Capability) -> Result<(), String> {
        host_api::require_permission(self, capability)
    }

    pub fn require_declared(
        &self,
        capability: Capability,
    ) -> Result<crate::host::permission_prompt::Decision, String> {
        host_api::require_declared(self, capability)
    }

    pub fn require_internal(&self, call: &str) -> Result<(), String> {
        host_api::require_internal(self, call)
    }

    pub fn check_type(&self, index: c_int, wanted: Type) -> Result<(), String> {
        let actual = self.kind(index);

        if actual == wanted {
            Ok(())
        } else {
            Err(format!(
                "bad argument #{index} ({} expected, got {})",
                wanted.name(),
                actual.name()
            ))
        }
    }

    pub fn check_integer(&self, index: c_int) -> Result<Integer, String> {
        self.integer(index).ok_or_else(|| match self.kind(index) {
            Type::Number => {
                format!("bad argument #{index} (number has no integer representation)")
            }
            kind => format!(
                "bad argument #{index} (number expected, got {})",
                kind.name()
            ),
        })
    }

    pub fn check_bytes(&self, index: c_int) -> Result<&[u8], String> {
        self.bytes(index).ok_or_else(|| {
            format!(
                "bad argument #{index} (string expected, got {})",
                self.kind(index).name()
            )
        })
    }

    pub fn check_text(&self, index: c_int) -> Result<String, String> {
        Ok(String::from_utf8_lossy(self.check_bytes(index)?).into_owned())
    }

    pub fn opt_text(&self, index: c_int, fallback: &str) -> Result<String, String> {
        if self.is_none_or_nil(index) {
            Ok(fallback.to_owned())
        } else {
            self.check_text(index)
        }
    }

    pub fn table_flag(&mut self, index: c_int, field: &str) -> bool {
        if !self.is_table(index) {
            return false;
        }

        self.get_field(index, field);
        let flag = self.to_bool(-1);
        self.pop(1);

        flag
    }
}
