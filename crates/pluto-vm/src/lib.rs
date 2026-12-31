#![feature(explicit_tail_calls, rust_preserve_none_cc)]
#![cfg_attr(astral_hwasan, feature(sanitize))]
#![allow(incomplete_features)]

mod base;
mod baseextra;
mod debuglib;
mod dump;
mod fast;
mod fuse;
mod gc;
mod jit;
mod links;
mod load;
pub mod marks;
mod mathlib;
mod memory;
mod meter;
mod op;

#[cfg_attr(not(feature = "origins"), path = "no_origins.rs")]
pub mod origins;

mod packed;
mod packlib;
pub mod pattern;
pub mod randomness;
mod shape;
mod shared;
mod sizes;
mod stack;
mod stringextra;
mod stringlib;
mod table;
mod tableextra;
mod tablelib;
mod text;
mod threads;
mod trace;
mod trampoline;
mod utf8lib;
mod value;
mod vm;

#[cfg(target_arch = "wasm32")]
mod wasm;

pub use dump::dump;
pub use load::{Interner, Proto, load};
pub use marks::Marks;
pub use origins::Origin;
pub use shared::{ProtoRef, SharedCode};
pub use stringlib::values_in_format;
pub use table::{Table, hash_bytes};
pub use text::Str;
pub use trace::{HeldTables, Trace, TracedFrame, TracedLocal};
pub use value::{Closure, Held, Kind, TableRef, Userdata, Value, float_to_int, parse_number};

pub use vm::{
    Error, Failing, FrameInfo, HookEvent, HookFn, HookMask, Pausable, ReplacedHook, Vm, chunk_id,
    display,
};

impl Vm {
    pub fn new() -> Vm {
        let mut vm = Vm::bare();
        base::install(&mut vm);
        vm.share_library_names();
        vm
    }

    pub fn run(&mut self, source: &[u8], chunkname: &str) -> Result<Vec<Value>, Error> {
        let function = self.load(source, chunkname)?;
        self.call(function, Vec::new())
    }
}

impl Default for Vm {
    fn default() -> Vm {
        Vm::new()
    }
}

pub fn run_to_string(source: &[u8], chunkname: &str) -> String {
    let printed = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = printed.clone();
    let mut vm = Vm::new();
    vm.output = Box::new(move |bytes| sink.borrow_mut().extend_from_slice(bytes));

    if let Err(error) = vm.run(source, chunkname) {
        let message = match error.value().kind() {
            Kind::Str(text) => String::from_utf8_lossy(&text).into_owned(),
            other => format!("(error object is a {} value)", other.type_name()),
        };

        printed
            .borrow_mut()
            .extend_from_slice(format!("error: {message}\n").as_bytes());
    }

    let bytes = printed.borrow().clone();
    String::from_utf8_lossy(&bytes).into_owned()
}
