# Lua runtimes

Median of 5 runs per workload, in milliseconds, on the build machine, from a tool since removed with C Pluto. Pluto 0.13.3 is built with `-O2` as in the app; Luau runs with `luau -O2`. The ratio is Pluto time over Luau time, so below 1 means Pluto is faster.

| workload | Pluto | Luau | ratio |
| --- | --- | --- | --- |
| calls | 48.9 | 69.8 | 0.70x |
| strings | 173.7 | 120.5 | 1.44x |
| tables | 698.5 | 575.1 | 1.21x |
| patterns | 48.8 | 49.4 | 0.99x |
| json | 253.8 | 135.1 | 1.88x |
| plugin | 190.6 | 145.8 | 1.31x |

## The Rust VM under the sandbox's budget

Measured on an M-series Mac, 2026-12-23, the last comparison before C Pluto was removed. The sandbox stops runaway plugins with a hook every 5,000 instructions. In C Pluto that hook makes every instruction check for it, so it nearly doubles the time. The Rust VM charges loops and calls instead. The ratio is against C with the budget, which is what phones run today.

| workload | C | C, budget | Rust, budget, no JIT | ratio |
| --- | ---: | ---: | ---: | ---: |
| fill | 51.1 | 91.5 | 60.0 | 0.66x |
| read | 197.6 | 420.6 | 220.1 | 0.52x |
| callsonly | 164.3 | 406.9 | 158.0 | 0.39x |
| calls | 47.6 | 125.9 | 51.8 | 0.41x |
| arithmetic | 162.8 | 415.2 | 194.5 | 0.47x |
| fields | 177.0 | 270.1 | 156.8 | 0.58x |
| methods | 195.5 | 357.5 | 169.3 | 0.47x |
| arrays | 82.0 | 168.0 | 94.3 | 0.56x |
| strings | 189.1 | 211.1 | 159.0 | 0.75x |
| natives | 274.5 | 447.6 | 485.0 | 1.08x |
| closures | 154.0 | 302.0 | 255.6 | 0.85x |
| allocation | 508.3 | 554.8 | 453.1 | 0.82x |
| geometric mean | | | | 0.60x |

Before loops and calls were charged this way, the same column was 1.43x.

## Handlers that save no registers

Measured on an M-series Mac, 2026-12-23, as cycles against main, best of 5, with the budget and no JIT. The interpreter's handlers use `extern "rust-preserve-none"`, so a handler that has a slow path no longer saves registers on its fast one.

| workload | cycles |
| --- | ---: |
| calls | 0.955x |
| branches | 0.936x |
| upvalues | 0.955x |
| methods | 0.965x |
| allocation | 0.973x |
| arithmetic, fields, arrays, strings, closures, pairs, sort | 0.99x to 1.00x |
| natives | 1.014x |

Passing the inline-cache pointer in one of the freed registers as well saved 2.3% on fields, lost 5% on upvalues and nothing changed on average, so it stays in memory.

## Host calls, loops, methods and patterns

Measured on an M-series Mac, 2026-12-23, against main, with mimalloc as on the phones and no JIT. Cycles, because the Mac was busy.

| workload | cycles |
| --- | ---: |
| `plugin` (60,000 messages through `gsub`, a name check, a counter and a node list) | 0.72x |
| host functions that add two integers, read a field and do nothing, with the system allocator | 0.44x |

- **Host calls** (every `astral.*` function) read their arguments and leave their results on the VM's stack. They used to copy them through two vectors, and each call left the fast loop.
- **Built-in functions, generic `for`, methods of strings and tables, and concatenation** stay in the fast loop too. Before, one message left it about 30 times.
- **Names** that the host or a library uses are the same string object as in plugin code, so finding a field compares pointers.
- **Patterns** skip straight to the next byte that can start a match, and look character classes up in a table.

## Host calls without the C API

Measured on an M-series Mac, 2026-12-23, against main, with mimalloc as on the phones. Instructions retired, because the Mac was busy; three runs differ by less than 0.3%.

| workload | main | without the C API | ratio |
| --- | ---: | ---: | ---: |
| host functions that add two integers, read a field and do nothing | 13.30 G | 11.78 G | 0.89x |
| host functions that take text and build a table | 6.01 G | 5.64 G | 0.94x |
| a host function that calls back into the plugin | 3.14 G | 3.05 G | 0.97x |
| `plugin` | 2.42 G | 2.40 G | 0.99x |

