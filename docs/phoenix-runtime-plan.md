# Plan: the Phoenix runtime in the studio and in reports

Kept item 60 asked for one plan covering three items: running Discord's real client in the studio (40), a JNI seam around Android's `WasmRuntime.Bridge` (50), and reporting which runtime Discord is on (51). Written 2026-12-19.

## 51: report the runtime (done)

Both platforms force Discord's launch client to `phoenix` before Discord starts (iOS `AstralForcePhoenix`, Android `keep_phoenix`), and core asks `ClientSwitch.set` to keep it once Phoenix's host table loads. Until now every report said `engine = "Phoenix"` whatever happened.

The engine is now worked out when the report is made:

- `phoenix` once Phoenix's host name table is loaded;
- `react-native` once the readiness check has answered without it;
- `starting` before then.

`launchClientKept` says whether `ClientSwitch.set` took. It goes into:

- the launch status file, which the compat and smoke scans read;
- the /debug environment;
- crash and plugin reports.

The debug card adds a "Discord on React Native" marker. Tests: `crates/core/tests/runtime_engine.rs`.

## 50: `WasmRuntime.Bridge` as a JNI seam

On Android, Phoenix's guest talks to the host through `GuestHost.applyOps([B, int)` for view operations and a handful of host calls. astral already hooks `applyOps` (`apps/android/native/src/phoenix/guest_host.rs`) and the guest creators on `WasmRuntime` (`launch/startup.rs`). `whizzler astral compat` checks that both signatures still exist.

The seam this item proposes is one Rust entry point that both platforms feed the same bytes through, so the rewrite path stays shared:

1. Keep `applyOps` as the only write path; it already hands core a byte batch, as iOS does.
2. Route host calls (`invoke`) through the same `host_send` table that iOS uses, instead of looking up methods per call. `host_names` gives the numbers, and one hook on the bridge's dispatch method replaces the per-method hooks in `hook_host_calls`.
3. Have `android_compat` list the bridge's dispatch method next to `applyOps`, so a Discord update that renames it fails the scan rather than the launch.

Steps 1 and 2 were already in place: `hook_host_calls` hooks the single `GuestHost.invoke(byte[])` and hands every frame to core's `rewrite_host_call`, the table iOS uses, so there is no per-method lookup left to remove. Step 3 shipped: `android_compat` records `GuestHost.invoke([B)` beside `applyOps`, the report lists it, and a build without it is not supported.

## 40: Discord's real client in the studio

`docs/phoenix-guest.md` settles this for now. Neither app ships the guest as wasm: both compile it for the CPU, so there is no module to load in a browser, and serving a build of it would redistribute Discord's client. The studio keeps replaying captured batches through core's own rewrite (`preview.wasm`), plus the simulated world and phone.

What would reopen it:

- a Discord release that ships `.wasm` guests, for example for over-the-air updates. `whizzler astral compat` already searches the IPA and APKs for a `\0asm` module, so the scan would show it first;
- if that happens, the studio loads the module from the person's own install and never from astral's servers, and feeds it the same host calls as item 50's seam.

## Order

51 is done. 50 comes next, behind a measurement. 40 waits for the compat scan to find a wasm guest.

## Requests at the bridge

Every signed-in request, its reply and every gateway message should pass Phoenix's own message bridge (`Networking.request` with `@http`, `WebSocket.*` with `@ws`), so one hook there could replace the hooks in OkHttp, Cronet and the WebSocket classes. Nothing is replaced yet. First the two have to be compared on a phone with Developer mode on:

1. `astral dev network compare on` starts the comparison and `astral dev network compare off` ends it. It is off otherwise, changes nothing about any request and survives a relaunch, so it also covers a launch.
2. After a launch and an hour of use, `astral dev network compare report` lists what only one side saw, by endpoint. Ids, tokens, names, headers and contents are never kept. Under `shapes` it shows which fields `@http` and `@ws` carry, which the replacement has to read.

Requests that astral blocks or answers itself, its own signed-in requests, telemetry through Cronet, embedded web pages and image loads are expected on one side only. The old hooks can go when nothing else is.
