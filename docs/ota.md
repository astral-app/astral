# astral over the air

Goal: Unbound's model. One signed bundle, `astral.wasm`, is published per release and every platform and install method downloads and runs the same file: rooted and patched Android, jailbroken and sideloaded iOS. The IPA or APK changes only for a new loader or a newer Discord.

## The parallel with Unbound

| | Unbound | astral |
| --- | --- | --- |
| Bundle | one Hermes bytecode file | one `astral.wasm` |
| Engine that runs it | Discord's Hermes | the loader's WASM engine |
| Native, frozen part | C++ loader: bundle updater, JSI bridges | Rust loader: updater, engine, generic bridges |
| Platform access from the bundle | React Native and `NativePlatform` bridges | generic Objective-C and JNI bridges |

Everything astral does becomes bundle code: core, the iOS and Android glue, pages, settings, the Lua host. The loader knows nothing about Discord's screens or astral's features.

## The loader

A small Rust crate per platform, `packages/loader/{ios,android}`, on a shared `packages/loader/core`. It provides:

- **Updater:** manifest, download, signature, candidate, accept and rollback (below).
- **Engine:** wasmtime with three back ends, chosen per install, all running the same bundle:

  | Install | Back end | Why |
  | --- | --- | --- |
  | Android (rooted, LSPatch) | Cranelift, compiled once per bundle and cached as `.cwasm` | apps may map executable memory; this is what Discord's own `wasm_host` does on Android |
  | Jailbroken iOS | Cranelift when the process can map executable pages, Pulley otherwise | ElleKit installs usually allow it |
  | Sideloaded iOS | Pulley (wasmtime's portable interpreter), wasmi as fallback | AMFI refuses unsigned native code; Discord's iOS build runs its own Rust app layer in wasmi for this reason |

- **Bridges:** generic primitives, never feature-specific:
  - `objc`: look up a class or selector, send a message, create a block, add or swizzle a method, hook a C function through ElleKit or fishhook.
  - `jni`: find a class or method, call it, register a native method, hook a Java method through the Xposed API or LSPatch.
  - Phoenix wire: receive each Phoenix batch and hand back the rewritten one.
  - Platform: file paths, HTTP, logging, the keychain or Keystore, the clipboard.
- **Accelerators:** native versions of generic heavy primitives (zstd, SHA-256, Ed25519, image decode, the Pluto Lua VM). The bundle calls one when the loader offers it and falls back to its own WASM copy otherwise. Plugins still run on Pluto, as now, and the Lua host logic around it ships in the bundle.

The interface between bundle and loader is the import and export list of `astral.wasm`, generated from one definition in `packages/loader/abi`. It is versioned and only grows: an older loader lacks a new import, and a bundle that needs it states that in `min_loader`.

## The bundle

- `astral-core` and the glue in `packages/ios` and `packages/android` move to `wasm32-wasip1` and are written against the bridges instead of `objc2` and `jni`. Platform branches become runtime checks of `loader.platform()`, so one file holds both.
- Threads: the bundle runs on one WASM thread with an event loop pumped by the loader. Timers, the Lua scheduler and background work are loader callbacks, the same pump the addon studio's `preview.wasm` needs.
- Size target: under 8 MB zstd-compressed.

## Update flow

Modelled on Unbound's `BundleUpdater`: candidate, attempting marker, accept or reject, roll back.

1. **Launch:** the loader runs the accepted cached bundle, otherwise the baseline shipped with the app. It verifies the SHA-256 against the stored signed manifest and loads the cached `.cwasm` where one matches. No network wait.
2. **Check:** after the first render, in the background, the loader fetches `https://api.astral.llc/bundle/<channel>/manifest.json` with a 5 s timeout, honouring `Retry-After` and `max-age`. It skips the check while updates are paused.
3. **Stage:** the loader downloads, verifies and writes `astral.wasm.candidate`. On Android and jailbroken iOS it also precompiles the candidate in the background.
4. **Promote:** on the next launch the candidate gets an `.attempting` marker and runs. When the bundle calls `report_healthy` (Phoenix connected and the first screen drawn), the loader accepts it and keeps the old bundle as `previous`.
5. **Recover:** a launch that crashes while `.attempting` is present rejects the candidate and blocklists that version, then falls back to `previous`, then to the baseline. Two crashes in a row start safe mode (no plugins).

Background refresh prefetches the candidate, so the next launch only promotes it: BGTaskScheduler on iOS, WorkManager on Android.

### Manifest

```toml
version = "0.14.0"
channel = "beta"
min_loader = "1.2.0"
discord = { min_build = 312000, max_build = 318999 }
url = "https://cdn.astral.llc/bundle/0.14.0/astral.wasm.zst"
size = 7340032
sha256 = "…"
rollout = 100
kill = []
```

- One manifest and one file for all platforms.
- The manifest is signed with the existing astral Ed25519 key (iCloud `astral-plugin-signing/`). The context string `astral-bundle-v1` keeps these signatures separate from catalog signatures.
- A manifest older than the accepted bundle is refused.
- `kill` drops versions on the next launch.
- `rollout` is a percentage, bucketed by install id.
- `discord` limits which Discord builds the bundle runs on.

## Releases

- `cargo astral release` builds `astral.wasm`, compresses it, uploads it to R2 behind `cdn.astral.llc`, and signs and publishes the manifest through astral-api.
- The IPA, APK and deb carry the loader and a baseline bundle, and change only on a loader release.
- Loader versions are tracked separately from bundle versions, as in Unbound's loader release-please.
- Channels: `stable` and `beta`, beta being the default while astral is on 0.x.

## Settings

astral → Updates holds:

- Channel.
- "Pause astral updates".
- "Check now".
- "Roll back to <previous>".
- The running bundle's version, where it came from, and the engine back end in use.

## Risks and how each is settled

| Risk | Settled by |
| --- | --- |
| Interpreted speed on sideloaded iOS: every Phoenix batch is rewritten in the bundle | Phase 0 measures it before anything else; accelerators move generic hot primitives native |
| Bridge call overhead in hot UI paths (scrolling, cell hooks) | batch calls; keep hooks that fire per frame as data-driven native rules the bundle configures |
| Hooks needed at process start, before the bundle loads | the loader records hook requests from the previous launch and installs them early |
| Discord's Phoenix ABI changes | same as today: a new Discord build may need a new bundle, never a new loader |

## Phases

Each phase is one PR and is proved on the vphone and the AVD.

0. **Measure.** Build `astral-core` for `wasm32-wasip1` (the addon studio already does) and replay a captured session through it with `cargo astral replay` on the vphone and the AVD. Compare native, Cranelift, Pulley and wasmi on time per batch and on launch time. Pass mark: Pulley under 2 ms per batch at the 95th percentile, and launch within 150 ms of native.
1. **ABI.** Add `packages/loader/abi` with the import and export definitions and the generated host and guest bindings.
2. **Loader.** Add `packages/loader/{core,ios,android}` with wasmtime, the bridges and the updater, running a bundle that only logs and reports healthy.
3. **Core into the bundle.** Core runs in WASM behind the Phoenix wire bridge. The native glue still calls it through the ABI, so the app works throughout the move.
4. **iOS glue into the bundle.** Port `packages/ios` module by module to the `objc` bridge.
5. **Android glue into the bundle.** Port `packages/android/native` module by module to the `jni` bridge.
6. **Release pipeline.** Bundle build, R2 upload, signed manifest, astral-api endpoint, kill list, Updates page.
7. **End to end.** Publish to a staging channel, check the update applies on every install kind, force a crash in the candidate and check the rollback.

## Phase 0 results

Measured on 2026-12-09 with `packages/tools/ota-bench`. The guest is `astral-core` with Pluto, built from `packages/playground/engine` with `--features bench` for `wasm32-wasip1` (6.5 MB). Each run starts the 82 plugins enabled on the test vphone with that device's settings, replays the 26 captured batches once to warm up, then 20 more times (520 samples). Launch is cached-module load, instantiate, core start and the first timer pump; Cranelift and Pulley load a module precompiled on the first run.

| Device | Engine | Launch | Batch p50 | Batch p95 | Batch p99 |
| --- | --- | ---: | ---: | ---: | ---: |
| Mac (M-series) | native | 139 ms | 0.11 ms | 1.9 ms | 9.3 ms |
| Mac | Cranelift | 408 ms | 0.18 ms | 3.8 ms | 21 ms |
| Mac | Pulley | 1939 ms | 2.2 ms | 45 ms | 234 ms |
| vphone (iOS 27) | native | 66 ms | 0.08 ms | 1.2 ms | 6.0 ms |
| vphone | Cranelift | cannot run: iOS refuses executable memory | | | |
| vphone | Pulley | 1922 ms | 2.3 ms | 46 ms | 238 ms |
| AVD (arm64) | native | 113 ms | 0.17 ms | 2.9 ms | 12 ms |
| AVD | Cranelift | 1050 ms | 0.13 ms | 4.4 ms | 29 ms |
| AVD | Pulley | 2863 ms | 2.4 ms | 48 ms | 260 ms |

wasmi 2 cannot load the module: it has no exception-handling support, which Pluto's C++ error path needs.

Pulley misses both pass marks by more than an order of magnitude: 45 to 48 ms per batch at the 95th percentile against 2 ms, and launch 1.8 to 2.8 s slower than native against 150 ms. The slow batches are the ones that run plugin Lua, so the cost is Pluto interpreted inside the Pulley interpreter. Cranelift is within about 2x of native, but iOS without a JIT grant cannot run it, and sideloaded iOS is the install the bundle exists for. Phase 1 does not start on this design: running core and the plugins in WASM on jailed iOS would make every Lua-touching batch drop frames.

Rerun with `cargo build --release` in `packages/tools/ota-bench` (add `--target aarch64-apple-ios --no-default-features --features native,wasmtime` with `IPHONEOS_DEPLOYMENT_TARGET=17.0`, or the NDK's clang for `aarch64-linux-android`), then `astral-ota-bench <native|cranelift|pulley|wasmi> <root> --wasm core.wasm --cache <file>`, where `<root>` holds `settings.toml`, `plugins/` and `capture/*.bin` from `cargo astral vphone capture`.

### Pluto native, core in WASM

wasmi 2.0.5 still lacks exception handling, which Pluto needs, so the other way to reach it is to keep Pluto native in the loader and put only Rust core in the module. Measured on the Mac on 2026-12-10 by replaying the same capture with no plugins:

| Engine | Plugins | Launch | Batch mean | Batch p95 |
| --- | ---: | ---: | ---: | ---: |
| native | 82 | 110 ms | 0.43 ms | 1.09 ms |
| native | 0 | 0 ms | 0.24 ms | 0.77 ms |
| Pulley | 0 | 11 ms | 10.2 ms | 33 ms |

Lua is about 0.2 ms of a batch; the rest is Rust core, and interpreted it runs about 40 times slower than native. With Pluto native the batch would still be about 10 ms on average and 33 ms at p95, so even an interpreter three times faster than Pulley misses the 2 ms mark. The split does not rescue OTA.

## Not over the air

- A new loader: new bridge primitives, a new engine.
- A newer Discord build: the IPA or APK it ships in.
