use crate::marks::{self, Marks};
use crate::origins::{self, Origin};
use crate::text::Str;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::mem::ManuallyDrop;
use std::ops::Deref;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use crate::links::{Link, Linked, Tracked};
use crate::shared::ProtoRef;
use crate::table::Table;
use crate::vm::{Coroutine, Error, Vm};

pub type TableRef = Rc<Tracked<RefCell<Table>>>;
pub type CellRef = Rc<Tracked<RefCell<Upvalue>>>;
pub type NativeFn = dyn Fn(&mut Vm, Vec<Value>) -> Result<Vec<Value>, Error>;

pub enum Upvalue {
    Open(usize, usize),
    Closed(Value),
}

pub struct Closure {
    link: Link,
    pub proto: ProtoRef,
    pub upvalues: Vec<CellRef>,
}

impl Closure {
    pub(crate) fn new(proto: ProtoRef, upvalues: Vec<CellRef>) -> Rc<Closure> {
        Rc::new(Closure {
            link: Link::default(),
            proto,
            upvalues,
        })
    }
}

unsafe impl Linked for Closure {
    const LINK: usize = std::mem::offset_of!(Closure, link);
}

pub struct Userdata {
    object: Rc<dyn Any>,
    size: Cell<usize>,
    pub meta: RefCell<Option<TableRef>>,
    /// What it was made or changed with, which text read from it carries on.
    pub marks: Cell<Marks>,
    pub(crate) origin: Cell<Origin>,
    graveyard: RefCell<Option<Graveyard>>,
}

/// Where userdata with a `__gc` metamethod goes when nothing points to it any more.
pub(crate) type Graveyard = Rc<RefCell<Vec<Value>>>;

impl Userdata {
    pub fn holding<T: Any>(value: T) -> Userdata {
        Userdata::holding_sized(value, 0)
    }

    /// Holds a value that keeps `bytes` more somewhere else, which count against the memory limit.
    pub fn holding_sized<T: Any>(value: T, bytes: usize) -> Userdata {
        let size = size_of::<T>() + bytes;
        crate::memory::grew(size);

        Userdata {
            object: Rc::new(value),
            size: Cell::new(size),
            meta: RefCell::new(None),
            marks: Cell::new(marks::current()),
            origin: Cell::new(origins::current()),
            graveyard: RefCell::new(None),
        }
    }

    pub fn object<T: Any>(&self) -> Option<Rc<T>> {
        self.object.clone().downcast().ok()
    }

    fn address(&self) -> usize {
        Rc::as_ptr(&self.object).cast::<()>() as usize
    }

    pub fn size(&self) -> usize {
        self.size.get()
    }

    /// Counts the value again after it grew or shrank.
    pub fn resize(&self, bytes: usize) {
        crate::memory::resized(self.size.replace(bytes), bytes);
    }

    pub(crate) fn finalize_into(&self, graveyard: Option<Graveyard>) {
        *self.graveyard.borrow_mut() = graveyard;
    }
}

impl Drop for Userdata {
    fn drop(&mut self) {
        if let Some(graveyard) = self.graveyard.get_mut().take()
            && let Ok(mut buried) = graveyard.try_borrow_mut()
        {
            buried.push(Value::Userdata(Rc::new(Userdata {
                object: self.object.clone(),
                size: Cell::new(self.size.get()),
                meta: RefCell::new(self.meta.get_mut().take()),
                marks: Cell::new(self.marks.get()),
                origin: Cell::new(self.origin.get()),
                graveyard: RefCell::new(None),
            })));
            return;
        }

        crate::memory::shrank(self.size.get());
    }
}

pub type QuickFn = dyn Fn(&mut Vm, usize, usize) -> Result<usize, Error>;

pub const FALLBACK: usize = usize::MAX;

pub struct Native {
    pub name: &'static str,
    pub call: Box<NativeFn>,
    pub quick: Option<Box<QuickFn>>,
    /// Takes its arguments from the stack at a base and leaves its results there, for host code
    /// that keeps a stack of its own. Unlike `quick` it may fail, call back or yield.
    pub host: Option<Box<QuickFn>>,
    /// The marks of the call that made it, such as the text a `gmatch` iterator walks.
    pub marks: Marks,
    pub(crate) origin: Origin,
    held: Option<Rc<[Value]>>,
}

