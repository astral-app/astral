# Lua prelude

What the prelude costs each plugin at launch, measured on 2026-12-10 to decide whether a prelude snapshot is worth building.

- **vphone:** `cargo astral dev trace startup` after a cached launch, 84 plugins.
- **Mac:** `astral-ota-bench native` over the captured test-vphone root, 79 plugins, timing the bytecode load and the prelude call apart.

| | per plugin | all plugins |
| --- | ---: | ---: |
| vphone, `prelude` span | 0.39 ms | 32.6 ms |
| Mac, load the bytecode (median) | 0.16 ms | |
| Mac, run it (median) | 0.21 ms | |
| Mac, both | 0.37 ms | 32.8 ms |

The prelude is already compiled once per process (`lua/host/install.rs`, 28 KB of stripped bytecode) and only loaded and run per plugin. Plugin start on the vphone took 107 ms, so the prelude is about a third of it; parsing packages (51 ms) and the now cached signature checks (37 ms) are the rest of the startup reads.

A snapshot in the usual sense was not available: C Pluto could not clone a `lua_State`, and the plugins need separate states for isolation and budgets. What is left is to run less per state: build the large `astral.*` namespaces on first use instead of in every plugin, which would save most of the 0.21 ms run for plugins that use a few namespaces, and keep the load cost. Until that is measured to change the vphone launch, the prelude stays as it is.

## Lazy enums (2026-12-10)

The first lazy namespace is the enums. The prelude used to build all 31 `astral.<Enum>` tables, each a frozen copy behind a metatable with four closures, in every plugin; timed inside a plugin on the Mac that loop costs 35 to 42 µs, about a fifth of the prelude's run. Plugins read 2.3 enums on average and 19 of 86 read none, so `astral` now builds an enum the first time a plugin reads it and stores it, and the loop is gone from launch.

## Startup snapshots per plugin (2026-12-19)

Measured again before building per-plugin heap snapshots: persisting each plugin's heap after its first start and restoring it instead of running `main.lua`. `plugin_start_costs` in `crates/core/tests` starts every catalog plugin one at a time, plus an empty plugin, on the Mac in a release build: `cargo test --release -p astral-core --test core plugin_start_costs -- --ignored --nocapture`.

| | before | after |
| --- | ---: | ---: |
| median catalog plugin | 2.58 ms | 2.40 ms |
| empty plugin | 1.95 ms | 1.76 ms |
| all 92 enabled, started together as at launch | 234.0 ms | 213.7 ms |

An empty plugin costs three quarters of a typical one, so running `main.lua` is about 0.6 ms of a median start; the rest is the state, the API tables and the prelude. A snapshot could save only that 0.6 ms and would pay its own restore, and the heap holds host closures and userdata that can't be written out. Snapshots are not built.

The measurement found the cost that was worth cutting instead: since the bytecode verifier (#1440) every binary load ran it, the prelude's 33 KB included, about 0.19 ms per plugin. The prelude comes from astral's own compiler inside the binary, so it now loads through `Sandbox::load_trusted`, which skips the verifier; plugin bytecode is still verified. That is the "after" column.

## Lazy namespaces (2026-12-20)

The enums were only the start. Seven more prelude sections are now built on first read: `astral.Color` and `astral.Pill`, `astral.Permission`, `astral.permissions`, `astral.snowflake`, `astral.cache` and `astral.list`. Across the 96 catalog plugins the most used of them, `cache`, is read by 14; the rest by 2 to 7, so most plugins never build any of them. Same `plugin_start_costs` run as above, both columns measured the same day on a Mac that was also compiling, so compare them with each other rather than with the table above.

| | eager | lazy |
| --- | ---: | ---: |
| median catalog plugin | 4.47 ms | 2.75 ms |
| empty plugin | 2.26 ms | 1.97 ms |
| all 92 enabled, started together as at launch | 285.1 ms | 242.8 ms |

## Setup on worker threads (2026-12-23)

`host/prepare.rs` already loaded each signed plugin's bytecode on up to four threads while the lock was free. It now builds the API tables and runs the prelude there too, so the locked part of a launch is the settings schema and `main.lua`. `launch_costs` in `crates/core/tests` starts the whole catalog the way a phone does, with compiled and signed plugins: `cargo test --release -p astral-core --test core launch_costs -- --ignored --nocapture`. Two builds run in turn, median of four:

| | before | after |
| --- | ---: | ---: |
| first launch of the process | 127 ms | 83 ms |
| later launches, files already cached | 90 ms | 42 ms |

Cloning every plugin from one prepared state was the other idea. The setup it would replace is about 48 ms of work spread over four threads, so it could save at most about 12 ms more, for a deep copy of the VM's heap that every new kind of value would have to support. It is not built.

## One shared copy of the code (2026-12-23)

Every plugin loaded its own copy of the prelude's bytecode: the instructions, their fused copy, the cache slots, the constants and their hashes. The prelude is now loaded once per process as `SharedCode`, and every VM runs it from that copy. Its strings are shared too, so plugin code and the API tables that name the same words use them instead of making their own. Measured on the Mac in a release build with a new sandbox per round:

| | before | after |
| --- | ---: | ---: |
| memory for the prelude's code, per plugin | 261,216 bytes | 176 bytes |
| loading it (median of 200) | 396 µs | 0.2 µs |

For 84 plugins that is about 22 MB less. Cache slots are only guesses that are checked on every use, so the VMs share those as well. Shared code is never compiled to machine code, which only matters where the JIT runs (Android and the Mac). The benchmarks in `crates/lua/benches/vm.rs` don't change beyond the noise of 2 to 3%.

Threads don't slow each other down over the shared code, because its reference counts are never written: four threads running the same shared functions took 39 ms, against 39 ms with a copy each. With counts that were written it was 68 ms against 42 ms.
