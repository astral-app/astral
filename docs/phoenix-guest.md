# Phoenix guest in the browser

Whether the addon studio could run Discord's own Phoenix guest instead of replaying captured wire batches, checked on 2026-12-10 against Discord 359.0 (iOS 126235) and the matching Android split APKs.

| | guest code | wasm modules shipped |
| --- | --- | --- |
| iOS | `PhoenixFatClient.framework/PhoenixFatClient`, 104 MB arm64, the `libdiscord_wasm_app_*` crates linked natively | none |
| Android | `lib/arm64-v8a/libapp.so`, 95 MB, beside the 12.7 MB `liblibdiscord_wasm_host.so` | none |

The crate names (`libdiscord_wasm_app_chat`, `_guild_settings`, `_premium` and about 30 more) and the bundled wasmi interpreter show the guest is written to run as wasm, but both apps ship it compiled for the CPU. Neither binary nor any other file in the IPA or APKs holds a `\0asm` module, so there is nothing to load in a browser.

Running the real guest would need a wasm build Discord does not publish, and serving it would mean redistributing Discord's client. The addon studio keeps replaying captured batches through core's rewrite (`preview.wasm`), which already shows Discord's real screens with a plugin applied. Worth checking again if a release starts shipping `.wasm` guests, for example for over-the-air updates.

## Reducer table

`liblibdiscord_wasm_host.so` on Android (Discord 357.13) exports `LIBDISCORD_REDUCERS_TABLE`, a 16-byte `(pointer, count)` slice of 32 domains (`badges`, `connections`, … `threads`). Each domain entry is 32 bytes: name pointer, name length, reducer list pointer, reducer count. Each reducer entry is 24 bytes: dispatch type pointer, its length, and the reducer function, all relocated pointers in `.data.rel.ro`. A reducer takes the payload in `x1` and the domain's effect `Vec` (168-byte effects) in `x2`, and returns its result through `x8`; `-2` in the first word is `Ok`. `libdiscord_domain_hooks` returns a second static table of 30 entries.

iOS has the same table. `PhoenixFatClient` (Discord 356) exports no symbol for it, but `__DATA_CONST` holds the same 32 domains and 86 reducers with identical 32- and 24-byte entries; the strings sit in `__RODATA`. `located_reducer_table` finds it by that shape on both platforms, and `whizzler astral compat` reports its offset, its reducer count and every reducer added or removed since the previous build.

Swapping a reducer pointer is a data write, so it would work on jailed iOS too, but the replacement cannot tell which entry called it without one static trampoline per entry, and dropping one domain's reducer adds little over `astral.events.on(astral.Event.Gateway)`, which already drops or rewrites the whole dispatch. No plugin API uses the table yet.
