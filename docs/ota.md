# astral over the air

Goal: install the IPA or APK once. astral itself downloads, verifies and loads at launch, the way Unbound's loader fetches its bundle. A reinstall is needed only for a new loader or a newer Discord.

## Today

Each platform links everything into one library:

| Platform | Library | Contents |
| --- | --- | --- |
| iOS | `astral_ios` dylib (tweak, or embedded in the sideload IPA) | `packages/ios/src` (16k lines) and `astral-core` (77k lines) |
| Android | `libastral.so` in the Xposed module, with its dex generated from Rust | `packages/android/native/src` (19k lines) and `astral-core` |

Only addons update over the air today, through the signed catalog. Any change to core or the platform glue needs a new IPA or APK.

## The split

| Piece | Ships in | Changes | Contents |
| --- | --- | --- | --- |
| **Loader** | IPA / APK / deb, rarely | only for new hook points or a loader ABI bump | hook entry point, updater, signature check, crash guard, the bundled baseline runtime |
| **Runtime** | downloaded, cached, loaded each launch | every astral release | core and the platform glue: wire rewrite, Lua host, pages, settings, assets, plugins |

The platform glue goes with the runtime, not the loader. Almost every astral fix touches the glue as well as core, so keeping the glue in the loader would still force reinstalls.

### Loader ABI

A new crate, `packages/loader-abi`, defines a `#[repr(C)]` table that the loader passes to `astral_runtime_start(abi_version, *const LoaderApi)`. The table holds:

- Hooking primitives, so the runtime never links ElleKit, fishhook or the Android inline hook itself: `hook_function`, `hook_objc_method` / `hook_java_method`, `find_symbol`.
- Paths (documents, caches, runtime directory), logging, the loader version and the install kind (jailbroken, sideloaded, rooted, LSPatch).
- Health and lifecycle callbacks: `report_healthy`, `report_fatal`, `request_safe_mode`.

The runtime returns its own table: version, `stop`, `background_refresh`. The ABI is versioned and only grows. Anything that needs a new entry raises `minLoaderVersion` in the manifest, the same gate Unbound uses.

## Update flow

Modelled on Unbound's `BundleUpdater`: candidate, attempting marker, accept or reject, roll back.

1. **Launch.** The loader resolves the runtime to run: the accepted cached runtime, otherwise the baseline bundled with the app. It checks the SHA-256 against the locally stored signed manifest, then `dlopen`s it and calls `astral_runtime_start`. This is all local and costs no network time.
2. **Check.** After first render, in the background, the loader fetches `https://api.astral.llc/runtime/<platform>/<channel>/manifest.json` with a 5 s timeout. It honours `Retry-After` and `max-age`, and is skipped while updates are paused.
3. **Stage.** If the manifest is newer and compatible, the loader downloads the zstd-compressed runtime, verifies the size, the hash and the Ed25519 signature, and writes it as `runtime.candidate`.
4. **Promote.** On the next launch the candidate gets an `.attempting` marker and runs. When the runtime calls `report_healthy` (Phoenix connected and first screen drawn, the same signal Discord's unhealthy-launch counter uses), the candidate is accepted and the old runtime is kept as `previous`.
5. **Recover.** If a launch with `.attempting` still present ends in a crash, the candidate is rejected and its version blocklisted. The loader falls back to `previous`, then to the baseline. Two crashes in a row also start safe mode (no plugins).

Background refresh jobs prefetch the candidate, so the next launch only promotes it: BGTaskScheduler on iOS, WorkManager on Android. The existing background-jobs API carries this.

### Manifest

```toml
version = "0.14.0"
channel = "beta"
platform = "android"
arch = "arm64-v8a"
abi = 3
min_loader = "1.2.0"
discord = { min_build = 312000, max_build = 318999 }
url = "https://cdn.astral.llc/runtime/android/0.14.0/arm64-v8a.so.zst"
size = 18234112
sha256 = "…"
rollout = 100
kill = []
```

- The manifest is signed with the existing astral Ed25519 key (iCloud `astral-plugin-signing/`). The signed context `astral-runtime-v1` separates it from catalog signatures. No new key is needed, and the key is never regenerated.
- The loader rejects any manifest whose version is older than the accepted one. This blocks downgrade attacks.
- `kill` lists versions to drop at once. A loader holding a killed version rolls back on the next launch.
- `rollout` is a percentage, bucketed by a stable install id.
- `discord` limits the runtime to Discord builds it supports. On a newer build than the newest runtime supports, the loader keeps the last compatible runtime and the toast says so.

## Per platform

| Install | How the runtime loads | Notes |
| --- | --- | --- |
| Rooted Android (Vector/LSPosed) | `dlopen` from the app's private files dir | Allowed for apps (the API 29 W^X rule restricts `execve`, not `dlopen`). |
| LSPatch Android | same | The patched APK carries the loader and a baseline runtime. |
| Jailbroken iOS | `dlopen` an ad-hoc signed dylib | ElleKit already loads ad-hoc code. The vphone's adhoc TXM preset is the test bed. |
| Jailed iOS (sideloaded) | **WASM runtime in wasmi**, or the baseline only | AMFI refuses unsigned native code, so a downloaded dylib can never load. |

### Jailed iOS

Discord's own Phoenix ships wasmi for this reason, so the route is proven in the same process. Core already builds for wasm (the playground's `preview.wasm`).