The host used to reach the VM through an emulation of the Lua C API: C strings, out-pointers and a list of frames. It now calls Rust methods on the same value stack, and an error is the `Result` of the host function.

## JIT, AOT, Daslang and WebAssembly

Checked on 2026-12-23 to decide whether plugins should move off Pluto, or whether sideloaded iPhones should get the JIT through StikDebug. Neither happens.

`plugin` does what most plugins do: 60,000 messages go through `gsub` rules, a name check, a counter and a node list. Best of 5 on an M-series Mac under other load, without a budget, so only large differences count.

| workload | JIT on | JIT off |
| --- | ---: | ---: |
| plugin | 0.45 s | 0.46 s |
| strings | 0.19 s | 0.19 s |
| calls | 0.05 s | 0.05 s |
| methods | 0.18 s | 0.18 s |
| allocation | 0.50 s | 0.47 s |
| fields | 0.16 s | 0.18 s |
| arrays | 0.06 s | 0.09 s |
| arithmetic | 0.14 s | 0.20 s |

- **JIT through StikDebug:** plugin code spends its time in strings, patterns and tables, which are compiled Rust already, so the JIT has nothing to speed up there. Compiling plugins ahead of time with the same code generator would gain as little.
- **WebAssembly:** the `plugin` workload written in Rust takes 0.84 to 0.95 s in wasmi 1.1, about twice as long as Pluto, because the string code is then interpreted too. iOS allows no faster wasm runtime inside a sideloaded app.
- **Daslang:** its own results (Apple M1 Max, version 0.6.4) put its interpreter at 4.7 times the speed of PUC Lua 5.5 on average, mostly on number loops and typed structs. It was not run on the `plugin` workload. It needs a C++ host, its AOT mode generates C++ that has to be signed into the app, plugins would need static types, and its launch takes 18.7 ms against Lua's 3.9 ms. Its AOT falls back to the interpreter for functions whose hash changed, which is the design to copy if AOT ever pays off here.

## Walking a list with `pairs`

Measured on an M-series Mac, 2026-12-24, native release build with the budget and mimalloc, best of 5. Each `pairs` row makes 2,000,000 steps in total. Every step used to walk the list from its start; it now goes straight to the next item.

| workload | before | after |
| --- | ---: | ---: |
| `pairs` over 100 items, 20,000 times | 76.5 ms | 46.0 ms |
| `pairs` over 1,000 items, 2,000 times | 185.3 ms | 44.5 ms |
| `pairs` over 10,000 items, 200 times | 1,036.5 ms | 42.8 ms |
| `pairs` over 100,000 items, 20 times | 9,304.2 ms | 43.3 ms |
| `table.clone` and `table.map` over 20,000 items, 5 times | 192.7 ms | 6.9 ms |

## Charging for work inside built-in functions

Measured on an M-series Mac, 2026-12-24, native release build with the budget and mimalloc, best of 45 under other load. Patterns, copies and joins now take from the plugin's budget, which costs one addition and one comparison per step. A pattern that repeats one item up to the end of the text, such as `%s+$`, now looks for that end once.

| workload | before | after |
| --- | ---: | ---: |
| `gmatch` over words and `gsub` with groups over 10 KB, 20 times | 13.7 ms | 15.5 ms |
| trimming 3.6 KB of words with long gaps, 100 times | 29.4 ms | 11.7 ms |
| 20,000 `string.format` calls and 20,000 joins | 17.3 ms | 16.8 ms |
| `table.clone`, `sort`, `concat` and `keys` over 1,000 items, 20 times | 5.4 ms | 5.7 ms |

## Tables that give memory back

Measured on an M-series Mac, 2026-12-24, native release build with the budget and mimalloc, best of 14. The heap is what `collectgarbage("count")` returns at the end.

| workload | time before | time after | heap before | heap after |
| --- | ---: | ---: | ---: | ---: |
| a queue of 11 items after 1,000,000 pushes | 29.8 ms | 101.5 ms | 8,192 KB | 1 KB |
| a map of 50,000 names, emptied | 10.3 ms | 10.0 ms | 2,275 KB | 9 KB |
| a stack filled to 5,000 and emptied, 100 times | 11.5 ms | 12.8 ms | | |
| 20,000 objects with a `__gc` handler | 111.4 ms | 6.4 ms | | |

A queue moves in with the other keys once the front of its list is used up, which makes a push and a pop take 100 ns instead of 30 ns together. Before, the queue alone filled a plugin's 8 MB.
