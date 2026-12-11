# Generic bloat in astral-core

`cargo llvm-lines -p astral-core --lib` counts the LLVM IR each function adds to the crate, which tracks both compile time and code size. Measured on 2026-12-10, debug profile, Apple silicon.

| | IR lines | Instantiations |
| --- | --- | --- |
| Before | 505,019 | 13,727 |
| After dropping zopfli | 494,954 | 13,588 |

## What was removed

Every crate asked for zip's `deflate` feature, which also turns on `deflate-zopfli`. `.cargo/config.toml` unifies features across the workspace, so the tools' choice reached the iOS dylib and the Android library too, and zopfli's encoder was instantiated into core through `ZipWriter` in the debug bundle export. Nothing sets a compression level above 9, the only levels that use zopfli, so every crate now asks for `deflate-flate2-zlib-rs` and zopfli is gone from `Cargo.lock`.

## Where the rest goes

By crate of origin: `alloc` 31%, `core` 28%, astral-core's own code 21%, `std` 5%, `serde_json` 3%. Grouped by generic function, the largest are iterator `try_fold`/`fold`/`from_iter`/`size_hint` (about 9% together across ~1,100 copies), drop glue (1,172 copies), stable sort (36 instantiations of the partition, drift and small-sort routines, about 3%), and `BTreeMap` insert, search, split and merge (about 5% across ~27 key and value types). serde's derived `visit_map` for `settings::layout::Row` is instantiated three times, once per toml_edit deserializer.

The next candidates are the `BTreeMap` uses with one-off value types, which a `Vec` of pairs would serve, and sorting through one `sort_by_cached_key` helper on keys of a single type.

To repeat, run with the build cache off so the IR is regenerated: `RUSTC_WRAPPER= CARGO_TARGET_DIR=<scratch> cargo llvm-lines -p astral-core --lib`.
