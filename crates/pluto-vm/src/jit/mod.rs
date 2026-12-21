#[cfg(all(
    target_arch = "aarch64",
    any(target_os = "macos", target_os = "linux", target_os = "android")
))]
mod native;

#[cfg(not(all(
    target_arch = "aarch64",
    any(target_os = "macos", target_os = "linux", target_os = "android")
)))]
#[path = "disabled.rs"]
mod native;

pub(crate) use native::{
    AVAILABLE, Loops, enter_function, note_back_edge, resume_loop, resume_word, run_loop,
};

pub(crate) const HOT_TRIPS: u64 = 32;

#[cfg_attr(
    not(all(
        target_arch = "aarch64",
        any(target_os = "macos", target_os = "linux", target_os = "android")
    )),
    allow(dead_code)
)]
pub(crate) struct Frame<'a> {
    pub regs: *mut crate::value::Value,
    pub consts: *const crate::value::Value,
    pub upvalues: &'a [std::rc::Rc<std::cell::RefCell<crate::value::Upvalue>>],
    pub intrinsics: &'a [(crate::value::Value, Intrinsic)],
    pub room: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Intrinsic {
    Whole,
    Abs,
    Max,
    Min,
}

impl Intrinsic {
    pub(crate) fn named(name: &str) -> Option<Intrinsic> {
        Some(match name {
            "floor" | "ceil" | "tointeger" => Intrinsic::Whole,
            "abs" => Intrinsic::Abs,
            "max" => Intrinsic::Max,
            "min" => Intrinsic::Min,
            _ => return None,
        })
    }

    #[cfg_attr(
        not(all(
            target_arch = "aarch64",
            any(target_os = "macos", target_os = "linux", target_os = "android")
        )),
        allow(dead_code)
    )]
    pub(crate) fn arity(self) -> usize {
        match self {
            Intrinsic::Whole | Intrinsic::Abs => 1,
            Intrinsic::Max | Intrinsic::Min => 2,
        }
    }
}
