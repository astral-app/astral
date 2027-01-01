//! Stands in for `origins` in every build but the simulator's, where it all comes to nothing.

use std::rc::Rc;

use crate::text::Str;
use crate::value::{Native, Userdata, Value};
use crate::vm::Frame;

/// Which note tells where a text came from. This build keeps none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Origin;

impl Origin {
    pub const NONE: Origin = Origin;

    pub fn id(self) -> u32 {
        0
    }

    pub fn is_none(self) -> bool {
        true
    }
}

pub(crate) struct Scope;

pub struct Within;

#[inline(always)]
pub fn is_on() -> bool {
    false
}

#[inline(always)]
pub fn is_following() -> bool {
    false
}

#[inline(always)]
pub(crate) fn enter(_frames: &[Frame], native: &Native, _arguments: &[Value]) -> Scope {
    let Origin = native.origin;

    Scope
}

#[inline(always)]
pub(crate) fn needs_place(_native: &Native, _arguments: &[Value]) -> bool {
    false
}

#[inline(always)]
pub(crate) fn needs_place_to_join(_values: &[Value]) -> bool {
    false
}

#[inline(always)]
pub(crate) fn joined(_frames: &[Frame], _values: &[Value], _result: &Value) {}

#[inline(always)]
pub(crate) fn joined_pair(_frames: &[Frame], _left: &Value, _right: &Value, _result: &Value) {}

#[inline(always)]
pub(crate) fn made(_text: &Str) {}

#[inline(always)]
pub(crate) fn current() -> Origin {
    Origin
}

#[inline(always)]
pub(crate) fn receiver(_arguments: &[Value]) -> Option<Rc<Userdata>> {
    None
}

#[inline(always)]
pub(crate) fn keep(_receiver: Option<&Userdata>) {}

#[inline(always)]
pub fn add(_text: &Str) {}

#[inline(always)]
pub fn within(_step: impl FnOnce() -> Rc<str>) -> Within {
    Within
}

#[inline(always)]
pub fn quiet<T>(work: impl FnOnce() -> T) -> T {
    work()
}

pub struct Arrival<'a> {
    pub kind: &'static str,
    pub label: &'a str,
    pub field: Option<&'a str>,
    pub happened: bool,
    pub saved: Origin,
}

pub fn start(_is_own: fn(&str) -> bool) {}

#[inline(always)]
pub fn arrived(text: &Str, _arrival: &Arrival) -> Str {
    text.clone()
}

#[inline(always)]
pub fn renamed(_text: &Str, _was: &str, _name: &str) -> Option<Str> {
    None
}

#[inline(always)]
pub fn of_all(_origins: &[Origin]) -> Origin {
    Origin
}
