use std::ffi::c_void;
use std::mem::transmute;
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};

use crate::method::ArtMethod;
use crate::registry::{self, Scope};
use crate::runtime::{Device, class_definition};
use crate::symbols::Symbols;

const ANDROID_11: u32 = 30;
const ANDROID_13: u32 = 33;
const ANDROID_14: u32 = 34;
const ANDROID_17: u32 = 37;

const VISIBLY_INITIALIZED: u8 = 15;
const INITIALIZED: u8 = 14;
const OPTIMIZED: i32 = 2;
const OPTIMIZED_AFTER_BASELINE: i32 = 3;

struct Original(AtomicUsize);

impl Original {
    const fn new() -> Self {
        Self(AtomicUsize::new(0))
    }

    fn get(&self) -> usize {
        loop {
            match self.0.load(Ordering::Acquire) {
                0 => std::thread::yield_now(),
                address => return address,
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Replacement {
    symbol: &'static str,
    function: usize,
    original: &'static Original,
}

type Alternatives = &'static [fn() -> Replacement];

macro_rules! replacement {
    (
        $name:ident, $symbol:literal,
        |$original:ident, $($argument:ident: $kind:ty),+| -> $returns:ty $body:block
    ) => {
        fn $name() -> Replacement {
            static ORIGINAL: Original = Original::new();

            unsafe extern "C" fn replace($($argument: $kind),+) -> $returns {
                let $original = unsafe {
                    transmute::<usize, unsafe extern "C" fn($($kind),+) -> $returns>(ORIGINAL.get())
                };
                $body
            }

            Replacement {
                symbol: $symbol,
                function: replace as *const () as usize,
                original: &ORIGINAL,
            }
        }
    };
}

fn hooked_or_same(method: ArtMethod) -> ArtMethod {
    registry::backup_of(method).unwrap_or(method)
}

static INITIALIZED_STATUS: AtomicI32 = AtomicI32::new(0);

replacement!(
    set_class_status,
    "_ZN3art6mirror5Class9SetStatusENS_6HandleIS1_EENS_11ClassStatusEPNS_6ThreadE",
    |original, class: *const u32, status: u8, thread: usize| -> () {
        if i32::from(status) == INITIALIZED_STATUS.load(Ordering::Relaxed) {
            let mirror = unsafe { *class } as usize;
            registry::save_entry_points(class_definition(mirror), thread);
        }

        unsafe { original(class, status, thread) }
    }
);

replacement!(
    fixup_with_thread,
    "_ZN3art11ClassLinker22FixupStaticTrampolinesEPNS_6ThreadENS_6ObjPtrINS_6mirror5ClassEEE",
    |original, linker: usize, thread: usize, class: usize| -> () {
        unsafe { original(linker, thread, class) };
        registry::restore_entry_points(Scope::Class(class_definition(class)));
    }
);

replacement!(
    fixup_pointer,
    "_ZN3art11ClassLinker22FixupStaticTrampolinesENS_6ObjPtrINS_6mirror5ClassEEE",
    |original, linker: usize, class: usize| -> () {
        unsafe { original(linker, class) };
        registry::restore_entry_points(Scope::Class(class_definition(class)));
    }
);

replacement!(
    fixup_raw,
    "_ZN3art11ClassLinker22FixupStaticTrampolinesEPNS_6mirror5ClassE",
    |original, linker: usize, class: usize| -> () {
        unsafe { original(linker, class) };
        registry::restore_entry_points(Scope::Class(class_definition(class)));
    }
);

replacement!(
    adjust_visibility,
    "_ZN3art11ClassLinker26VisiblyInitializedCallback29AdjustThreadVisibilityCounterEPNS_6ThreadEl",
    |original, callback: usize, thread: usize, adjustment: isize| -> () {
        unsafe { original(callback, thread, adjustment) };
        registry::restore_entry_points(Scope::Thread(thread));
    }
);

replacement!(
    mark_visible,
    "_ZN3art11ClassLinker26VisiblyInitializedCallback22MarkVisiblyInitializedEPNS_6ThreadE",
    |original, callback: usize, thread: usize| -> () {
        unsafe { original(callback, thread) };
        registry::restore_entry_points(Scope::Thread(thread));
    }
);

replacement!(
    use_interpreter,
    "_ZN3art11ClassLinker30ShouldUseInterpreterEntrypointEPNS_9ArtMethodEPKv",
    |original, method: ArtMethod, code: *const c_void| -> bool {
        if !code.is_null() && registry::backup_of(method).is_some() {
            return false;
        }

        unsafe { original(method, code) }
    }
);

replacement!(
    register_native_with_linker,
    "_ZN3art11ClassLinker14RegisterNativeEPNS_6ThreadEPNS_9ArtMethodEPKv",
    |original, linker: usize, thread: usize, method: ArtMethod, native: *const c_void|
        -> *const c_void {
        unsafe { original(linker, thread, hooked_or_same(method), native) }
    }
);

replacement!(
    register_native,
    "_ZN3art9ArtMethod14RegisterNativeEPKv",
    |original, method: ArtMethod, native: *const c_void| -> *const c_void {
        unsafe { original(hooked_or_same(method), native) }
    }
);

replacement!(
    unregister_native_with_linker,
    "_ZN3art11ClassLinker16UnregisterNativeEPNS_6ThreadEPNS_9ArtMethodE",
    |original, linker: usize, thread: usize, method: ArtMethod| -> () {
        unsafe { original(linker, thread, hooked_or_same(method)) }
    }
);

replacement!(
    unregister_native,
    "_ZN3art9ArtMethod16UnregisterNativeEv",
    |original, method: ArtMethod| -> () { unsafe { original(hooked_or_same(method)) } }
);

const MOVE_CODE: &str =
    "_ZN3art3jit12JitCodeCache18MoveObsoleteMethodEPNS_9ArtMethodES3_";
static MOVE_CODE_FUNCTION: Original = Original::new();

fn move_compiled_code(cache: usize) {
    let move_code = unsafe {
        transmute::<usize, unsafe extern "C" fn(usize, ArtMethod, ArtMethod)>(
            MOVE_CODE_FUNCTION.get(),
        )
    };

    for (target, backup) in registry::take_moved() {
        unsafe { move_code(cache, target, backup) };
    }
}

replacement!(
    collect_cache,
    "_ZN3art3jit12JitCodeCache19GarbageCollectCacheEPNS_6ThreadE",
    |original, cache: usize, thread: usize| -> () {
        move_compiled_code(cache);
        unsafe { original(cache, thread) }
    }
);

replacement!(
    do_collection,
    "_ZN3art3jit12JitCodeCache12DoCollectionEPNS_6ThreadE",
    |original, cache: usize, thread: usize| -> () {
        move_compiled_code(cache);
        unsafe { original(cache, thread) }
    }
);

const BASELINE: &str =
    "_ZN3art3jit3Jit26EnqueueBaselineCompilationEPNS_9ArtMethodEPNS_6ThreadE";
static OPTIMIZED_KIND: AtomicI32 = AtomicI32::new(OPTIMIZED);

replacement!(
    enqueue_optimized,
    "_ZN3art3jit3Jit27EnqueueOptimizedCompilationEPNS_9ArtMethodEPNS_6ThreadE",
    |original, jit: usize, method: ArtMethod, thread: usize| -> () {
        let method = registry::target_of(method).unwrap_or(method);
        unsafe { original(jit, method, thread) }
    }
);

replacement!(
    add_compile_task,
    "_ZN3art3jit3Jit14AddCompileTaskEPNS_6ThreadEPNS_9ArtMethodENS_15CompilationKindEb",
    |original, jit: usize, thread: usize, method: ArtMethod, kind: i32, precompile: bool| -> () {
        let method = if kind == OPTIMIZED_KIND.load(Ordering::Relaxed) && !precompile {
            hooked_or_same(method)
        } else {
            method
        };
        unsafe { original(jit, thread, method, kind, precompile) }
    }
);

fn updated_method(method: ArtMethod, code: usize) -> Option<ArtMethod> {
    if registry::target_of(method).is_some() {
        return None;
    }

    match registry::backup_of(method) {
        Some(backup) if method.entry_point() != code => Some(backup),
        _ => Some(method),
    }
}

replacement!(
    reinitialize_code,
    "_ZN3art15instrumentation15Instrumentation23ReinitializeMethodsCodeEPNS_9ArtMethodE",
    |original, instrumentation: usize, method: ArtMethod| -> () {
        if let Some(method) = updated_method(method, 0) {
            unsafe { original(instrumentation, method) };
        }
    }
);

replacement!(
    initialize_code,
    "_ZN3art15instrumentation15Instrumentation21InitializeMethodsCodeEPNS_9ArtMethodEPKv",
    |original, instrumentation: usize, method: ArtMethod, code: usize| -> () {
        if let Some(method) = updated_method(method, code) {
            unsafe { original(instrumentation, method, code) };
        }
    }
);

replacement!(
    interpreter_code,
    "_ZN3art15instrumentation15Instrumentation40UpdateMethodsCodeToInterpreterEntryPointEPNS_9ArtMethodE",
    |original, instrumentation: usize, method: ArtMethod| -> () {
        if let Some(method) = updated_method(method, 0) {
            unsafe { original(instrumentation, method) };
        }
    }
);

unsafe fn report_target(method: *mut ArtMethod) {
    unsafe {
        if let Some(target) = registry::target_of(*method) {
            *method = target;
        }
    }
}

replacement!(
    encode_id_with_class,
    "_ZN3art3jni12JniIdManager15EncodeGenericIdINS_9ArtMethodEEEmNS_6HandleINS_6mirror5ClassEEENS_16ReflectiveHandleIT_EE",
    |original, manager: usize, class: usize, method: *mut ArtMethod| -> usize {
        unsafe {
            report_target(method);
            original(manager, class, method)
        }
    }
);

replacement!(
    encode_id,
    "_ZN3art3jni12JniIdManager15EncodeGenericIdINS_9ArtMethodEEEmNS_16ReflectiveHandleIT_EE",
    |original, manager: usize, method: *mut ArtMethod| -> usize {
        unsafe {
            report_target(method);
            original(manager, method)
        }
    }
);

struct Guard {
    what: &'static str,
    alternatives: Alternatives,
    required: bool,
    applies: fn(Device) -> bool,
}

const fn always(_: Device) -> bool {
    true
}

static GUARDS: [Guard; 11] = [
    Guard {
        what: "class initialization",
        alternatives: &[set_class_status],
        required: true,
        applies: always,
    },
    Guard {
        what: "interpreter entry points",
        alternatives: &[use_interpreter],
        required: false,
        applies: |device| device.sdk < ANDROID_13,
    },
    Guard {
        what: "static entry points",
        alternatives: &[fixup_with_thread, fixup_pointer, fixup_raw],
        required: false,
        applies: always,
    },
    Guard {
        what: "native registration",
        alternatives: &[register_native_with_linker, register_native],
        required: true,
        applies: always,
    },
    Guard {
        what: "native unregistration",
        alternatives: &[unregister_native_with_linker, unregister_native],
        required: true,
        applies: always,
    },
    Guard {
        what: "visible initialization",
        alternatives: &[adjust_visibility, mark_visible],
        required: false,
        applies: |device| device.sdk >= ANDROID_11 && cfg!(target_arch = "aarch64"),
    },
    Guard {
        what: "compiled code collection",
        alternatives: &[collect_cache, do_collection],
        required: true,
        applies: always,
    },
    Guard {
        what: "optimized compilation",
        alternatives: &[enqueue_optimized],
        required: false,
        applies: |device| device.sdk <= ANDROID_14,
    },
    Guard {
        what: "compile tasks",
        alternatives: &[add_compile_task],
        required: false,
        applies: |device| device.sdk <= ANDROID_14,
    },
    Guard {
        what: "debuggable code",
        alternatives: &[reinitialize_code, initialize_code, interpreter_code],
        required: true,
        applies: |device| device.debuggable,
    },
    Guard {
        what: "method identifiers",
        alternatives: &[encode_id_with_class, encode_id],
        required: false,
        applies: |device| device.debuggable && device.sdk >= ANDROID_11,
    },
];

fn guards(device: Device) -> impl Iterator<Item = &'static Guard> {
    GUARDS.iter().filter(move |guard| (guard.applies)(device))
}

pub fn symbol_groups(device: Device) -> Vec<Vec<&'static str>> {
    guards(device)
        .map(|guard| {
            guard
                .alternatives
                .iter()
                .map(|replacement| replacement().symbol)
                .collect()
        })
        .chain([vec![MOVE_CODE], vec![BASELINE]])
        .collect()
}

fn replace(symbols: &Symbols, guard: &Guard) -> Result<(), String> {
    for alternative in guard.alternatives {
        let replacement = alternative();

        let Some(address) = symbols.address(replacement.symbol) else {
            continue;
        };

        match astral_hook::hook(address, replacement.function) {
            Ok(original) => {
                replacement
                    .original
                    .0
                    .store(original, Ordering::Release);
                return Ok(());
            }
            Err(error) if guard.required => return Err(format!("{}: {error}", guard.what)),
            Err(_) => {}
        }
    }

    if guard.required {
        Err(format!("libart.so has no function for {}", guard.what))
    } else {
        Ok(())
    }
}

pub fn install(symbols: &Symbols, device: Device) -> Result<(), String> {
    let status = if device.sdk >= ANDROID_11 {
        VISIBLY_INITIALIZED
    } else {
        INITIALIZED
    };
    INITIALIZED_STATUS.store(i32::from(status), Ordering::Relaxed);

    if device.sdk >= ANDROID_17 || symbols.address(BASELINE).is_some() {
        OPTIMIZED_KIND.store(OPTIMIZED_AFTER_BASELINE, Ordering::Relaxed);
    }

    let move_code = symbols
        .address(MOVE_CODE)
        .ok_or("libart.so cannot move compiled code")?;
    MOVE_CODE_FUNCTION.0.store(move_code, Ordering::Release);

    guards(device).try_for_each(|guard| replace(symbols, guard))
}
