---
name: astral-porting
description: Port an Unbound, Vencord or Equicord plugin to astral. Use when asked to port a plugin, compare a port with the original, or close a parity gap listed in docs/plugin-parity.md.
---

# Porting to astral

Load the `astral-plugins` skill for the mechanics. A port is done when it does what the original does, with the same UI, on both platforms.

## Before writing code

- Read the original's source and list what it does: every setting, every screen it touches, every request it makes.
- Compare that list with astral's existing plugins and with what Discord already does natively. Drop features Discord ships and fold features another plugin already covers; say which.
- Check each needed capability against `docs/plugins.md`. A missing one becomes a generic `astral.*` primitive in core, with the iOS and Android adapters and a core test, in its own change before the plugin.

## While porting

- Match the original's UI one to one: Discord's own design-module components, the same labels, the same order of settings.
- `[[authors]]` lists only the people who wrote the astral port: adrian, then anyone whose commits changed it. The original's authors are not credited; name the original in the PR and changelog instead.
- Carry the original's translations into `i18n/` where it has them.

## After

- Add the plugin to `packages/catalog/index.toml` and `docs/plugin-parity.md`.
- Screenshot every screen the port changes on a device for sign-off.
- Before the device, preview a sheet, toast, insert or decoration headlessly: save its spec table as TOML and run `whizzler astral render sheet spec.toml --output preview.png` (or `toast`, `insert` with the `astral.ui.insert` node list as `[[nodes]]`, `decoration` with `author` and `tags`; JSON specs work too); attach the PNG to the PR. It draws core's own Phoenix node tree, so layout and colours match; images load from https PNGs unless `--offline`. `--gpu` paints the boxes with the studio's WGSL shaders from `crates/paint`. Golden PNGs in `crates/tools/tests/fixtures/render` guard the renderer; refresh them with `ASTRAL_UPDATE_GOLDENS=1`.

Test: every item on the original's feature list is either working on the device or named as dropped, with the reason.
