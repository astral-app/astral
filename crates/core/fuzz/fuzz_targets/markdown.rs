#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let _ = astral_markdown::to_json(text);
    let _ = astral_markdown::spans(text);
});
