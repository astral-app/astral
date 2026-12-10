# Phoenix guest in the browser

Whether the playground could run Discord's own Phoenix guest instead of replaying captured wire batches, checked on 2026-12-10 against Discord 359.0 (iOS 126235) and the matching Android split APKs.

| | guest code | wasm modules shipped |
| --- | --- | --- |
| iOS | `PhoenixFatClient.framework/PhoenixFatClient`, 104 MB arm64, the `libdiscord_wasm_app_*` crates linked natively | none |
| Android | `lib/arm64-v8a/libapp.so`, 95 MB, beside the 12.7 MB `liblibdiscord_wasm_host.so` | none |

The crate names (`libdiscord_wasm_app_chat`, `_guild_settings`, `_premium` and about 30 more) and the bundled wasmi interpreter show the guest is written to run as wasm, but both apps ship it compiled for the CPU. Neither binary nor any other file in the IPA or APKs holds a `\0asm` module, so there is nothing to load in a browser.

Running the real guest would need a wasm build Discord does not publish, and serving it would mean redistributing Discord's client. The playground keeps replaying captured batches through core's rewrite (`preview.wasm`), which already shows Discord's real screens with a plugin applied. Worth checking again if a release starts shipping `.wasm` guests, for example for over-the-air updates.