impl Native {
    /// The values it was made with and that nothing else shares, which the garbage collector
    /// follows.
    pub(crate) fn held(&self) -> &[Value] {
        self.held.as_deref().unwrap_or_default()
    }
}

#[repr(transparent)]
pub struct Value(u64);

const _: () = assert!(size_of::<Value>() == 8);

const TAG_SHIFT: u32 = 48;
const PAYLOAD_MASK: u64 = (1 << TAG_SHIFT) - 1;
const QUIET_NAN: u64 = 0x7FF8 << TAG_SHIFT;
const SIGN: u64 = 1 << 63;

const INT_TAG: u64 = 0xFFFF;
const NIL_TAG: u64 = 0xFFFE;
const BOOL_TAG: u64 = 0xFFFD;
const LIGHT_TAG: u64 = 0xFFFC;
const WIDE_TAG: u64 = 0x7FF9;
const STR_TAG: u64 = 0x7FFA;
const TABLE_TAG: u64 = 0x7FFB;
const LUA_TAG: u64 = 0x7FFC;
const NATIVE_TAG: u64 = 0x7FFD;
const THREAD_TAG: u64 = 0x7FFE;
const USERDATA_TAG: u64 = 0x7FFF;

pub struct Held<'a, T> {
    value: ManuallyDrop<T>,
    borrowed: PhantomData<&'a T>,
}

impl<T> Deref for Held<'_, T> {
    type Target = T;

    #[inline(always)]
    fn deref(&self) -> &T {
        &self.value
    }
}

