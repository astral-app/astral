# Lua garbage collector mode

Measured 2026-12-11 with Pluto 0.14 built at `-O2` on Apple silicon: each workload from `crates/tools/support/lua-bench` run five times with `collectgarbage("incremental")` or `collectgarbage("generational")` first, best time in milliseconds.

| workload | incremental | generational | change |
| --- | ---: | ---: | ---: |
| tables | 659.4 | 676.4 | +2.6% |
| strings | 170.8 | 176.9 | +3.5% |
| json | 243.5 | 265.6 | +9.1% |
| plugin | 190.6 | 189.2 | −0.7% |
| calls | 48.3 | 48.8 | +1.0% |
| patterns | 48.7 | 48.8 | +0.2% |

Generational mode is slower on every allocation-heavy workload and within noise on the plugin one, so sandboxes keep Pluto's default incremental collector.
