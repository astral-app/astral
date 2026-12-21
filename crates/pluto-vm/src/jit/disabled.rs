use super::Frame;
use crate::load::Proto;

#[derive(Default)]
pub(crate) struct Loops;

pub(crate) const AVAILABLE: bool = false;

pub(crate) fn run_loop(_: &Proto, _: &Frame, _: usize) -> Option<usize> {
    None
}

pub(crate) fn resume_loop(_: &Proto, _: &Frame, _: usize) -> Option<usize> {
    None
}

pub(crate) fn note_back_edge(_: &Proto, _: &Frame) {}

pub(crate) fn enter_function(_: &Proto, _: &Frame, _: usize) -> Option<usize> {
    None
}

pub(crate) fn resume_word(proto: &Proto, pc: usize) -> u32 {
    proto.fast_code[pc].get()
}
