# Whizzler against LLVM

The phone apps, the checks and the tests compile with Whizzler. Everything here compares the commit `.github/actions/whizzler/revision` names with LLVM from `nightly-2026-12-28`, on the MacBook on 2026-12-31.

## The Lua VM

`crates/pluto-vm/examples/run.rs` in the release profile, with Whizzler's link-time optimisation. Processor cycles relative to LLVM, the median of pairs run one after the other. Below 1 Whizzler is faster.

| Script | Whizzler / LLVM |
| --- | ---: |
| Recursive calls | 0.94 |
| Float loop | 0.92 |
| Sorting with a Lua comparison | 0.88 |
| Finding and replacing in strings | 0.99 |
| Filling and reading tables | 1.00 |

## Size

Release builds, stripped and without a signature. LLVM's iOS library is the released one; Whizzler's comes from a commit shortly before it.

| Library | LLVM | Whizzler |
| --- | ---: | ---: |
| iOS, 0.86.0 | 24,717,800 bytes | 24,697,176 bytes |
| iOS, 0.86.0, compressed | 8,796,008 bytes | 8,069,920 bytes |
| Android, 0.84.2 | 30,709,856 bytes | 30,229,528 bytes |
| Android, 0.84.2, compressed | 16,462,896 bytes | 14,890,685 bytes |

## Correct code

The tests of about 65 popular crates and astral's own drawing, Lua, core and simulator tests ran as release code from both compilers. They agreed everywhere except in two crates, whose tests compare the compiler's own messages (`serde_json`) or the tools around it (`bitflags`).

## Building the `astral` command

| Build | Cargo with mbx | Whizzler |
| --- | ---: | ---: |
| From scratch | 579 s | 329 s |
| Nothing changed | 1.6 s | 0.02 s |
| A new function in `crates/tools/cli/main.rs` | 1.7 s | 3.0 s |
| A changed line in a function there | | 1.6 s |
| A new function in `crates/base` | 28 to 30 s | 11 to 12.5 s |
