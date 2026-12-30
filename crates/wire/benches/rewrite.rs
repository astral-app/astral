use core::ffi::c_int;
use std::ffi::CString;
use std::sync::Once;

use astral_wire::abi::{AstralNodePatch, AstralPatchTarget};
use astral_wire::out::AstralWireBuffer;
use astral_wire::patch::{astral_wire_set_node_patcher, astral_wire_set_patch_prefixes};
use astral_wire::rewrite::{astral_settings_rewrite, astral_wire_buffer_free};

#[allow(dead_code)]
#[path = "../tests/support/batch.rs"]
mod batch;

#[path = "../tests/support/rewriter_setup.rs"]
mod rewriter_setup;

use batch::Batch;

fn main() {
    divan::main();
}

fn rewrite(bytes: &[u8]) {
    let mut buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    if unsafe { astral_settings_rewrite(bytes.as_ptr(), bytes.len(), &mut buffer) } != 0 {
        unsafe { astral_wire_buffer_free(&mut buffer) };
    }
}

fn themed() {
    static SET_UP: Once = Once::new();
    SET_UP.call_once(rewriter_setup::set_up_rewriter);
}

#[divan::bench]
fn overview_themed(bencher: divan::Bencher) {
    themed();
    let batch = Batch::overview();
    bencher
        .counter(divan::counter::BytesCount::new(batch.0.len()))
        .bench(|| rewrite(divan::black_box(&batch.0)));
}

#[divan::bench(args = [8, 300])]
fn chat_rows(bencher: divan::Bencher, rows: i32) {
    themed();
    let batch = Batch::chat(rows);
    bencher
        .counter(divan::counter::BytesCount::new(batch.0.len()))
        .bench(|| rewrite(divan::black_box(&batch.0)));
}

unsafe fn leave_unchanged(_: *const AstralPatchTarget, _: *mut AstralNodePatch) -> c_int {
    0
}

fn with_patched_places(places: usize) {
    let prefixes: Vec<CString> = (0..places)
        .map(|place| CString::new(format!("message.{place}:")).expect("prefix"))
        .collect();
    let pointers: Vec<_> = prefixes.iter().map(|prefix| prefix.as_ptr()).collect();
    astral_wire_set_node_patcher((places > 0).then_some(leave_unchanged));
    unsafe { astral_wire_set_patch_prefixes(pointers.as_ptr(), pointers.len()) };
}

#[divan::bench(args = [1, 128, 300])]
fn chat_with_patched_places(bencher: divan::Bencher, places: usize) {
    themed();
    with_patched_places(places);
    let batch = Batch::chat(300);
    bencher.bench_local(|| rewrite(divan::black_box(&batch.0)));
    with_patched_places(0);
}

#[divan::bench(args = [300, 2000])]
fn one_row_leaves(bencher: divan::Bencher, rows: i32) {
    themed();

    for first in (0..rows).step_by(300) {
        rewrite(&Batch::chat_from(first, 300).0);
    }

    let leaves = Batch::without_row(1);
    let returns = Batch::chat_from(1, 1);
    bencher.bench(|| {
        rewrite(divan::black_box(&leaves.0));
        rewrite(divan::black_box(&returns.0));
    });
}
