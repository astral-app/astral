#![no_main]

#[path = "../../../pluto-vm/tests/model/mod.rs"]
#[allow(dead_code)]
mod model;

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| model::tables::check(data));
