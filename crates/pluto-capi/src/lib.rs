mod auxiliary;
mod debug;
mod libraries;
mod stack;
mod state;
mod varargs;

pub use astral_pluto_vm::{HeldTables, SharedCode, Str, Trace, TracedFrame, chunk_id, marks};
pub use stack::{
    PAUSED, call_pausable, can_preempt, get_field, load_shared, mark_task, memory,
    new_sharing_state, resume_paused, running_place, set_field, set_memory_limit, take_trace,
};
pub use state::LuaState;

pub type Integer = i64;
pub type Number = f64;
pub type Alloc = unsafe extern "C" fn(
    *mut core::ffi::c_void,
    *mut core::ffi::c_void,
    usize,
    usize,
) -> *mut core::ffi::c_void;
pub type CFunction = unsafe extern "C" fn(*mut LuaState) -> core::ffi::c_int;
pub type Hook = unsafe extern "C" fn(*mut LuaState, *mut core::ffi::c_void);
pub type Writer = unsafe extern "C" fn(
    *mut LuaState,
    *const core::ffi::c_void,
    usize,
    *mut core::ffi::c_void,
) -> core::ffi::c_int;

pub const OK: core::ffi::c_int = 0;
pub const ERRRUN: core::ffi::c_int = 2;
pub const ERRSYNTAX: core::ffi::c_int = 3;
pub const MULTRET: core::ffi::c_int = -1;
pub const REGISTRYINDEX: core::ffi::c_int = -(core::ffi::c_int::MAX / 2 + 1000);
pub const RIDX_MAINTHREAD: Integer = 1;
pub const RIDX_GLOBALS: Integer = 2;
