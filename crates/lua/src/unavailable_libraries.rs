use core::ffi::{CStr, c_char, c_int};
use core::ptr::null;

use super::api::{CFunction, LuaState, luaL_error};

#[repr(C)]
pub struct Registration {
    name: *const c_char,
    function: Option<CFunction>,
}

#[repr(C)]
pub struct ConstexprLibrary {
    name: *const c_char,
    functions: *const Registration,
}

#[repr(C)]
pub struct PreloadedLibrary {
    library: ConstexprLibrary,
    open: CFunction,
}

unsafe impl Sync for Registration {}
unsafe impl Sync for ConstexprLibrary {}
unsafe impl Sync for PreloadedLibrary {}

static NO_FUNCTIONS: [Registration; 1] = [Registration {
    name: null(),
    function: None,
}];

unsafe extern "C" fn open_unavailable(state: *mut LuaState) -> c_int {
    unsafe {
        luaL_error(
            state,
            c"this Pluto library is not available to astral plugins".as_ptr(),
        )
    }
}

const fn library(name: &'static CStr) -> ConstexprLibrary {
    ConstexprLibrary {
        name: name.as_ptr(),
        functions: NO_FUNCTIONS.as_ptr(),
    }
}

const fn unavailable(name: &'static CStr) -> PreloadedLibrary {
    PreloadedLibrary {
        library: library(name),
        open: open_unavailable,
    }
}

macro_rules! unavailable {
    ($($static:ident, $symbol:literal, $name:literal;)*) => {
        $(
            #[used]
            #[unsafe(export_name = $symbol)]
            static $static: PreloadedLibrary = unavailable($name);
        )*

        static ANCHOR: [&PreloadedLibrary; 11] = [$(&$static),*];
    };
}

unavailable! {
    JSON, "_ZN5Pluto14preloaded_jsonE", c"json";
    ASSERT, "_ZN5Pluto16preloaded_assertE", c"assert";
    REGEX, "_ZN5Pluto15preloaded_regexE", c"regex";
    VECTOR3, "_ZN5Pluto17preloaded_vector3E", c"vector3";
    STAR, "_ZN5Pluto14preloaded_starE", c"star";
    CAT, "_ZN5Pluto13preloaded_catE", c"cat";
    HTTP, "_ZN5Pluto14preloaded_httpE", c"http";
    SCHEDULER, "_ZN5Pluto19preloaded_schedulerE", c"scheduler";
    FFI, "_ZN5Pluto13preloaded_ffiE", c"ffi";
    WASM, "_ZN5Pluto14preloaded_wasmE", c"wasm";
    SOCKET, "_ZN5Pluto16preloaded_socketE", c"socket";
}

#[used]
#[unsafe(export_name = "_ZN5Pluto12constexpr_ioE")]
static IO: ConstexprLibrary = library(c"io");

pub fn keep_linked() {
    core::hint::black_box((&ANCHOR, &IO));
}
