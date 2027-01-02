# Ideas measured and closed

Ideas that looked good on a list and did not hold up when the code was read or measured on 2026-12-22. Reopen one only when the fact that closed it has changed.

## WebAssembly JSPI in the studio's phone engine

JSPI lets WebAssembly wait for a promise. It does not connect threads, so the messages between the page and the phone's worker stay, and so does the worker, which is what lets the page stop an addon that loops forever.

- Addon requests already finish through callbacks. Suspending one engine call per request would let them finish out of order on the engine's single shadow stack and overwrite each other's frames. `wasm-bindgen` saves and restores that stack, but its generated code is compiled out on `wasm32-wasip1`, which the engine needs for its file system and clock.
- `phone_tick` holds the phone's lock while it runs, so any other call made during a suspension would try to take it again.
- The part that works is replacing the synchronous request behind core's blocking `perform`. It saves about 50 lines and drops Safari 26 and Firefox before 153.

## Remembering the results of pure hooks

Decoration rules, which core runs without calling Lua at all, cover the hooks this would have helped and need no proof that a function is pure.

## Escape analysis for temporary tables

The aim was to turn a table that never leaves its function into locals. The catalog has none to turn.

| | count |
| --- | ---: |
| `NEWTABLE` sites in the committed bytecode | 2,867 |
| sites a linear scan leaves inside their function | 85 |
| `local name = { field = … }` declarations | 263 |
| of those, used only as `name.field` | 4 |
| of those, inside a function | 0 |

The four are at file scope and allocated once. Most of the 85 are `x or {}` fallbacks, where the table may belong to someone else. These are static counts, and the scan does not follow branches.

## Patching the second `build_expiry` function

Phoenix has two functions holding the 14 and 7 day limits. One writes the status that the clock and the banners read, and astral already patches it on both platforms. The other returns the next moment the status will change; it never reports "expired", and the check it schedules calls the patched function again. A second patch would save a rare timer and add one more thing to find after each Discord update.

## Author pills from decoration rules

Rules cover patches and text styles, where a callback runs while Discord draws. Author pills stay callbacks: they are built on a worker thread and remembered for 30 seconds, and on the vphone (2026-12-23) reading the server and building the owner crown took about 35 µs per row. Rules for them would need facts, keyed values, time bindings and press handlers for a saving nobody sees.

## Discord's native event entry points on Android

`ld_event`, `ldh_dispatch` and `__libdiscord_app_event` looked like better places to catch taps than `GuestHost`'s Java event method, which is found by its shape. Checked on the emulator with Discord 359.14 (2026-12-23) by hooking `ld_event` beside the Java hook.

- `ld_event` in `libapp.so` can be hooked and sees every frame the Java method enqueues, plus replies and timers.
- Those frames arrive packed into batches, on the guest's own thread. Swallowing one tap there means rewriting the batch, while the Java method gets each event alone, before it is queued.
- `ldh_dispatch` is the entry for hosts without a JVM, and nothing in Discord's Android libraries calls `__libdiscord_app_event`.

If Discord ever removes the Java method, `ld_event` is the replacement.

## A lock per group of plugins

Every plugin runs under one host lock. Splitting it, so unrelated plugins could run at the same time, only pays when threads wait for it. Hooks on the main thread don't wait: they skip the plugin and count a `busyFallback`.

| Normal session | Longest wait | Skipped hooks |
| --- | ---: | ---: |
| Android emulator | 2.3 ms | 0 |
| vphone, with the Mac in Low Power Mode | 98 ms | 5,134 since launch |

The long holds were plugin startup and single gateway callbacks. Startup is now prepared on worker threads outside the lock. What a split would still help, one event holding the lock for every listening plugin in a row, is solved by taking the lock once per plugin (`plugin_turn` in `crates/lua/src/host/events.rs`). Shared stores, events between plugins and `astral.plugins` would each need an order between the locks, for the time of one callback.

## Cranelift and TPDE for test builds

Whizzler replaced both as the fast code generator for local and CI builds. Measured on 2026-12-11 with `nightly-2026-12-23`, rebuilding `astral-wire`'s tests on an Apple silicon Mac: 4.5 s with LLVM, 2.9 s with Cranelift for the workspace's crates.

- Cranelift traps on AArch64 vector instructions it lacks, so the image decoders panicked, and the core tests ran for over two hours of CPU time.
- TPDE only writes ELF files, and rustup ships no plugin for it on Apple silicon.

## Caching what macros produce

`-Zcache-proc-macros` lets the compiler reuse the output of derive macros such as serde's between incremental builds. Measured on the MacBook with `nightly-2026-12-23` (2026-12-25), four incremental checks of `astral-core` each way.

