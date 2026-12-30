# Whizzler against LLVM

Builds, tests and the phone apps compile with Whizzler. The website, the servers and the editor extension compile with LLVM.

## The Lua VM

`crates/pluto-vm/examples/run.rs` in the release profile on the MacBook, 2026-12-29: LLVM from `nightly-2026-12-28`, Whizzler at `a8fc469` with the patch astral carried then, without and with its link-time optimisation. Processor time, best of five runs, while tests ran on other cores.

| Script | LLVM | Whizzler | Whizzler with LTO |
| --- | ---: | ---: | ---: |
| Recursive calls | 191 ms | 266 ms | 252 ms |
| Float loop | 959 ms | 1,610 ms | 1,299 ms |
| Sorting with a Lua comparison | 667 ms | 991 ms | 878 ms |
| Finding and replacing in strings | 97 ms | 154 ms | 168 ms |
| Filling and reading tables | 220 ms | 369 ms | 368 ms |

At its best that Whizzler took 1.3 to 1.7 times as long. No phone library may run slower than LLVM's: measure each new revision, and set `repo::OPTIMISED_COMPILER` to `LLVM` when one does.