pub enum Kind<'a> {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Held<'a, Str>),
    Table(Held<'a, TableRef>),
    Lua(Held<'a, Rc<Closure>>),
    Native(Held<'a, Rc<Native>>),
    Thread(Held<'a, Rc<RefCell<Coroutine>>>),
    Userdata(Held<'a, Rc<Userdata>>),
    LightUserdata(usize),
}

impl Kind<'_> {
    pub fn to_value(&self) -> Value {
        match self {
            Kind::Nil => Value::Nil,
            Kind::Bool(value) => Value::Bool(*value),
            Kind::Int(value) => Value::Int(*value),
            Kind::Float(value) => Value::Float(*value),
            Kind::Str(text) => Value::Str((**text).clone()),
            Kind::Table(table) => Value::Table((**table).clone()),
            Kind::Lua(closure) => Value::Lua((**closure).clone()),
            Kind::Native(native) => Value::Native((**native).clone()),
            Kind::Thread(thread) => Value::Thread((**thread).clone()),
            Kind::Userdata(userdata) => Value::Userdata((**userdata).clone()),
            Kind::LightUserdata(address) => Value::LightUserdata(*address),
        }
    }

    pub fn type_name(&self) -> &'static str {
        self.to_value().type_name()
    }

    pub fn to_number(&self) -> Option<Value> {
        self.to_value().to_number()
    }

    pub fn to_integer(&self) -> Option<i64> {
        self.to_value().to_integer()
    }

    pub fn to_float(&self) -> Option<f64> {
        self.to_value().to_float()
    }
}

#[cfg(not(astral_hwasan))]
mod pointer_tag {
    #[inline(always)]
    pub fn without(address: usize) -> usize {
        address
    }

    #[inline(always)]
    pub fn restored(address: usize) -> usize {
        address
    }
}

/// HWASan keeps a tag in a pointer's top byte, where a value keeps its type.
#[cfg(astral_hwasan)]
mod pointer_tag {
    const TOP_BYTE: u32 = 56;
    const GRANULE_SHIFT: u32 = 4;

    unsafe extern "C" {
        static __hwasan_shadow_memory_dynamic_address: usize;
    }

    pub fn without(address: usize) -> usize {
        address & !(0xFF << TOP_BYTE)
    }

    #[sanitize(hwaddress = "off")]
    pub fn restored(address: usize) -> usize {
        let shadow = unsafe { __hwasan_shadow_memory_dynamic_address } + (address >> GRANULE_SHIFT);
        let tag = unsafe { *(shadow as *const u8) };

        address | (usize::from(tag) << TOP_BYTE)
    }
}

#[inline(always)]
fn boxed<T>(tag: u64, pointer: T) -> Value {
    const { assert!(size_of::<T>() == size_of::<usize>()) };
    let address = pointer_tag::without(unsafe {
        std::mem::transmute_copy::<T, usize>(&ManuallyDrop::new(pointer))
    }) as u64;
    assert!(
        address <= PAYLOAD_MASK,
        "pluto-vm needs 48-bit heap addresses"
    );
    Value((tag << TAG_SHIFT) | address)
}

#[cold]
#[inline(never)]
fn wide(value: i64) -> Value {
    boxed(WIDE_TAG, Rc::new(value))
}

#[inline(always)]
fn inline(tag: u64, payload: u64) -> Value {
    Value((tag << TAG_SHIFT) | (payload & PAYLOAD_MASK))
}

impl Default for Value {
    #[inline(always)]
    fn default() -> Value {
        Value::Nil
    }
}

#[allow(non_snake_case, non_upper_case_globals)]
impl Value {
    pub const Nil: Value = Value(NIL_TAG << TAG_SHIFT);

    #[inline(always)]
    pub fn Bool(value: bool) -> Value {
        inline(BOOL_TAG, value as u64)
    }

    #[inline(always)]
    pub fn Int(value: i64) -> Value {
        if (value << 16) >> 16 == value {
            inline(INT_TAG, value as u64)
        } else {
            wide(value)
        }
    }

    #[inline(always)]
    pub fn Float(value: f64) -> Value {
        let bits = value.to_bits();

        if value.is_nan() {
            Value((bits & SIGN) | QUIET_NAN)
        } else {
            Value(bits)
        }
    }

    #[inline(always)]
    pub fn Str(text: Str) -> Value {
        boxed(STR_TAG, text)
    }

    #[inline(always)]
    pub fn Table(table: TableRef) -> Value {
        boxed(TABLE_TAG, table)
    }

    #[inline(always)]
    pub fn Lua(closure: Rc<Closure>) -> Value {
        boxed(LUA_TAG, closure)
    }

    #[inline(always)]
    pub fn Native(native: Rc<Native>) -> Value {
        boxed(NATIVE_TAG, native)
    }

    #[inline(always)]
    pub fn Thread(thread: Rc<RefCell<Coroutine>>) -> Value {
        boxed(THREAD_TAG, thread)
    }

    #[inline(always)]
    pub fn Userdata(userdata: Rc<Userdata>) -> Value {
        boxed(USERDATA_TAG, userdata)
    }

    #[inline(always)]
    pub fn LightUserdata(address: usize) -> Value {
        let address = pointer_tag::without(address);
        assert!(
            address as u64 <= PAYLOAD_MASK,
            "pluto-vm needs 48-bit addresses"
        );
        inline(LIGHT_TAG, address as u64)
    }
}

impl Value {
    #[inline(always)]
    pub(crate) fn bits(&self) -> u64 {
        self.0
    }

    #[inline(always)]
    pub(crate) unsafe fn from_bits(bits: u64) -> Value {
        Value(bits)
    }

    #[inline(always)]
    fn tag(&self) -> u64 {
        self.0 >> TAG_SHIFT
    }

    #[inline(always)]
    fn address(&self) -> usize {
        (self.0 & PAYLOAD_MASK) as usize
    }

    #[inline(always)]
    fn light_address(&self) -> usize {
        match self.address() {
            0 => 0,
            address => pointer_tag::restored(address),
        }
    }

    #[inline(always)]
    fn held<T>(&self) -> Held<'_, T> {
        Held {
            value: ManuallyDrop::new(unsafe {
                std::mem::transmute_copy::<usize, T>(&pointer_tag::restored(self.address()))
            }),
            borrowed: PhantomData,
        }
    }

    #[inline(always)]
    fn is_float(&self) -> bool {
        (self.tag() & 0x7FFF) < WIDE_TAG
    }

    #[inline(always)]
    pub(crate) fn is_scalar(&self) -> bool {
        self.tag().wrapping_sub(WIDE_TAG) >= 7
    }

    #[inline(always)]
    pub fn is_str(&self) -> bool {
        self.tag() == STR_TAG
    }

    #[inline(always)]
    pub fn same_str(&self, other: &Value) -> bool {
        self.0 == other.0 && self.is_str()
    }

    #[inline(always)]
    pub fn str_bytes(&self) -> Option<&[u8]> {
        let text = self.str_ref()?;
        Some(unsafe { std::slice::from_raw_parts(Str::as_ptr(&text), text.len()) })
    }

    #[inline(always)]
    pub fn is_int(&self) -> bool {
        self.tag() == INT_TAG || self.tag() == WIDE_TAG
    }

    #[inline(always)]
    pub fn int(&self) -> Option<i64> {
        match self.tag() {
            INT_TAG => Some(((self.0 << 16) as i64) >> 16),
            WIDE_TAG => Some(*self.held::<Rc<i64>>().value.as_ref()),
            _ => None,
        }
    }

    #[inline(always)]
    pub fn float(&self) -> Option<f64> {
        self.is_float().then(|| f64::from_bits(self.0))
    }

    #[inline(always)]
    pub fn bool(&self) -> Option<bool> {
        (self.tag() == BOOL_TAG).then_some(self.0 & 1 == 1)
    }

    #[inline(always)]
    pub fn str_ref(&self) -> Option<Held<'_, Str>> {
        (self.tag() == STR_TAG).then(|| self.held())
    }

    #[inline(always)]
    pub fn table(&self) -> Option<Held<'_, TableRef>> {
        (self.tag() == TABLE_TAG).then(|| self.held())
    }

    #[inline(always)]
    pub fn lua(&self) -> Option<Held<'_, Rc<Closure>>> {
        (self.tag() == LUA_TAG).then(|| self.held())
    }

    #[inline(always)]
    pub fn is_lua(&self) -> bool {
        self.tag() == LUA_TAG
    }

    #[inline(always)]
    pub(crate) unsafe fn into_lua_unchecked(self) -> Rc<Closure> {
        let closure = ManuallyDrop::into_inner(self.held::<Rc<Closure>>().value);
        std::mem::forget(self);
        closure
    }

    #[inline(always)]
    pub fn into_lua(self) -> Result<Rc<Closure>, Value> {
        if self.tag() != LUA_TAG {
            return Err(self);
        }

        let closure = ManuallyDrop::into_inner(self.held::<Rc<Closure>>().value);
        std::mem::forget(self);
        Ok(closure)
    }

    #[inline(always)]
    pub(crate) fn small_ints(left: &Value, right: &Value) -> Option<(i64, i64)> {
        ((left.0 & right.0) >> TAG_SHIFT == INT_TAG).then_some((
            ((left.0 << 16) as i64) >> 16,
            ((right.0 << 16) as i64) >> 16,
        ))
    }

    #[inline(always)]
    pub(crate) fn small_triple(
        first: &Value,
        second: &Value,
        third: &Value,
    ) -> Option<(i64, i64, i64)> {
        ((first.0 & second.0 & third.0) >> TAG_SHIFT == INT_TAG).then_some((
            ((first.0 << 16) as i64) >> 16,
            ((second.0 << 16) as i64) >> 16,
            ((third.0 << 16) as i64) >> 16,
        ))
    }

    #[inline(always)]
    pub(crate) fn small(value: i64) -> Option<Value> {
        Value::fits_inline(value).then(|| inline(INT_TAG, value as u64))
    }

    #[inline(always)]
    pub(crate) fn fits_inline(value: i64) -> bool {
        (value << 16) >> 16 == value
    }

    #[inline(always)]
    pub(crate) unsafe fn set_small_int(&mut self, value: i64) {
        self.0 = (INT_TAG << TAG_SHIFT) | (value as u64 & PAYLOAD_MASK);
    }

    #[inline(always)]
    pub(crate) fn floats(left: &Value, right: &Value) -> Option<(f64, f64)> {
        (left.is_float() && right.is_float())
            .then_some((f64::from_bits(left.0), f64::from_bits(right.0)))
    }

    #[inline(always)]
    pub(crate) fn widened_floats(left: &Value, right: &Value) -> Option<(f64, f64)> {
        Some((left.widened()?, right.widened()?))
    }

    #[inline(always)]
    fn widened(&self) -> Option<f64> {
        if self.is_float() {
            return Some(f64::from_bits(self.0));
        }

        if self.tag() != INT_TAG {
            return None;
        }

        Some((((self.0 << 16) as i64) >> 16) as f64)
    }

    #[inline(always)]
    pub fn kind(&self) -> Kind<'_> {
        let tag = self.tag();

        if tag == INT_TAG {
            return Kind::Int(((self.0 << 16) as i64) >> 16);
        }

        if (tag & 0x7FFF) < WIDE_TAG {
            return Kind::Float(f64::from_bits(self.0));
        }

        match (tag & 7) | ((tag >> 12) & 8) {
            1 => Kind::Int(*self.held::<Rc<i64>>().value.as_ref()),
            2 => Kind::Str(self.held()),
            3 => Kind::Table(self.held()),
            4 => Kind::Lua(self.held()),
            5 => Kind::Native(self.held()),
            6 => Kind::Thread(self.held()),
            7 => Kind::Userdata(self.held()),
            12 => Kind::LightUserdata(self.light_address()),
            13 => Kind::Bool(self.0 & 1 == 1),
            _ => Kind::Nil,
        }
    }

    #[inline(always)]
    pub(crate) fn copy_scalar_into(&self, target: &mut Value) -> bool {
        if !self.is_scalar() || !target.is_scalar() {
            return false;
        }

        target.0 = self.0;
        true
    }

    #[inline(always)]
    pub(crate) fn release(self) {
        drop(self)
    }

    /// The count that every counted object starts with.
    #[inline(always)]
    unsafe fn strong(&self) -> &AtomicUsize {
        unsafe { &*(pointer_tag::restored(self.address()) as *const AtomicUsize) }
    }

    /// Lets every thread use a constant from now on. It is never freed.
    pub(crate) fn share(&self) {
        if let Some(text) = self.str_ref() {
            Str::share(&text);
        } else if self.tag() == WIDE_TAG {
            unsafe { self.strong() }.store(crate::shared::SHARED_COUNT, Relaxed);
        }
    }

    #[inline(always)]
    pub(crate) fn duplicate(&self) -> Value {
        self.clone()
    }

    #[inline(always)]
    pub(crate) fn store(&mut self, value: Value) {
        *self = value;
    }

    /// Frees the value. A long chain, such as a linked list, is freed piece by piece, since
    /// every link would otherwise take more of the native stack.
    #[cold]
    #[inline(never)]
    fn release_last(&mut self) {
        if matches!(self.tag(), WIDE_TAG | STR_TAG) {
            return self.release_whole();
        }

        RELEASING.with(|releasing| {
            let depth = releasing.depth.get();

            if depth >= MAX_RELEASE_DEPTH && self.release_later(releasing) {
                return;
            }

            releasing.depth.set(depth + 1);
            self.release_whole();

            if depth == 0 && releasing.is_behind.replace(false) {
                while let Some(value) = UNRELEASED.with(|values| values.borrow_mut().pop()) {
                    drop(value);
                }
            }

            releasing.depth.set(depth);
        });
    }

    fn release_later(&self, releasing: &Releasing) -> bool {
        let is_kept = UNRELEASED
            .try_with(|values| values.borrow_mut().push(Value(self.0)))
            .is_ok();
        releasing
            .is_behind
            .set(is_kept || releasing.is_behind.get());
        is_kept
    }

    #[inline(always)]
    fn release_whole(&mut self) {
        let address = pointer_tag::restored(self.address());

        unsafe {
            match self.tag() {
                WIDE_TAG => drop(std::mem::transmute_copy::<usize, Rc<i64>>(&address)),
                STR_TAG => drop(std::mem::transmute_copy::<usize, Str>(&address)),
                TABLE_TAG => drop(std::mem::transmute_copy::<usize, TableRef>(&address)),
                LUA_TAG => drop(std::mem::transmute_copy::<usize, Rc<Closure>>(&address)),
                NATIVE_TAG => drop(std::mem::transmute_copy::<usize, Rc<Native>>(&address)),
                THREAD_TAG => drop(std::mem::transmute_copy::<usize, Rc<RefCell<Coroutine>>>(
                    &address,
                )),
                _ => drop(std::mem::transmute_copy::<usize, Rc<Userdata>>(&address)),
            }
        }
    }
}

