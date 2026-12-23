use core::ffi::{c_char, c_int};
use std::ffi::CStr;

use crate::auxiliary::{collect, raise_message};
use crate::state::{LuaState, state};

struct Arguments {
    at: *const u8,
}

impl Arguments {
    fn take<T: Copy>(&mut self) -> T {
        let align = core::mem::align_of::<T>();
        let address = (self.at as usize).next_multiple_of(align);
        let value = unsafe { (address as *const T).read_unaligned() };
        self.at = (address + core::mem::size_of::<T>()) as *const u8;
        value
    }
}

fn format(template: &[u8], arguments: &mut Arguments) -> Vec<u8> {
    let mut out = Vec::with_capacity(template.len());
    let mut bytes = template.iter().copied();

    while let Some(byte) = bytes.next() {
        if byte != b'%' {
            out.push(byte);
            continue;
        }
        match bytes.next() {
            Some(b's') => {
                let text: *const c_char = arguments.take();
                let text = if text.is_null() {
                    &b"(null)"[..]
                } else {
                    unsafe { CStr::from_ptr(text) }.to_bytes()
                };
                out.extend_from_slice(text);
            }
            Some(b'd') => {
                let number: c_int = arguments.take();
                out.extend_from_slice(number.to_string().as_bytes());
            }
            Some(b'c') => {
                let character: c_int = arguments.take();
                out.push(character as u8);
            }
            Some(b'I') => {
                let number: i64 = arguments.take();
                out.extend_from_slice(number.to_string().as_bytes());
            }
            Some(b'f') => {
                let number: f64 = arguments.take();
                out.extend_from_slice(number.to_string().as_bytes());
            }
            Some(b'p') => {
                let address: usize = arguments.take();
                out.extend_from_slice(format!("0x{address:x}").as_bytes());
            }
            Some(b'%') => out.push(b'%'),
            Some(other) => {
                out.push(b'%');
                out.push(other);
            }
            None => out.push(b'%'),
        }
    }
    out
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaL_error(
    pointer: *mut LuaState,
    template: *const c_char,
    arguments: *const u8,
) -> c_int {
    let template = unsafe { CStr::from_ptr(template) }.to_bytes();
    let message = format(template, &mut Arguments { at: arguments });
    let lua = state(pointer);
    let message = match lua.vm().where_at(1) {
        Some(position) => [position.as_bytes(), b" ", &message].concat(),
        None => message,
    };
    raise_message(lua, &message)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lua_gc(pointer: *mut LuaState, what: c_int, _: *const u8) -> c_int {
    collect(state(pointer), what)
}
