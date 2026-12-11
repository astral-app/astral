use std::ffi::{CString, c_char, c_int, c_void};
use std::sync::atomic::{AtomicPtr, Ordering};

const ART_LIBRARY: &std::ffi::CStr = c"libart.so";
const XDL_DEFAULT: c_int = 0;

static ART: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

mod backend {
    use std::ffi::c_void;

    pub fn hook(target: *mut c_void, replacement: *mut c_void) -> *mut c_void {
        astral_hook::hook(target as usize, replacement as usize)
            .map_or(std::ptr::null_mut(), |trampoline| trampoline as *mut c_void)
    }

    pub fn unhook(target: *mut c_void) -> bool {
        astral_hook::unhook(target as usize)
    }
}

unsafe extern "C" {
    fn xdl_open(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn xdl_sym(handle: *mut c_void, symbol: *const c_char, size: *mut usize) -> *mut c_void;
    fn xdl_dsym(handle: *mut c_void, symbol: *const c_char, size: *mut usize) -> *mut c_void;
    fn xdl_dsym_prefix(handle: *mut c_void, symbol: *const c_char, size: *mut usize)
    -> *mut c_void;
}

pub fn open_art() -> bool {
    if !ART.load(Ordering::Acquire).is_null() {
        return true;
    }

    let handle = unsafe { xdl_open(ART_LIBRARY.as_ptr(), XDL_DEFAULT) };

    if handle.is_null() {
        return false;
    }

    ART.store(handle, Ordering::Release);

    true
}

#[unsafe(no_mangle)]
extern "C" fn astral_inline_hook(target: *mut c_void, replacement: *mut c_void) -> *mut c_void {
    backend::hook(target, replacement)
}

#[unsafe(no_mangle)]
extern "C" fn astral_inline_unhook(target: *mut c_void) -> bool {
    backend::unhook(target)
}

type Fallback = unsafe extern "C" fn(*mut c_void, *const c_char, *mut usize) -> *mut c_void;

fn art_lookup(name: *const c_char, length: usize, fallback: Fallback) -> *mut c_void {
    let handle = ART.load(Ordering::Acquire);
    let bytes = unsafe { std::slice::from_raw_parts(name.cast::<u8>(), length) };

    let Ok(symbol) = CString::new(bytes) else {
        return std::ptr::null_mut();
    };

    let found = unsafe { xdl_sym(handle, symbol.as_ptr(), std::ptr::null_mut()) };

    if !found.is_null() {
        return found;
    }

    unsafe { fallback(handle, symbol.as_ptr(), std::ptr::null_mut()) }
}

#[unsafe(no_mangle)]
extern "C" fn astral_art_symbol(name: *const c_char, length: usize) -> *mut c_void {
    art_lookup(name, length, xdl_dsym)
}

#[unsafe(no_mangle)]
extern "C" fn astral_art_symbol_prefix(prefix: *const c_char, length: usize) -> *mut c_void {
    art_lookup(prefix, length, xdl_dsym_prefix)
}