| Change | Without | With |
| --- | ---: | ---: |
| A comment in `astral-core` | 1.19 to 1.31 s | 1.18 to 1.77 s |
| A function in `astral-core` | 1.25 to 1.44 s | 1.21 to 1.32 s |
| `astral-wire` | 0.35 to 0.40 s | 0.44 to 0.46 s |

Macros are too small a part of an incremental build to matter, so the flag stays off.

## Rebuilding only what a change reaches ("relink, don't rebuild")

Rust wants to skip the crates above one whose public side stayed the same. [rust#155871](https://github.com/rust-lang/rust/pull/155871), which would add it, was closed without being merged in September 2026, and `nightly-2026-12-23` has no flag for it. Measured on 2026-12-26 with that nightly: a new line inside a private function of `astral-wire`, and a new value for a private constant there, both change the crate's metadata, so `astral-lua` and `astral-core` compile again. Together that takes 9 to 15 seconds on a Mac. `-Zchecksum-freshness` doesn't change it. Look again when a nightly has the feature.

## Phone snapshots as a base and changed pages

The studio saves the booted phone's memory so it opens faster, 24 to 25 MB for each of the four newest. Storing one base and only the pages that differ looked cheaper. Measured on four snapshots of the same engine with different addons, in Chromium on the MacBook (2026-12-26).

| What a snapshot could leave out | Pages of 4 KB | Share |
| --- | ---: | ---: |
| Pages that are all zero | 376 of 5,928 | 6% |
| Pages the snapshot before it also holds | 301 to 1,923 of about 5,900 | 5 to 32% |

- Another addon moves almost everything the engine allocates after it, so little stays in place.
- gzip gets a snapshot down to 6.7 to 7.1 MB, but unpacking takes about 40 ms, as long as the slowest read of the whole file (16 to 43 ms), so opening would get slower.

The snapshot stays one uncompressed file.

## Skipping CI jobs whose files already passed

A job could look up whether the exact files it reads passed before and skip itself. Replayed over 400 CI runs on 2027-01-01, by hashing what each job reads.

| Job | Runs with files that had passed before |
| --- | ---: |
| Web lint | 64% |
| Servers | 15% |
| Rust lint | 14% |
| Android | 11% |
| Lua lint | 11% |
| iOS | 10% |
| Rust tests | 9% |

Only the web lint repeats more than a third of the time, and it is the shortest of them. The jobs keep running. Single Rust tests are remembered instead, because most changes reach few of them.

## Telling authors when a refresh is larger than it needs to be

A lint could suggest the call for one message or one user in place of `astral.ui.refresh()`. Of 30 calls read in our own addons on 2027-01-01, two (both in ReviewDB) concern a single user. The others change a whole screen, so the lint would almost never have something to say. The studio's **History** already names the smallest call that fits.

## Describing a name once for every addon

Each addon builds its own table for a hooked view's names. Sharing one table isn't possible: every addon has its own Lua state, and reusing a table within one breaks addons that keep it.

## One recording format everywhere

The phone's journal and its activity list became one list on 2027-01-01, as a trial for the other three recordings. The panel that reads them went from 484 to 503 lines, so nothing got simpler. The other recordings keep their formats.

## Picking Rust tests by the functions that changed

The homelab remembers a pass per test program, so a change in core reruns every test in it. Recording the functions each test runs could skip most of them. On 2027-01-01 the choice was replayed against Rust test jobs that had really failed. It would have skipped tests that caught a mistake.

| Test that failed | What had changed |
| --- | --- |
| `hook_points_page_matches_the_source` | Rust source that the test reads as text |
| `ci_tests_every_crate_the_workspace_leaves` | The workflows |
| `addons_find_their_elements_in_the_recorded_screens` | An addon's Lua and the catalog |

Watching the files each test opens as well still missed the first and the last, because those files are compiled into the test program. Two builds of `core` also shared only 62% of their functions by name and content, so a small change looks large.

## Light optimisation for the heavy tests

Compiling core, lua, wire and phone with optimisation level 1 makes a single heavy test a third faster on a MacBook. On the homelab it costs more than it saves ([#2446](https://github.com/astral-app/astral/pull/2446), 2027-01-01).

| Run | Compiling | Tests run | Testing |
| --- | ---: | ---: | ---: |
| Light optimisation | 3 min 3 s | 3,111 | 279 s |
| Usual | 1 min 50 s | 3,116 | 330 s |
| Usual | 1 min 50 s | 3,006 | 330 s |
| Usual | 1 min 21 s | 2,763 | 306 s |

One test also crashed in the optimised build.

## Sharing remembered tests with GitHub's machines

GitHub's own machines could skip what the homelab already passed. A remembered pass belongs to one exact test program, and the same commit compiled on both gives different programs, so no record would ever match. Comparing anything less than the program would skip tests whose code changed.
