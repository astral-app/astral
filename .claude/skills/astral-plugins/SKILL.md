---
name: astral-plugins
description: Write or change an astral plugin (Pluto code in packages/addons/plugins). Use when scaffolding a plugin, adding a feature or setting, gating on a new plugin API, writing its mocked tests, or signing and pushing it to a device.
---

# astral plugins

A plugin is a folder in `packages/addons/plugins/<folder>`: `manifest.toml`, `main.lua` (Pluto 0.14, a superset of Lua 5.5), `i18n/<locale>.toml`, `tests/<folder>-test.lua`, and the generated `main.luac` and `signature`. The API reference is `docs/plugins.md`; the typed surface is `packages/sdk/library/astral.lua`.

## Rules

- Lua only. A missing capability becomes a generic `astral.*` API in core with both platform adapters, never plugin-specific native code.
- Declare every permission the code calls. `whizzler astral lint` checks calls against `packages/sdk/permissions.toml` and `res://` icons against `packages/sdk/res-images.txt`.
- A plugin that calls an API newer than its current floor sets `min_api_version` in both `manifest.toml` and its `packages/catalog/index.toml` entry; the test run fails when they differ.
- `snake_case` names, `UPPER_SNAKE` constants, `PascalCase` only for classes and enums. Strings go through `astral.i18n.t`.
- `[[authors]]` lists only the people who wrote the astral code: adrian, then anyone whose commits changed that plugin. Authors of the pre-Rust original are not credited.

## Workflow

1. `whizzler astral create --name "<Name>" <id>` for a new plugin; add it to the catalog.
2. Edit, then `whizzler astral bump <folder>` (patch) or `--minor` for a feature.
3. `whizzler astral format`, `whizzler astral sign`, `whizzler astral test --only lua`, `whizzler astral lint --only lua`. Without the signing key, skip `sign` and run `test --skip-signatures`; the Catalog workflow signs after merge. Signing rebuilds `main.luac`; the test run rebuilds every `.luac` and fails when one differs from the signed copy.
4. `whizzler astral dev push packages/addons/plugins/<folder>` (full path) hot-reloads it on the connected device; `whizzler astral dev eval <id> '<lua>'` runs code inside it; `whizzler astral dev status` lists every plugin with its errors and recorded conflicts; `whizzler astral dev logs -f` follows the log.

## Tests

`tests/<folder>-test.lua` runs against mocks of the `astral` API, in-process on the Rust pluto-vm with the same `regex` the device host gives plugins. Cover each setting and each path the plugin takes on a Discord payload; mock only what the plugin calls.

Test: `whizzler astral test --only lua` and `whizzler astral lint --only lua` pass, and the plugin behaves on a device (see the `astral-device` skill).
