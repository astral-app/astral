#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = astral_wire::summary::summarise(data);
    let (_, summary) = astral_wire::summary::summarise_with_text(data);
    assert!(astral_wire::replay::read(data) == serde_json::from_str(&summary).ok());
});
