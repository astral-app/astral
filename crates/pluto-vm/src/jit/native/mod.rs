mod compile;
mod helpers;
mod layout;
mod memory;
mod patch;
mod stencils;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::OnceLock;

use crate::fuse::OP_FORLOOP_JIT;
use crate::load::Proto;
use crate::value::Value;
use compile::{Compiled, compile};

const OPCODE_MASK: u32 = 0x7f;

#[derive(Default)]
pub(crate) struct Loops {
    compiled: RefCell<Vec<(usize, Option<Rc<Compiled>>)>>,
    any: Cell<bool>,
}

fn stencils_usable() -> bool {
    static USABLE: OnceLock<bool> = OnceLock::new();
    *USABLE.get_or_init(patch::stencils_match)
}

impl Loops {
    fn known(&self, prep: usize) -> Option<Rc<Compiled>> {
        self.compiled
            .borrow()
            .iter()
            .find(|(pc, _)| *pc == prep)
            .and_then(|(_, known)| known.clone())
    }

    fn compiled(&self, proto: &Proto, prep: usize) -> Option<Rc<Compiled>> {
        if let Some((_, known)) = self.compiled.borrow().iter().find(|(pc, _)| *pc == prep) {
            return known.clone();
        }
        let built = stencils_usable()
            .then(|| compile(proto, prep))
            .flatten()
            .map(Rc::new);
        if let Some(compiled) = &built {
            route_back_edge(proto, compiled);
        }
        self.any.set(self.any.get() || built.is_some());
        self.compiled.borrow_mut().push((prep, built.clone()));
        built
    }
}

fn route_back_edge(proto: &Proto, compiled: &Compiled) {
    let region = compiled.region();
    let end = *region.end();
    for pc in region {
        proto.fast_code[pc].set(proto.code[pc]);
    }
    proto.fast_code[end].set((proto.code[end] & !OPCODE_MASK) | OP_FORLOOP_JIT);
}

fn restore_fusions(proto: &Proto, compiled: &Compiled) {
    let fused = crate::fuse::fast_code(&proto.code);
    for pc in compiled.region() {
        proto.fast_code[pc].set(fused[pc]);
    }
}

pub(crate) const AVAILABLE: bool = true;

pub(crate) fn run_loop(
    proto: &Proto,
    regs: *mut Value,
    consts: *const Value,
    prep: usize,
) -> Option<usize> {
    let compiled = proto
        .jit
        .compiled(proto, prep)
        .filter(|compiled| !compiled.retired())?;
    Some(compiled.run(regs, consts))
}

pub(crate) fn resume_loop(
    proto: &Proto,
    regs: *mut Value,
    consts: *const Value,
    prep: usize,
) -> Option<usize> {
    if !proto.jit.any.get() {
        return None;
    }
    let compiled = proto.jit.known(prep)?;
    if compiled.retired() {
        restore_fusions(proto, &compiled);
        return None;
    }
    Some(compiled.run(regs, consts))
}
