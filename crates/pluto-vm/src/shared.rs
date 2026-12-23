use std::ops::Deref;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};

use hashbrown::HashSet;

use crate::load::{Interner, Proto};
use crate::text::Str;
use crate::value::Value;
use crate::vm::Vm;

/// Marks what every VM shares. It is negative as a signed number, and such a count is never
/// written again, so threads don't slow each other down over it.
pub(crate) const SHARED_COUNT: usize = usize::MAX;

#[inline(always)]
pub(crate) fn retain(count: &AtomicUsize) {
    let current = count.load(Relaxed).cast_signed();

    if current >= 0 {
        count.store((current + 1).cast_unsigned(), Relaxed);
    }
}

/// Gives one reference back and tells whether it was the last.
#[inline(always)]
pub(crate) fn release(count: &AtomicUsize) -> bool {
    let current = count.load(Relaxed).cast_signed();

    if current > 1 {
        count.store((current - 1).cast_unsigned(), Relaxed);
        return false;
    }

    current >= 0
}

/// Where a field was last found. It is checked on every use, so VMs may share and overwrite it.
pub struct Hint(AtomicU32);

impl Hint {
    pub(crate) fn unknown() -> Hint {
        Hint(AtomicU32::new(u32::MAX))
    }

    #[inline(always)]
    pub(crate) fn get(&self) -> u32 {
        self.0.load(Relaxed)
    }

    #[inline(always)]
    pub(crate) fn set(&self, slot: u32) {
        if self.get() != slot {
            self.0.store(slot, Relaxed);
        }
    }
}

struct Counted {
    strong: AtomicUsize,
    proto: Proto,
}

/// A counted pointer to a function's code, which `SharedCode` keeps alive for good.
pub struct ProtoRef(NonNull<Counted>);

impl ProtoRef {
    pub(crate) fn new(proto: Proto) -> ProtoRef {
        ProtoRef(NonNull::from(Box::leak(Box::new(Counted {
            strong: AtomicUsize::new(1),
            proto,
        }))))
    }

    fn strong(&self) -> &AtomicUsize {
        unsafe { &self.0.as_ref().strong }
    }

    pub(crate) fn as_ptr(this: &ProtoRef) -> *const Proto {
        &raw const **this
    }

    pub(crate) fn ptr_eq(left: &ProtoRef, right: &ProtoRef) -> bool {
        left.0 == right.0
    }
}

impl Deref for ProtoRef {
    type Target = Proto;

    #[inline(always)]
    fn deref(&self) -> &Proto {
        unsafe { &self.0.as_ref().proto }
    }
}

impl Clone for ProtoRef {
    #[inline(always)]
    fn clone(&self) -> ProtoRef {
        retain(self.strong());
        ProtoRef(self.0)
    }
}

impl Drop for ProtoRef {
    #[inline(always)]
    fn drop(&mut self) {
        if release(self.strong()) {
            drop(unsafe { Box::from_raw(self.0.as_ptr()) });
        }
    }
}

/// Code that every VM of the process runs from one read-only copy, on any thread. It is never
/// freed and never compiled to machine code.
pub struct SharedCode {
    main: ProtoRef,
    strings: HashSet<Str>,
}

unsafe impl Send for SharedCode {}
unsafe impl Sync for SharedCode {}

impl SharedCode {
    pub fn load(bytecode: &[u8]) -> Result<SharedCode, String> {
        crate::memory::uncounted(|| {
            let mut interner = Interner::default();
            let mut main = crate::load::read(bytecode, &mut interner)?;
            share(&mut main);
            let strings = interner.into_strings();
            strings.iter().for_each(Str::share);
            let main = ProtoRef::new(main);
            main.strong().store(SHARED_COUNT, Relaxed);

            Ok(SharedCode { main, strings })
        })
    }

    pub(crate) fn string(&self, bytes: &[u8]) -> Option<&Str> {
        self.strings.get(bytes)
    }
}

fn share(proto: &mut Proto) {
    proto.is_shared = true;
    Str::share(&proto.source);
    proto.constants.iter().for_each(Value::share);
    proto
        .locals
        .iter()
        .for_each(|local| Str::share(&local.name));
    proto
        .upvalues
        .iter()
        .filter_map(|upvalue| upvalue.name.as_ref())
        .for_each(Str::share);

    for child in &mut proto.protos {
        share(unsafe { &mut child.0.as_mut().proto });
        child.strong().store(SHARED_COUNT, Relaxed);
    }
}

impl Vm {
    /// Makes a VM that finds the strings of `code` before it makes its own.
    pub fn sharing(code: &'static SharedCode) -> Vm {
        let mut vm = Vm::with_interner(Interner::sharing(code));
        crate::base::install(&mut vm);
        vm
    }

    pub fn load_shared(&mut self, code: &'static SharedCode) -> Value {
        self.main_closure(code.main.clone())
    }
}
