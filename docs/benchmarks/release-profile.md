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

## Re-bench, 2026-12-10

Core's divan benches (`cargo bench -p astral-core --bench rewrite --bench gateway`, 3 s and 200 samples per bench) on the Mac, one variant at a time with nothing else running. PGO used the nightly profile, and separately a profile trained on the Mac with `astral pgo`; both gave the same numbers.

| variant | rewrite 300 chat rows | rewrite 8 rows | themed overview | parsed member chunk | geomean vs fat |
| --- | --- | --- | --- | --- | --- |
| fat LTO | 665 µs | 19.6 µs | 13.7 µs | 309 µs | 1.000 |
| thin LTO | 702 µs | 20.5 µs | 14.3 µs | 327 µs | 1.009 |
| fat LTO + PGO | 709 µs | 21.0 µs | 14.4 µs | 297 µs | 0.996 |
| thin LTO + PGO | 723 µs | 21.5 µs | 14.7 µs | 321 µs | 1.011 |

On today's code PGO no longer pays: it is 4% faster on gateway parsing and 5 to 7% slower on rewrites, the hot path. Fat LTO stays; the 22% PGO gain above came from rewrite paths that have since been reworked. Releases build with fat LTO and no PGO since 2026-12-10, and the nightly training job is gone.
