#![no_main]

use astral_diagnostics::phoenix_elf;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = phoenix_elf::opens_access_gate(data);
    let _ = phoenix_elf::patch_plan(data);
    let _ = phoenix_elf::patch_access_gate(data.to_vec());
});
