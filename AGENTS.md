# astral

- Run `cargo astral check` before committing: it runs the lint and test steps for the files changed since `origin/main` (`--staged` for the index, or name files); `--fix` first applies its codemods: `fn` for `function`, enum members for unambiguous string literals, and `min_api_version` raised to the oldest API that has every `astral.*` call a plugin makes. `cargo astral format`, `lint` and `test --only lua|rust|native` run whole parts. There is no pre-commit hook, and CI runs the full suite. The ViewWire rewriter test, `crates/wire/tests/harness.rs`, runs with wire's Rust tests and nightly under Miri.
- Use Forge (`forge`, in place of `cargo`) for local builds, checks and tests; `cargo astral check` and `test` pick it up when installed (`ASTRAL_FORGE=0` turns it off). Use mr-boxington (`mbx`) for cross compilation, device packages and release builds. The toolchain is the nightly pinned in `rust-toolchain.toml`, the one Forge ships a backend for: bump both together.
- Versions are semver below 1.0: features and breaking changes bump the minor, everything else the patch. Bump an addon with `cargo astral bump [--minor] <folder>`; betas cut themselves hourly from `main`; the version comes from the last published release and the tag is created only when the release publishes.
- astral is always written lowercase in visible text, docs and commits.
- Commit as `type(scope): subject`, with scope `ios`, `core`, `plugins`, `sdk`, `themes`, `catalog`, `tools` or `docs`.
- Plugins are Lua only; new capabilities go into the `astral` API, never into native plugin code.
- Pluto code writes `fn`, never `function`; `astral lint` fails on `function` and `astral format` rewrites it.
- TOML uses sections, never inline tables: `[dependencies.serde]` rather than `serde = { ... }`, `[[plugins.authors]]` rather than `authors = [{ ... }]`. `astral lint` fails on an inline table and `astral format` rewrites it.
- TypeScript in `apps/web` and `apps/vscode`: `astral lint --only web` runs oxlint's native rules and the oxfmt check from oxc's Rust crates, without node_modules, and `astral format` formats it; the JS-plugin rules (perfectionist, stylistic, jsdoc) still need `bun run lint`. Keep `crates/tools-checks/oxc-config/` equal to the installed `@marioparaschiv/oxc-config` and the npm oxlint/oxfmt on the oxc tag in `crates/tools-checks/Cargo.toml`.
- Keep Discord account data, screenshots, IPAs and decrypted binaries out of the repository.
- Everything in `crates/tools` is Rust; new tooling becomes an `astral` subcommand, never a shell script.
- Every install, jailed or jailbroken, runs the same code path; never add anything that needs a jailbreak (code patching, ElleKit, `/var/jb` only features).
- Skills in `.claude/skills` cover plugin authoring (`astral-plugins`), porting (`astral-porting`), device proof (`astral-device`) and releases (`astral-release`); load the one for the task before starting.
