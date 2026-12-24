#![no_main]

use astral_core::lua::codecs::canvas::Canvas;
use astral_core::lua::codecs::xml::{Mode, parse};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    for canvas in [Canvas::from_bmp(data), Canvas::from_png(data)]
        .into_iter()
        .flatten()
    {
        assert_eq!(canvas.pixels.len(), canvas.width * canvas.height);
    }

    for mode in [Mode::Xml, Mode::Lax, Mode::Html] {
        let _ = parse(data, mode);
    }
});
