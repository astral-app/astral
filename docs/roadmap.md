# astral roadmap

astral is complete when every supported Phoenix behaviour works on iOS and Android, installs keep Discord's own app extensions, and plugin authors have a documented cross-platform API. Unbound is the feature reference.

## Where it stands

| Area | State |
| --- | --- |
| Shared core | Rust: ViewWire rewriter, Lua host, settings navigator, cache, plugins, themes, packs, catalog, `/debug` and diagnostics |
| iOS | Rust tweak package and sideload IPA; settings, plugins and reports run on the Rust app layer; Phoenix access gate opened for non-testers; the 14-day build expiry neutralised |
| Android | Xposed module (Vector recommended) and patched APK; same Rust app layer; Phoenix access gate opened and the 14-day build expiry neutralised at runtime or build time |
| Plugins | 44 signed Lua ports of Unbound plugins ([parity](plugin-parity.md)) |
| Plugin API | Generic primitives: `ui.patch`, `ui.insert`, `ui.style_text`, sheets, message actions, commands, `discord.request`, `net.intercept`, gateway events, files, media, timers, storage |
| Tooling | `astral` CLI in Rust; vphone and AVD deploy, dev server, signing, compatibility scans |

## Open work

1. **Device acceptance.** Run every install mode on the vphone and the AVD, one at a time. Record the Phoenix version, plugin results, settings navigation, packs, backups, restarts and logs.
2. **Phoenix compatibility.** A non-tester account opens Phoenix on the vphone and AVD through all four install paths ([acceptance](acceptance.md#phoenix-access-gate-2026-11-27)); repeat these checks when Discord changes the gate.
3. **Generic APIs.** Long-press on inserted nodes and Discord's markup view, once a plugin needs them.
4. **API gaps.** Richer inserts (video, Lottie, markup, long-press), `files.info`, Discord settings overrides and a server long-press hook.
5. **Port parity.** Close the gaps in [plugin-parity.md](plugin-parity.md#known-gaps) and mirror Unbound plugin fixes as they land.
6. **Compatibility automation.** A per-build function map in CI, the guest kind in reports and a seam diff in compatibility scans. Each iOS instruction signature has a review window in `crates/tools-build/compat-signatures.toml` (the build it was last checked on and the build it is due by, about four Discord versions later); a scan of a build at or past that point still passes but files a "signatures due for review" issue, so a signature is rechecked while it still matches rather than after it breaks. `astral compat --write-signatures crates/tools-build/compat-signatures.toml` does the recheck: every signature that matches exactly once on the scanned build moves its window to that build. `locate::serde_struct` finds a Phoenix struct by its serde field names, which survive builds where code bytes do not; the scan records every field table, and the seam diff names each struct whose fields changed since the baseline build.
7. **Release.** Document installation and recovery for each mode, then publish once the device matrix and CI pass.

## Rules

- A capability is done when its API, both platform adapters, tests and device evidence agree.
- Run the vphone and the AVD one at a time.
- Keep Discord account state unchanged during validation.
- Keep decrypted Discord apps and account data out of CI and the repository.
- astral stays lowercase in visible text, docs and commits.
