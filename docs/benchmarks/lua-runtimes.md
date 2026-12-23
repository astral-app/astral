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
