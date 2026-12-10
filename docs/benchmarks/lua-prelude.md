# Lua prelude

What the prelude costs each plugin at launch, measured on 2026-12-10 to decide whether a prelude snapshot is worth building.

- **vphone:** `cargo astral dev trace startup` after a cached launch, 84 plugins.
- **Mac:** `astral-ota-bench native` over the captured test-vphone root, 79 plugins, timing the bytecode load and the prelude call apart.

| | per plugin | all plugins |
| --- | ---: | ---: |
| vphone, `prelude` span | 0.39 ms | 32.6 ms |
| Mac, load the bytecode (median) | 0.16 ms | |
| Mac, run it (median) | 0.21 ms | |
| Mac, both | 0.37 ms | 32.8 ms |

The prelude is already compiled once per process (`lua/host/install.rs`, 28 KB of stripped bytecode) and only loaded and run per plugin. Plugin start on the vphone took 107 ms, so the prelude is about a third of it; parsing packages (51 ms) and the now cached signature checks (37 ms) are the rest of the startup reads.

A snapshot in the usual sense is not available: Pluto cannot clone or fork a `lua_State`, and the plugins need separate states for isolation and budgets. What is left is to run less per state: build the large `astral.*` namespaces on first use instead of in every plugin, which would save most of the 0.21 ms run for plugins that use a few namespaces, and keep the load cost. Until that is measured to change the vphone launch, the prelude stays as it is.