- The objc glue cannot run in WASM. On jailed iOS the native glue stays in the loader, and only core (wire rewrite, Lua host, pages, settings) runs as `core.wasm`. The `astral_core::` calls from the glue become a host-import / guest-export table generated from the same `loader-abi` definitions.
- **Cost:** Discord's batches pass through the wire rewriter, and Pluto would run interpreted inside wasmi. The byte-level transcoder and the hashing stay native as host imports. A benchmark gate on the vphone (`cargo astral bench`) decides each release whether `core.wasm` is fast enough to go out to jailed installs. If it isn't, they keep the baseline runtime and update with the IPA, as today.
- Lua addons stay over the air on every install, as now.

## Releases

- `cargo astral release` additionally builds the runtimes: iOS arm64 dylib, Android arm64-v8a and x86_64 `.so`, `core.wasm`. It zstd-compresses them, uploads to R2 behind `cdn.astral.llc`, and signs and publishes the manifests through astral-api. The GitHub release keeps the IPA, APK and deb, which now carry the loader and baseline runtime.
- A loader version is tracked apart from the astral version. A loader release happens only when `packages/loader-*` or `loader-abi` changes, mirroring Unbound's separate loader release-please.
- Channels: `stable` and `beta` (the default while 0.x).

## Settings

Under astral → Updates:

- Channel.
- "Pause astral updates".
- "Check now".
- "Roll back to <previous version>".
- The running runtime's version and source (downloaded, previous or bundled).

"What's new" reads the notes of the runtime that is running.

## Phases

Each phase is one PR, proved on the vphone and the AVD.

1. `loader-abi` crate. Route every hook install in `packages/ios` and `packages/android` through the table, with no behaviour change.
2. Split the builds: `packages/ios/loader` and `packages/android/loader` become small crates; the existing crates become `astral-ios-runtime` and `astral-android-runtime` cdylibs. The loader `dlopen`s the bundled runtime.
3. Updater in a shared `packages/loader-core` crate: manifest, verification, candidate and accept states, rollback and crash guard, with unit tests for every state.
4. Release pipeline: runtime builds, R2 upload, signed manifests, astral-api endpoint, kill list.
5. Settings page, background prefetch, toasts.
6. End-to-end tests on both devices: publish a staging manifest, check the update applies, force a crash in the candidate and check the rollback.
7. Jailed iOS: `core.wasm`, embedded wasmi, the generated import table, the benchmark gate.

## Not covered over the air

- New hook points that need a newer loader (`min_loader`).
- A newer Discord build, which needs a new IPA or APK.
- Glue changes on jailed iOS, which keep the IPA cadence.