const MAX_RELEASE_DEPTH: usize = 100;

struct Releasing {
    depth: Cell<usize>,
    is_behind: Cell<bool>,
}

thread_local! {
    static RELEASING: Releasing = const {
        Releasing {
            depth: Cell::new(0),
            is_behind: Cell::new(false),
        }
    };
    static UNRELEASED: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
}

impl Clone for Value {
    #[inline(always)]
    fn clone(&self) -> Value {
        if !self.is_scalar() {
            crate::shared::retain(unsafe { self.strong() });
        }

        Value(self.0)
    }
}

impl Drop for Value {
    #[inline(always)]
    fn drop(&mut self) {
        if !self.is_scalar() && crate::shared::release(unsafe { self.strong() }) {
            self.release_last();
        }
    }
}

impl Value {
    pub fn str(text: &str) -> Value {
        Value::Str(Str::from(text.as_bytes()))
    }

    pub fn bytes(bytes: &[u8]) -> Value {
        Value::Str(Str::from(bytes))
    }

    pub fn native(
        name: &'static str,
        call: impl Fn(&mut Vm, Vec<Value>) -> Result<Vec<Value>, Error> + 'static,
    ) -> Value {
        Value::Native(Rc::new(Native {
            name,
            call: Box::new(call),
            quick: None,
            host: None,
            marks: marks::current(),
            origin: origins::current(),
            held: None,
        }))
    }

