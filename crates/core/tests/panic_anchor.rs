#![cfg(target_os = "macos")]

use core::ffi::c_void;

use astral_core::diagnostics::locate::{AstralImageView, panic_location_functions};

const ANCHOR_LINE: u32 = line!() + 4;

#[inline(never)]
fn anchored(value: Option<u8>) -> u8 {
    std::hint::black_box(value).expect("panic anchor")
}

unsafe extern "C" {
    fn dladdr(address: *const c_void, info: *mut DlInfo) -> i32;
}

#[repr(C)]
struct DlInfo {
    file: *const i8,
    base: *mut c_void,
    symbol: *const i8,
    address: *mut c_void,
}

fn own_image() -> (AstralImageView, usize) {
    let function = anchored as *const c_void;
    let mut info = DlInfo {
        file: core::ptr::null(),
        base: core::ptr::null_mut(),
        symbol: core::ptr::null(),
        address: core::ptr::null_mut(),
    };
    assert_ne!(unsafe { dladdr(function, &raw mut info) }, 0);
    let view = AstralImageView {
        image: info.base.cast(),
        length: 0,
        slide: 0,
        file: 0,
    };

    (view, function as usize - info.base as usize)
}

#[test]
fn functions_are_found_by_the_panic_location_they_reference() {
    assert_eq!(anchored(Some(7)), 7);
    let (view, offset) = own_image();

    let found = panic_location_functions(&view, "tests/panic_anchor.rs", ANCHOR_LINE);

    assert!(
        found.contains(&(offset as u64)),
        "{found:x?} lacks {offset:x}"
    );
    assert!(
        panic_location_functions(&view, "tests/panic_anchor.rs", ANCHOR_LINE + 1000).is_empty()
    );
    assert!(panic_location_functions(&view, "src/no_such_file.rs", 0).is_empty());
}
