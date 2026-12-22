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

## Codegen units, 2026-12-10

Fat LTO with `codegen-units` 1, 4 and 16, same divan benches, each variant built clean and run twice; the table keeps the lower median. Other builds shared the Mac during these runs, so compare the variants with each other, not with the tables above.

| codegen-units | rewrite 300 chat rows | rewrite 8 rows | themed overview | parsed member chunk | gateway messages | bench build |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 1.17 ms | 34.5 µs | 24.5 µs | 533 µs | 295–362 µs | 404 s |
| 4 | 1.24 ms | 37.0 µs | 26.7 µs | 527 µs | 295–363 µs | 367 s |
| 16 | 1.27 ms | 37.5 µs | 27.7 µs | 527 µs | 296–363 µs | 404 s |

Gateway parsing does not care. The rewrite path, the hot one, is 6 to 13% slower with more units, and 4 units saves only 37 s of a clean build while 16 saves nothing. Releases keep `codegen-units = 1`.

## Cold crates at opt-level s, 2026-12-19

Kept item 23 asked whether code that runs rarely should be built for size. 34 crates in the iOS dylib run only at install, when a signature is checked, or when a config file is parsed: the TOML stack and winnow, ed25519 and curve25519, x509 and its DER, PKCS8 and PEM crates, rustls-webpki and its roots, zip, qrcode, plist, quick-xml, regex-syntax, two-face, bincode, the tiff, fax and gif decoders, semver, sha1, md-5, and astral's own lint and addon rules. They got `[profile.release.package.<crate>] opt-level = "s"`, and two clean `cargo build --release -p astral-ios --target aarch64-apple-ios` builds were compared:

| build | iOS dylib |
| --- | --- |
| release | 22,457,512 bytes |
| release, 34 cold crates at `s` | 22,453,704 bytes |

That saves 3.8 KB, or 0.02%. Fat LTO merges every crate into one module and optimizes it with the profile's level, so a per-crate level mostly changes code that LTO then rewrites. The overrides aren't worth a 34-entry list to maintain, and the release profile stays as it is.

## AutoFDO on Android, 2026-12-22

AutoFDO trains on samples from the running app instead of an instrumented build. `simpleperf` sampled Discord on the emulator with `cpu-clock` at 4000 Hz for 75 s while astral's Plugins page scrolled.

Only 983 samples landed in `libastral.so`, about a quarter of a second of CPU time. `llvm-profgen` asked for 2,700 times as many. Even a 10% faster core would have saved about 25 ms of those 75 s, so no AutoFDO build was made and Android releases stay on fat LTO. Propeller needs branch records, which the emulator doesn't have.