    pub fn native_with_quick(
        name: &'static str,
        call: impl Fn(&mut Vm, Vec<Value>) -> Result<Vec<Value>, Error> + 'static,
        quick: impl Fn(&mut Vm, usize, usize) -> Result<usize, Error> + 'static,
    ) -> Value {
        Value::Native(Rc::new(Native {
            name,
            call: Box::new(call),
            quick: Some(Box::new(quick)),
            host: None,
            marks: marks::current(),
            origin: origins::current(),
            held: None,
        }))
    }

    /// A native function that uses the values in `held`. The garbage collector sees them, so a
    /// function that leads back to itself through them is still let go.
    pub fn native_holding(
        name: &'static str,
        held: Vec<Value>,
        call: impl Fn(&mut Vm, &[Value], Vec<Value>) -> Result<Vec<Value>, Error> + 'static,
    ) -> Value {
        let held: Rc<[Value]> = held.into();
        let used = held.clone();

        Value::Native(Rc::new(Native {
            name,
            call: Box::new(move |vm, arguments| call(vm, &used, arguments)),
            quick: None,
            host: None,
            marks: marks::current(),
            origin: origins::current(),
            held: Some(held),
        }))
    }

    /// Like `native_holding`, for host code that also takes calls straight from the stack.
    pub fn native_from_host(
        name: &'static str,
        held: Vec<Value>,
        call: impl Fn(&mut Vm, &Rc<[Value]>, Vec<Value>) -> Result<Vec<Value>, Error> + 'static,
        host: impl Fn(&mut Vm, &Rc<[Value]>, usize, usize) -> Result<usize, Error> + 'static,
    ) -> Value {
        let held: Rc<[Value]> = held.into();
        let (used, shared) = (held.clone(), held.clone());

        Value::Native(Rc::new(Native {
            name,
            call: Box::new(move |vm, arguments| call(vm, &used, arguments)),
            quick: None,
            host: Some(Box::new(move |vm, base, count| {
                host(vm, &shared, base, count)
            })),
            marks: marks::current(),
            origin: origins::current(),
            held: Some(held),
        }))
    }

