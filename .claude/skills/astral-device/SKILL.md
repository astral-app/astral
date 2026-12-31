---
name: astral-device
description: Prove an astral change on the iOS vphone or the Android emulator. Use when deploying the tweak or module, pushing a plugin, evaluating Lua on a device, taking screenshots, tapping, or reading device logs.
---

# Proving changes on a device

"It builds" is not "it works": a client or plugin change is done when it is seen working on a device.

## iOS (vphone)

- `whizzler astral vphone boot`, then `whizzler astral vphone deploy` builds the tweak, installs it and relaunches Discord (about two minutes). For Rust iteration `whizzler astral vphone swap` builds unoptimised and replaces only `astral.dylib` (about 20 seconds); deploy again before measuring speed.
- `whizzler astral vphone swap` rebuilds astral.dylib unoptimised and swaps it in: about 10 seconds for a core change, 1.5 of them on the device.
- `whizzler astral vphone screenshot` writes `vphone-screenshot.jpg`; delete it afterwards, screenshots never go into the repository.
- `whizzler astral vphone shell` opens a shell; `push` and `pull` copy files.

## Android (AVD)

- `whizzler astral avd boot`, `whizzler astral avd deploy`, `whizzler astral avd launch`, `whizzler astral avd screenshot`, `whizzler astral avd tap <x> <y>`, `whizzler astral avd logs`.
- `avd deploy` builds only the AVD's ABI and signs the module in Rust; the entry-stub dex is written in Rust (`crates/tools/cli/android_stub.rs`), so no JDK or Android SDK is needed and a Rust change deploys in about 20 seconds. `whizzler astral avd swap` pushes only `libastral.so` into the installed module.
- `whizzler astral avd check --channel stable` builds the slim patched APKs, installs them and fails unless Phoenix draws labelled views without a crash or freeze. It needs an emulator whose Discord is a sideloaded build, because the signatures differ; it keeps the login.
- Discord drops back to React Native after three unhealthy launches; wait about 20 seconds after a launch before checking.

## Plugins on either device

`whizzler astral watch` pushes each edited plugin and each edited file of an installed pack or bundle, swaps the library after core, native, built-in addon or shared Lua library edits, and deploys after theme edits (`DEVICE=android` targets the emulator). A swapped library is unoptimised: deploy again before measuring speed.

`whizzler astral dev push packages/addons/plugins/<folder>`, `whizzler astral dev eval <id> '<lua>'`, `whizzler astral dev status`, `whizzler astral dev logs -f`. Set `DEVICE=android` to reach the emulator.

The vphone's guest API touches don't reach Discord. Drive it in-app with `whizzler astral dev tap <x> <y>` and `whizzler astral dev hold <x> <y>` (a long press), the point as fractions of the screen; `whizzler astral dev press <id>` presses a view by accessibility id.

## Rules

- Run one device at a time: never the vphone and the emulator together.
- Take a screenshot before every tap and check where it lands; never chain taps blind.
- Send test messages only in a test channel or to a bot, never in a direct message with a person, and mention no one but yourself or a bot.
- Never spend anything: no purchases, Super Reactions or Nitro features that bill.

Test: a screenshot or an eval result shows the change working, and the log shows no new errors.
