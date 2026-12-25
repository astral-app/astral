# astral for VS Code

- Pluto syntax on top of Lua: `$"…{expr}"` strings, `|x| -> x * 2` lambdas, `switch`, `class`, `enum`, `continue`, `??`, `?.`, `!=` and compound assignments.
- The astral language server: Pluto syntax errors, unknown `astral.*` calls and format problems as you type, API completion with signatures and docs, hover and Format Document. It ships inside the extension as WebAssembly, so it needs no install; with `astral.cli` set, or inside the astral repository, `astral-dev lsp` runs instead.
- Saving a file in a plugin folder hot reloads the plugin on a device with Developer mode on. Set `astral.device` to the device's address, or `android`.
- After a push, errors the plugin hits on the device show inline at their source lines.
- astral: Run selection on the device (Cmd+Alt+Enter) evaluates the selection, or the current line, inside the running plugin.
- astral: Show the simulator opens the studio's simulated phone beside the editor with the plugin of the open file running on it, all its files included; an edit to any of them reaches it as you type, without saving or a device. `astral.studioUrl` points it at a local studio.
- Commands: `astral: Push plugin to the device`, `astral: Run plugin tests`, `astral: Lint plugin` and `astral: Restart the language server`.
- Debugging on the device: add an `astral` launch configuration with `plugin` set to the plugin folder, set breakpoints and press F5. The plugin is pushed, pauses at breakpoints, and shows its stack, locals, upvalues and tables; the debug console evaluates expressions in the paused frame and steps over, into and out. Discord's interface waits while a plugin is paused, and resumes on its own after five idle minutes. A breakpoint can carry a condition, a hit count such as `5`, `>= 5` or `% 10`, or a log message that prints `{expressions}` and carries on; a condition that fails or takes too long stops and says why. A breakpoint on a line without code stays grey. It also pauses where an error is raised that the addon doesn't catch, with every variable still there; tick "All errors" under Breakpoints to stop at those that `pcall` and `try` catch too. Double-click a local, upvalue or table field to give it another value, which can be an expression, and carry on.

Device commands and debugging run through `astral-dev editor`; install `astral-dev` for them:

```sh
cargo install --locked --git https://github.com/astral-app/astral astral-tools --bin astral-dev
```

## Development

`bun install`, then `bun run typecheck`, `bun run test` and `bun run package` for a `.vsix`. To release a version, raise `version` in `package.json` and add it to `CHANGELOG.md`; once that reaches `main`, the VS Code extension workflow publishes it to the VS Code Marketplace and Open VSX.