    /// A native function that also answers straight from its arguments, or declines with `None`.
    pub fn native_answering(
        name: &'static str,
        call: impl Fn(&mut Vm, Vec<Value>) -> Result<Vec<Value>, Error> + 'static,
        answer: impl Fn(&[Value]) -> Option<Value> + 'static,
    ) -> Value {
        Value::native_with_quick(name, call, move |vm, base, count| {
            let Some(value) = vm.stack.get(base..base + count).and_then(&answer) else {
                return Ok(FALLBACK);
            };

            vm.quick_put(base, value)?;
            Ok(1)
        })
    }

    #[inline(always)]
    pub fn truthy(&self) -> bool {
        self.0 != Value::Nil.0 && self.0 != Value::Bool(false).0
    }

    #[inline(always)]
    pub fn is_nil(&self) -> bool {
        self.0 == Value::Nil.0
    }

    pub fn type_name(&self) -> &'static str {
        match self.kind() {
            Kind::Nil => "nil",
            Kind::Bool(_) => "boolean",
            Kind::Int(_) | Kind::Float(_) => "number",
            Kind::Str(_) => "string",
            Kind::Table(_) => "table",
            Kind::Lua(_) | Kind::Native(_) => "function",
            Kind::Thread(_) => "thread",
            Kind::Userdata(_) | Kind::LightUserdata(_) => "userdata",
        }
    }

    pub fn identity(&self) -> usize {
        match self.kind() {
            Kind::Table(table) => Rc::as_ptr(&table) as *const u8 as usize,
            Kind::Lua(closure) => Rc::as_ptr(&closure) as *const u8 as usize,
            Kind::Native(native) => Rc::as_ptr(&native) as *const u8 as usize,
            Kind::Str(string) => Str::as_ptr(&string) as usize,
            Kind::Thread(thread) => Rc::as_ptr(&thread) as *const u8 as usize,
            Kind::Userdata(userdata) => userdata.address(),
            Kind::LightUserdata(address) => address,
            _ => 0,
        }
    }

    /// Whether both are the very same object or the same small value.
    #[inline(always)]
    pub(crate) fn is_same(&self, other: &Value) -> bool {
        self.0 == other.0
    }

    pub fn raw_equals(&self, other: &Value) -> bool {
        if self.0 == other.0 {
            return !self.is_float() || !f64::from_bits(self.0).is_nan();
        }

        match (self.kind(), other.kind()) {
            (Kind::Int(left), Kind::Int(right)) => left == right,
            (Kind::Float(left), Kind::Float(right)) => left == right,
            (Kind::Int(int), Kind::Float(float)) | (Kind::Float(float), Kind::Int(int)) => {
                float_equals_int(float, int)
            }
            (Kind::Str(left), Kind::Str(right)) => *left == *right,
            _ => false,
        }
    }

    pub fn to_number(&self) -> Option<Value> {
        match self.kind() {
            Kind::Int(_) | Kind::Float(_) => Some(self.clone()),
            Kind::Str(text) => parse_number(&text),
            _ => None,
        }
    }

    pub fn to_float(&self) -> Option<f64> {
        match self.to_number()?.kind() {
            Kind::Int(int) => Some(int as f64),
            Kind::Float(float) => Some(float),
            _ => None,
        }
    }

    pub fn to_integer(&self) -> Option<i64> {
        match self.to_number()?.kind() {
            Kind::Int(int) => Some(int),
            Kind::Float(float) => float_to_int(float),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<Str> {
        match self.kind() {
            Kind::Str(text) => Some((*text).clone()),
            Kind::Int(_) | Kind::Float(_) => Some(Str::from(number_text(self).as_bytes())),
            _ => None,
        }
    }
}

pub fn float_equals_int(float: f64, int: i64) -> bool {
    float_to_int(float) == Some(int)
}

pub fn float_to_int(float: f64) -> Option<i64> {
    if float.fract() == 0.0
        && (-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&float)
    {
        Some(float as i64)
    } else {
        None
    }
}

pub fn format_float(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }

    if value.is_infinite() {
        return if value < 0.0 { "-inf" } else { "inf" }.to_owned();
    }

    let short = format_g(value, 15, false);

    let mut text = if short.parse::<f64>().ok() == Some(value) {
        short
    } else {
        format_g(value, 17, false)
    };

    if !text.contains(['.', 'e', 'n', 'i']) {
        text.push_str(".0");
    }

    text
}

