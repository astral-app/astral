mod compile;
mod helpers;
mod layout;
mod memory;
mod patch;
mod stencils;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::OnceLock;

use crate::fuse::{OP_FORLOOP_JIT, OP_JIT_ENTER};
use crate::load::Proto;
use crate::value::Value;
use compile::{Compiled, compile, compile_function};

const OPCODE_MASK: u32 = 0x7f;
const HOT_BACK_EDGES: u32 = 32;

struct Function {
    compiled: Compiled,
    originals: Vec<(usize, u32)>,
}

#[derive(Default)]
pub(crate) struct Loops {
    compiled: RefCell<Vec<(usize, Option<Rc<Compiled>>)>>,
    any: Cell<bool>,
    back_edges: Cell<u32>,
    function: RefCell<Option<Rc<Function>>>,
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

fn patch_entries(proto: &Proto, compiled: Compiled) -> Function {
    let originals = compiled
        .entry_pcs()
        .map(|pc| (pc, proto.fast_code[pc].get()))
        .collect::<Vec<_>>();
    for &(pc, word) in &originals {
        proto.fast_code[pc].set((word & !OPCODE_MASK) | OP_JIT_ENTER);
    }
    Function {
        compiled,
        originals,
    }
}

fn unpatch_entries(proto: &Proto, function: &Function) {
    for &(pc, word) in &function.originals {
        if proto.fast_code[pc].get() & OPCODE_MASK == OP_JIT_ENTER {
            proto.fast_code[pc].set(word);
        }
    }
}

pub(crate) fn note_back_edge(proto: &Proto) {
    let taken = proto.jit.back_edges.get();
    if taken > HOT_BACK_EDGES {
        return;
    }
    proto.jit.back_edges.set(taken + 1);
    if taken + 1 != HOT_BACK_EDGES || !stencils_usable() {
        return;
    }
    let Some(compiled) = compile_function(proto) else {
        return;
    };
    *proto.jit.function.borrow_mut() = Some(Rc::new(patch_entries(proto, compiled)));
}

pub(crate) fn enter_function(
    proto: &Proto,
    regs: *mut Value,
    consts: *const Value,
    pc: usize,
) -> Option<usize> {
    let function = proto.jit.function.borrow().clone()?;
    if function.compiled.retired() {
        unpatch_entries(proto, &function);
        *proto.jit.function.borrow_mut() = None;
        return None;
    }
    function.compiled.run_at(regs, consts, pc)
}

pub(crate) fn resume_word(proto: &Proto, pc: usize) -> u32 {
    let word = proto.fast_code[pc].get();
    if word & OPCODE_MASK != OP_JIT_ENTER {
        return word;
    }
    proto
        .jit
        .function
        .borrow()
        .as_ref()
        .and_then(|function| {
            function
                .originals
                .iter()
                .find(|(entry, _)| *entry == pc)
                .map(|(_, original)| *original)
        })
        .unwrap_or(proto.code[pc])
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
