use std::rc::Rc;

use crate::value::Closure;
use crate::vm::{Error, Vm};

/// A native function that calls another can't pause. These do the same in Pluto, so they can.
#[derive(Clone, Copy)]
pub(crate) struct Source {
    slot: usize,
    text: &'static [u8],
}

pub(crate) const CALL: Source = Source {
    slot: 0,
    text: b"return function(f, ...) return f(...) end",
};

pub(crate) const PAIRS: Source = Source {
    slot: 1,
    text: b"return function(f, t) local step, state, first, closing = f(t) return step, state, first, closing end",
};

#[derive(Default)]
pub(crate) struct Trampolines([Option<Rc<Closure>>; 2]);

impl Vm {
    pub(crate) fn trampoline(&mut self, source: Source) -> Result<Rc<Closure>, Error> {
        if let Some(known) = &self.trampolines.0[source.slot] {
            return Ok(known.clone());
        }

        let bytecode = astral_pluto::compile(source.text, "=[C]")
            .map_err(|error| Error::message(error.to_string()))?;
        let chunk =
            crate::load::load(&bytecode, &mut Default::default()).map_err(Error::message)?;
        let stripped = crate::dump::dump(&chunk.protos[0], true);
        let proto =
            crate::load::load(&stripped, &mut Default::default()).map_err(Error::message)?;
        let closure = Closure::new(proto.into(), Vec::new());
        self.trampolines.0[source.slot] = Some(closure.clone());

        Ok(closure)
    }
}