pub fn format_g(value: f64, precision: usize, alternate: bool) -> String {
    let precision = precision.max(1);

    if value == 0.0 {
        let zero = if value.is_sign_negative() { "-0" } else { "0" };
        return if alternate {
            format!("{zero}.{}", "0".repeat(precision - 1))
        } else {
            zero.to_owned()
        };
    }

    let exponent = format!("{:.*e}", precision - 1, value);
    let (mantissa, power) = exponent.split_once('e').unwrap_or((&exponent, "0"));
    let power: i32 = power.parse().unwrap_or(0);

    if power < -4 || power >= precision as i32 {
        let mantissa = if alternate {
            mantissa.to_owned()
        } else {
            trim_zeros(mantissa)
        };

        let sign = if power < 0 { '-' } else { '+' };
        return format!("{mantissa}e{sign}{:02}", power.abs());
    }

    let decimals = (precision as i32 - 1 - power).max(0) as usize;
    let fixed = format!("{value:.decimals$}");

    if alternate { fixed } else { trim_zeros(&fixed) }
}

fn trim_zeros(text: &str) -> String {
    if !text.contains('.') {
        return text.to_owned();
    }

    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

pub fn number_text(value: &Value) -> String {
    match value.kind() {
        Kind::Int(int) => int.to_string(),
        Kind::Float(float) => format_float(float),
        _ => String::new(),
    }
}

pub fn parse_number(text: &[u8]) -> Option<Value> {
    let text = std::str::from_utf8(text)
        .ok()?
        .trim_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);

    let (negative, body) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };

    if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        if hex.is_empty() || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return parse_hex_float(hex, negative);
        }

        let mut value: u64 = 0;

        for digit in hex.bytes() {
            value = value
                .wrapping_mul(16)
                .wrapping_add(u64::from((digit as char).to_digit(16)?));
        }

        let value = value as i64;
        return Some(Value::Int(if negative {
            value.wrapping_neg()
        } else {
            value
        }));
    }

    if body.is_empty() || body.starts_with(['+', '-']) {
        return None;
    }

    if body.bytes().all(|byte| byte.is_ascii_digit())
        && let Ok(int) = text.parse::<i64>()
    {
        return Some(Value::Int(int));
    }

    let lowered = body.to_ascii_lowercase();

    if lowered.contains("inf")
        || lowered.contains("nan")
        || body.ends_with(['e', 'E', '.']) && body == "."
    {
        return None;
    }

    if !body
        .bytes()
        .all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'e' | b'E' | b'+' | b'-'))
    {
        return None;
    }

    text.parse::<f64>().ok().map(Value::Float)
}

