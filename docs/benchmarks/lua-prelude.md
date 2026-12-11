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

## Lazy enums (2026-12-10)

The first lazy namespace is the enums. The prelude used to build all 31 `astral.<Enum>` tables, each a frozen copy behind a metatable with four closures, in every plugin; timed inside a plugin on the Mac that loop costs 35 to 42 µs, about a fifth of the prelude's run. Plugins read 2.3 enums on average and 19 of 86 read none, so `astral` now builds an enum the first time a plugin reads it and stores it, and the loop is gone from launch.
