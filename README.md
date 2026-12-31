<div align="center">

<img src="./docs/assets/logo.png" width="120" alt="astral logo" />

<h1>astral</h1>

<b>A native client mod for Discord on iOS and Android.</b>

Lua plugins, themes, packs and bundles, drawn by Discord's own components.

<br />

[![Stars](https://img.shields.io/github/stars/astral-app/astral?style=for-the-badge&labelColor=0c0c0c&color=7c6cf2)](https://github.com/astral-app/astral/stargazers)
[![Plugins](https://img.shields.io/badge/plugins-Pluto-7c6cf2?style=for-the-badge&labelColor=0c0c0c)](packages/addons/plugins/README.md)
[![addon studio](https://img.shields.io/badge/try%20it-addon%20studio-7c6cf2?style=for-the-badge&labelColor=0c0c0c)](https://astral.llc/studio/)
[![Platforms](https://img.shields.io/badge/platforms-iOS%20%7C%20Android-7c6cf2?style=for-the-badge&labelColor=0c0c0c)](#installation)

**[astral.llc](https://astral.llc)** · [Discord](https://discord.astral.llc) · [Plugins](packages/addons/plugins/README.md) · [addon studio](https://astral.llc/studio/) · [Plugin API](docs/plugins.md) · [Roadmap](docs/roadmap.md)

</div>

<p align="center">
	<img src="./docs/assets/screenshots/settings.webp" width="23%" alt="astral's settings category in Discord, with Liquid Glass icons" />
	<img src="./docs/assets/screenshots/plugins.webp" width="23%" alt="The plugins page with search, sort and filter" />
	<img src="./docs/assets/screenshots/marketplace.webp" width="23%" alt="The marketplace with addon kinds and install buttons" />
	<img src="./docs/assets/screenshots/design.webp" width="23%" alt="The design page with the Liquid Glass icon pack applied" />
</p>

## Contents

- **For Users:** [What Is astral?](#what-is-astral) · [Features](#features) · [Installation](#installation)
- **For Developers:** [Writing Plugins](#writing-plugins) · [Developing astral](#developing-astral) · [Architecture](#architecture)
- **Project:** [Contributing](#contributing) · [License](#license) · [Acknowledgements](#acknowledgements) · [Star History](#star-history)

## For Users

### What Is astral?

astral mods Discord's Phoenix engine. It rewrites the UI batches Discord's Rust guest sends to the native host, so everything it adds is a real Discord component.

Jailed and jailbroken installs run the same path. The one piece of code it patches is Phoenix's access gate, so accounts outside Discord's test group can open Phoenix too. Plugins are sandboxed Lua, so a plugin cannot crash Discord.

### Features

| Feature              | Description                                                                         |
| -------------------- | ----------------------------------------------------------------------------------- |
| Plugins              | [40+ bundled Lua plugins](packages/addons/plugins/README.md), signed and verified. |
| Native settings      | An astral category in Discord's Settings.                                           |
| Themes and packs     | Themes, Liquid Glass icons and Fluent emoji.                                        |
| Marketplace          | A signed catalog of plugins and themes.                                             |
| Cross-platform       | iOS and Android share one core.                                                     |
| addon studio         | [Write a plugin in the browser](https://astral.llc/studio/), in code or as a flow, build themes, icon packs and font packs, and watch them on a simulated Discord app. |

### Installation

astral is in beta: every release is versioned `0.MINOR.PATCH` until 1.0. Get the newest one from [Releases](https://github.com/astral-app/astral/releases), the AltStore source `https://astral.llc/repo/app-repo-daily.json` (or `app-repo.json` for every beta) or the APT repo `https://astral.llc/repo/`.

| Platform              | Package                                                    |
| --------------------- | ---------------------------------------------------------- |
| iOS, sideloaded       | Sideload IPA. Installs next to stock Discord.              |
| iOS, jailbroken       | `.deb` package: `iphoneos-arm64` (rootless), `iphoneos-arm64e` (roothide). |
| Android, with Xposed  | astral module, scoped to Discord in Vector.                |
| Android, without root | Patched Discord APK (`astral.apks`).                       |

## For Developers

### Writing Plugins

Start in **[addon studio](https://astral.llc/studio/)**: no install, no device. It runs your `main.lua` in Pluto compiled to WebAssembly against a simulated Discord app, with the chat, member list, profile and settings screens drawn the way Discord draws them. Every keystroke re-runs the plugin; tap a message for its menu, flip settings, press sheet buttons, emit events and watch timers fire. The editor highlights Pluto, completes the `astral` API, formats on ⌘S and lints as you type, and Export downloads a plugin folder with a manifest listing the permissions your code uses.

On a device:

1. Scaffold a plugin: `astral create <id>`.
2. Write it against the [`astral` API](docs/plugins.md).
3. Turn on Developer mode, then hot reload on every save: `DEVICE=<udid> astral dev watch <plugin folder>`.

Outside this repository, `astral-dev lsp` gives any LSP editor diagnostics, completion, hover and formatting for the API.

### Developing astral

Requirements: Rust (rustup installs the nightly pinned in `rust-toolchain.toml`), [Forge](https://github.com/0xtlt/forge) for local builds and tests, and [mr-boxington](https://mr-boxington.jdx.dev/) for device and release builds. Xcode for iOS (on Linux, `astral prepare-ios` fetches the iOS SDK and toolchain), the Android NDK and clang 21 or newer for Android.

```bash
curl --proto '=https' --tlsv1.2 -fsSL https://raw.githubusercontent.com/0xtlt/forge/main/install.sh | sh
forge doctor
cargo install mbx --locked --version 2.7.1
mbx setup --yes
cargo astral doctor
forge astral test
mbx astral build-deb
```

Use `forge` wherever you would type `cargo` (`forge build`, `forge clippy`, `forge test --fast`): it compiles with the Forge backend instead of LLVM, which builds the workspace about 17% faster from cold and rebuilds after an edit about 16% faster. `cargo astral check` and `cargo astral test` use Forge on their own when it is installed; `ASTRAL_FORGE=0` turns it off. Crates Forge cannot compile yet fall back to LLVM with a `forge: warning:` line. iOS and Android packages and CI still build with LLVM through mbx.

`cargo astral` builds the `astral` CLI; run it with no arguments to list every command. `cargo astral vphone swap` and `cargo astral avd swap` reuse the CLI built before when nothing they are made of changed, so an edit in core compiles only the phone's library. `cargo astral watch` keeps a booted device in step while you work: edited plugins are pushed, core or native edits swap in an unoptimised library within seconds, and theme edits redeploy to the vphone (`DEVICE=android` for the emulator).

`cargo astral mcp` serves the device tools (status, plugin push and eval, logs, network, open, tap, screenshot, wire capture, any CLI command) to coding agents over MCP stdio, plus headless tools that need no device: a plugin's mocked tests, a stand-in Phoenix run, sheet or toast renders, and a simulated phone they can start, read, tap, type on, rewind and compare (`sim_*`). The repository's `.mcp.json` registers it.

Add the Cargo shim directory printed by `mbx setup` to your shell's `PATH` so plain Cargo and editor builds share the cache. The CLI, commit hook, native package builds and CI use mbx directly. Run `mbx doctor` to inspect setup and `mbx stats` to inspect reuse.

### Architecture

<a href="https://excalidraw.com/#json=i80fBPjWvrkRYb3DnAl7w,NYn7C2i784yPCK2yc9k8Pg">
	<picture>
		<source media="(prefers-color-scheme: dark)" srcset="./docs/assets/architecture-overview-dark.svg" />
		<img src="./docs/assets/architecture-overview-light.svg" alt="astral's architecture: the build pipeline, the four layers on the phone, the catalog, and the developer tooling" />
	</picture>
</a>

1. The platform layer finds Phoenix's host-call entry at runtime and swaps it for astral's own.
2. astral core rewrites each UI batch on its way to the native host, and sends its own.
3. Add-ons reach the core through the sandboxed `astral` Lua API.
4. Plugins and the catalog are signed; astral verifies them against [`keys`](keys).

Click the diagram to open it on Excalidraw.

| Path                                                             | Contents                                                                                   |
| ---------------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| [`crates/core`](crates/core)                                     | The native library the platform layers link: app state, settings pages, plugin management. |
| [`crates/lua`](crates/lua)                                       | Lua host and the Pluto VM build.                                                           |
| [`crates/wire`](crates/wire)                                     | ViewWire rewriter.                                                                         |
| [`crates/base`](crates/base), [`crates/discord`](crates/discord) | Shared types and support code, Discord data and networking.                                |
| [`crates/tools`](crates/tools)                                   | The `astral` CLI, in Rust, with `tools-build`, `tools-checks` and `devices`.               |
| [`apps/ios`](apps/ios), [`apps/android`](apps/android)           | Platform layers.                                                                           |
| [`packages/addons`](packages/addons)                             | Plugins, themes, packs and bundles.                                                        |
| [`packages/catalog`](packages/catalog)                           | The default marketplace catalog.                                                           |
| [`packages/sdk`](packages/sdk)                                   | The plugin API description `astral lsp` reads.                                             |

## Project

### Contributing

1. Run `cargo astral format`, `lint` and `test` before committing.
2. Commit as `type(scope): subject`.
3. Write astral in lowercase.
4. Keep account data, IPAs and decrypted binaries out of the repository.

### License

astral is licensed under the [GNU Affero General Public License v3.0](LICENSE).

### Acknowledgements

The [plugin parity tracker](docs/plugin-parity.md) tracks remaining capabilities.

<div align="center">

<a href="https://github.com/astral-app/astral/graphs/contributors">
	<img src="https://contrib.rocks/image?repo=astral-app/astral" alt="Contributors" />
</a>

</div>

### Star History

<div align="center">

<a href="https://star-history.com/#astral-app/astral&Date">
	<img src="https://api.star-history.com/svg?repos=astral-app/astral&type=Date" alt="Star history chart" width="600" />
</a>

</div>
