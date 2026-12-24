#![no_main]

use astral_core::lua::fn_keyword;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|source: &[u8]| {
    let source = fn_keyword::desugar(source);
    let _ = astral_pluto::warnings(&source, "=fuzz");

    for compiled in [
        astral_pluto::compile(&source, "=fuzz"),
        astral_pluto::compile_optimized(&source, "=fuzz"),
    ] {
        if let Ok(bytecode) = compiled {
            assert_eq!(
                astral_pluto::verify(&bytecode),
                Ok(()),
                "the compiler's output failed verification"
            );
        }
    }
});
