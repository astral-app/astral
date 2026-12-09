# Release profile

The four ways to link a release, measured on 2026-12-09 on the build machine with nothing else running.

- **Build:** a clean `cargo build --release -p astral-ios --target aarch64-apple-ios`.
- **Speed:** `astral bench rewrite`, run twice per variant; the medians agreed within 1%.
- **PGO profile:** `astral pgo`, as `nightly.yml` makes it.

| variant | rewrite 300 chat rows | themed overview | iOS dylib | iOS build |
| --- | --- | --- | --- | --- |
| fat LTO + PGO (release) | 0.72 ms | 14.6 µs | 14.8 MB | 529 s |
| thin LTO + PGO | 0.79 ms | 15.9 µs | 18.1 MB | 594 s |
| fat LTO | 0.92 ms | 18.7 µs | 14.5 MB | 508 s |
| thin LTO | 0.93 ms | 19.0 µs | 17.8 MB | 432 s |

Fat LTO with PGO stays the release profile: it is the fastest and nearly the smallest, and its build time differs from the others by a few minutes in a tagged release. PGO is worth about 22% on the rewrite path. Thin LTO is faster to build only without PGO, and it ships a binary about 3 MB larger.
