#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = astral_wire::summary::summarise(data);
    let _ = astral_wire::summary::summarise_with_text(data);
});
