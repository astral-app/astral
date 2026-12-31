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

On Android, every signed-in request, its reply and every gateway message is changed where it passes Phoenix's own message bridge (`Networking.request` with `@http`, `WebSocket.*` with `@ws`), in `crates/core/src/app/bridge_traffic`. The platform only hands calls and events in and says how to send its own (`Carrier`). A frame that cannot be read passes unchanged, and an event is only copied while an addon, a rule or a waiting request needs it. iOS keeps its network hooks for now.

The hooks in OkHttp and Cronet are left for what never passes the bridge: pictures, Discord's update manifest, telemetry and requests its Android code makes without Phoenix. A request the bridge handled is remembered by its method and address, so those hooks let it through and an addon hears it once.

`astral dev network compare on` counts both ways on a phone with Developer mode on, survives a relaunch and ends with `astral dev network compare off`. `astral dev network compare report` lists what only one side saw, by endpoint. Ids, tokens, names, headers and contents are never kept. For the gateway, `hooks` counts the messages addons were shown.
