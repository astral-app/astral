use crate::load::Proto;
use crate::value::Value;

#[derive(Default)]
pub(crate) struct Loops;

pub(crate) const AVAILABLE: bool = false;

pub(crate) fn run_loop(_: &Proto, _: *mut Value, _: *const Value, _: usize) -> Option<usize> {
    None
}

pub(crate) fn resume_loop(_: &Proto, _: *mut Value, _: *const Value, _: usize) -> Option<usize> {
    None
}
