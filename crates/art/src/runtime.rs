use std::ffi::{CStr, c_char};
use std::mem::transmute;
use std::sync::{Mutex, OnceLock, PoisonError};

use crate::method::{ArtMethod, Layout};
use crate::registry::{self, Record};
use crate::runtime_hooks;
use crate::symbols::Symbols;
use crate::trampoline;

const THREAD: &str = "_ZN3art6Thread14CurrentFromGdbEv";
const SUSPEND: &str = "_ZN3art16ScopedSuspendAllC2EPKcb";
const RESUME: &str = "_ZN3art16ScopedSuspendAllD2Ev";
const ENTER_GC_SECTION: &str =
    "_ZN3art2gc23ScopedGCCriticalSectionC2EPNS_6ThreadENS0_7GcCauseENS0_13CollectorTypeE";
const LEAVE_GC_SECTION: &str = "_ZN3art2gc23ScopedGCCriticalSectionD2Ev";
const CLASS_DEFINITION: &str = "_ZN3art6mirror5Class11GetClassDefEv";
const NOT_INTRINSIC: &str = "_ZN3art9ArtMethod15SetNotIntrinsicEv";

const RUNTIME: &str = "_ZN3art7Runtime9instance_E";
const SET_DEBUGGABLE: &str = "_ZN3art7Runtime17SetJavaDebuggableEb";
const SET_DEBUG_STATE: &str =
    "_ZN3art7Runtime20SetRuntimeDebugStateENS0_17RuntimeDebugStateE";
const RUNTIME_WORDS: usize = 512;
const NOT_DEBUGGABLE: i32 = 0;
const JAVA_DEBUGGABLE: i32 = 1;

const GC_CAUSE_DEBUGGER: i32 = 10;
const COLLECTOR_DEBUGGER: i32 = 9;
const SCOPE_WORDS: usize = 8;

const REQUIRED: [&str; 6] = [
    THREAD,
    SUSPEND,
    RESUME,
    ENTER_GC_SECTION,
    LEAVE_GC_SECTION,
    CLASS_DEFINITION,
];

#[derive(Clone, Copy)]
pub struct Device {
    pub sdk: u32,
    pub debuggable: bool,
}

type ScopeBuffer = [usize; SCOPE_WORDS];

struct Functions {
    thread: unsafe extern "C" fn() -> usize,
    suspend: unsafe extern "C" fn(*mut ScopeBuffer, *const c_char, bool),
    resume: unsafe extern "C" fn(*mut ScopeBuffer),
    enter_gc_section: unsafe extern "C" fn(*mut ScopeBuffer, usize, i32, i32),
    leave_gc_section: unsafe extern "C" fn(*mut ScopeBuffer),
    class_definition: unsafe extern "C" fn(usize) -> usize,
    not_intrinsic: Option<unsafe extern "C" fn(ArtMethod)>,
    entry_offset: u8,
}

static FUNCTIONS: OnceLock<Functions> = OnceLock::new();

impl Functions {
    fn resolve(symbols: &Symbols, layout: &Layout) -> Result<Self, String> {
        let address = |name: &str| {
            symbols
                .address(name)
                .ok_or_else(|| format!("libart.so has no {name}"))
        };

        unsafe {
            Ok(Self {
                thread: transmute::<usize, unsafe extern "C" fn() -> usize>(address(THREAD)?),
                suspend: transmute::<
                    usize,
                    unsafe extern "C" fn(*mut ScopeBuffer, *const c_char, bool),
                >(address(SUSPEND)?),
                resume: transmute::<usize, unsafe extern "C" fn(*mut ScopeBuffer)>(address(
                    RESUME,
                )?),
                enter_gc_section: transmute::<
                    usize,
                    unsafe extern "C" fn(*mut ScopeBuffer, usize, i32, i32),
                >(address(ENTER_GC_SECTION)?),
                leave_gc_section: transmute::<usize, unsafe extern "C" fn(*mut ScopeBuffer)>(
                    address(LEAVE_GC_SECTION)?,
                ),
                class_definition: transmute::<usize, unsafe extern "C" fn(usize) -> usize>(
                    address(CLASS_DEFINITION)?,
                ),
                not_intrinsic: symbols
                    .address(NOT_INTRINSIC)
                    .map(|found| transmute::<usize, unsafe extern "C" fn(ArtMethod)>(found)),
                entry_offset: u8::try_from(layout.entry_offset())
                    .map_err(|_| "ArtMethod is too large")?,
            })
        }
    }
}

fn functions() -> &'static Functions {
    FUNCTIONS.get().expect("ART functions")
}

pub fn class_definition(class: usize) -> usize {
    unsafe { (functions().class_definition)(class) }
}

struct Stopped {
    gc: Box<ScopeBuffer>,
    suspension: Box<ScopeBuffer>,
}