fn parse_hex_float(hex: &str, negative: bool) -> Option<Value> {
    let (mantissa, exponent) = match hex.find(['p', 'P']) {
        Some(at) => (&hex[..at], hex[at + 1..].parse::<i32>().ok()?),
        None => (hex, 0),
    };

    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));

    if whole.is_empty() && fraction.is_empty() {
        return None;
    }

    let mut value = 0.0f64;

    for digit in whole.chars() {
        value = value * 16.0 + f64::from(digit.to_digit(16)?);
    }

    let mut scale = 1.0 / 16.0;

    for digit in fraction.chars() {
        value += f64::from(digit.to_digit(16)?) * scale;
        scale /= 16.0;
    }

    let value = value * 2f64.powi(exponent);

    Some(Value::Float(if negative { -value } else { value }))
}

fn escape_byte(byte: u8, next: Option<&u8>, out: &mut Vec<u8>) {
    let text = if next.is_some_and(u8::is_ascii_digit) {
        format!("\\{byte:03}")
    } else {
        format!("\\{byte}")
    };

    out.extend_from_slice(text.as_bytes());
}

fn quote_with(bytes: &[u8], keeps: impl Fn(usize) -> bool) -> Vec<u8> {
    let new_line: &[u8] = if bytes.first() == Some(&b'\x1b') {
        b"\\n"
    } else {
        b"\\\n"
    };

    let mut out = vec![b'"'];

    for (at, byte) in bytes.iter().enumerate() {
        match byte {
            b'"' | b'\\' => out.extend([b'\\', *byte]),
            b'\n' => out.extend_from_slice(new_line),
            byte if byte.is_ascii_control() || !(byte.is_ascii() || keeps(at)) => {
                escape_byte(*byte, bytes.get(at + 1), &mut out);
            }
            byte => out.push(*byte),
        }
    }

    out.push(b'"');
    out
}

/// Writes a string as a literal that reads back as the same bytes.
pub fn quote(bytes: &[u8]) -> Vec<u8> {
    quote_with(bytes, |_| true)
}

/// Like `quote`, with every byte that is not part of valid UTF-8 written as an escape.
pub fn quote_utf8(bytes: &[u8]) -> Vec<u8> {
    let mut valid = vec![false; bytes.len()];
    let mut at = 0;

    for chunk in bytes.utf8_chunks() {
        let end = at + chunk.valid().len();
        valid[at..end].fill(true);
        at = end + chunk.invalid().len();
    }

    quote_with(bytes, |at| valid[at])
}
