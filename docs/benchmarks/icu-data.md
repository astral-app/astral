# ICU4X data

Measured 2026-12-19, for kept item 22 ("ICU4X datagen slicing").

astral links ICU4X in one place: `astral-text` (the studio's text layout) breaks lines with `LineSegmenter::new_for_non_complex_scripts` from `icu_segmenter` and its baked `compiled_data`. The device libraries don't link ICU4X at all. On the host, `url`'s IDNA adapter pulls in `icu_normalizer` and `icu_properties`, but only for the tooling (`oxlint` and `wtransport` in `astral-tools` and `astral-devices`).

`icu_segmenter_data` 2.4 bakes 9.3 MB of tables. The Thai, Lao, Khmer and Burmese dictionaries (8.2 MB) and the LSTM model (0.9 MB) make up nearly all of it. The baked provider exports each table as its own static, so the linker keeps only what the called constructor reaches:

| build | size |
| --- | --- |
| a `wasm32-unknown-unknown` cdylib calling only `new_for_non_complex_scripts(...).segment_str` (opt-level `s`, fat LTO, stripped) | 66 KB |
| `segmenter_dictionary_*` or `segmenter_lstm_*` symbols in the shipped `studio/preview.wasm` | none |

So the line-break rules, about 90 KB of source tables, are already the only data linked, and they compile to tens of KB. A `icu4x-datagen` slice with a custom blob provider would replace that with the same tables plus a runtime deserializer, so nothing is left to gain. Revisit this if a crate starts calling the `auto` or `lstm` constructors, or `new_for_non_complex_scripts` gives way to `new_auto`. That would pull in the dictionaries; datagen with `--markers SegmenterBreakLineV1 --locales und` keeps them out.