impl Stopped {
    fn new(cause: &'static CStr) -> Self {
        let mut scope = Self {
            gc: Box::new([0; SCOPE_WORDS]),
            suspension: Box::new([0; SCOPE_WORDS]),
        };
        let functions = functions();
        unsafe {
            (functions.enter_gc_section)(
                &raw mut *scope.gc,
                (functions.thread)(),
                GC_CAUSE_DEBUGGER,
                COLLECTOR_DEBUGGER,
            );
            (functions.suspend)(&raw mut *scope.suspension, cause.as_ptr(), false);
        }
        scope
    }
}

impl Drop for Stopped {
    fn drop(&mut self) {
        let functions = functions();
        unsafe {
            (functions.resume)(&raw mut *self.suspension);
            (functions.leave_gc_section)(&raw mut *self.gc);
        }
    }
}

pub fn install(layout: Layout, device: Device) -> Result<(), String> {
    if FUNCTIONS.get().is_some() {
        return Ok(());
    }

    let mut groups: Vec<Vec<&'static str>> = REQUIRED.iter().map(|name| vec![*name]).collect();
    groups.push(vec![NOT_INTRINSIC]);
    groups.extend(runtime_hooks::symbol_groups(device));

    if device.debuggable {
        groups.push(vec![RUNTIME]);
        groups.push(vec![SET_DEBUGGABLE, SET_DEBUG_STATE]);
    }

    let symbols = Symbols::load(&groups)?;
    let layout = layout.remember();
    let resolved = Functions::resolve(&symbols, layout)?;
    FUNCTIONS.get_or_init(|| resolved);
    let _stopped = Stopped::new(c"astral init");
    runtime_hooks::install(&symbols, device)?;

    if device.debuggable {
        leave_debuggable(&symbols)?;
    }

    Ok(())
}

fn debug_state_offset(set_state: unsafe extern "C" fn(*mut u8, i32)) -> Option<usize> {
    let mut runtime = Box::new([0u64; RUNTIME_WORDS]);
    unsafe { set_state(runtime.as_mut_ptr().cast(), JAVA_DEBUGGABLE) };
    let bytes: Vec<u8> = runtime.iter().flat_map(|word| word.to_le_bytes()).collect();
    bytes
        .chunks_exact(size_of::<i32>())
        .position(|word| word == JAVA_DEBUGGABLE.to_le_bytes())
        .map(|index| index * size_of::<i32>())
}

fn leave_debuggable(symbols: &Symbols) -> Result<(), String> {
    let instance = symbols.address(RUNTIME).ok_or("libart.so has no runtime")?;
    let runtime = unsafe { *(instance as *const *mut u8) };

    if let Some(set) = symbols.address(SET_DEBUGGABLE) {
        let set = unsafe { transmute::<usize, unsafe extern "C" fn(*mut u8, bool)>(set) };
        unsafe { set(runtime, false) };
        return Ok(());
    }

    let set_state = symbols
        .address(SET_DEBUG_STATE)
        .ok_or("libart.so cannot change its debug state")?;
    let set_state = unsafe { transmute::<usize, unsafe extern "C" fn(*mut u8, i32)>(set_state) };
    let offset = debug_state_offset(set_state).ok_or("ART's debug state was not found")?;
    unsafe { runtime.add(offset).cast::<i32>().write(NOT_DEBUGGABLE) };

    Ok(())
}

struct Pool {
    next: usize,
    end: usize,
}

static POOL: Mutex<Pool> = Mutex::new(Pool { next: 0, end: 0 });

fn trampoline_to(hook: ArtMethod) -> Option<usize> {
    let mut pool = POOL.lock().unwrap_or_else(PoisonError::into_inner);

    if pool.next + trampoline::SIZE > pool.end {
        let page = astral_hook::page_size();
        pool.next = astral_hook::allocate(page)?;
        pool.end = pool.next + page;
    }

    let address = pool.next;
    pool.next += trampoline::SIZE;
    let code = trampoline::native(hook.address() as u64, functions().entry_offset);
    astral_hook::write_fresh(address, &code);

    Some(address)
}

pub fn hook(target: ArtMethod, hook: ArtMethod, backup: ArtMethod) -> Result<(), String> {
    if registry::backup_of(target).is_some() || registry::target_of(target).is_some() {
        return Err("The method is already hooked".into());
    }

    let entry = trampoline_to(hook).ok_or("Failed to map a trampoline")?;
    let target_class = class_definition(target.declaring_class());
    let hooker_class = class_definition(hook.declaring_class());

    {
        let _stopped = Stopped::new(c"astral hook");

        match functions().not_intrinsic {
            Some(clear) => unsafe { clear(target) },
            None => target.clear_intrinsic(),
        }

        target.back_up_to(backup);
        target.set_entry_point(entry);
    }

    registry::record(&Record {
        target,
        backup,
        target_class,
        hooker_class,
    });

    Ok(())
}
