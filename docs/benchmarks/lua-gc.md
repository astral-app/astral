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

## Freeing dead objects at once (2026-12-24)

The Rust VM frees by counting references and only collects to find cycles. It used to keep weak pointers to every table, closure and captured variable, and a dead object's block stayed taken until a sweep dropped its pointer, at the earliest after 4,096 new objects. Objects now hold their own place in a list and leave it when they die. Mac, release build, cycles from `crates/lua/benches/vm.rs` workloads, best of 31:

| | before | after |
| --- | ---: | ---: |
| peak memory of 84 VMs that each made 6,000 short-lived objects | 26.2 MB | 6.2 MB |
| allocation | 633 M | 577 M (−9%) |
| closures | 1,276 M | 1,076 M (−16%) |
| the other workloads | | within 1.2% |
| a full collection with 5,000 live tables | 0.51 ms | 0.55 ms |
| with 50,000 live tables | 5.4 ms | 5.7 ms |

Two ideas were measured and left out:

- **Checking only suspects for cycles.** Every reference that is dropped without freeing its object would have to mark it. That mark alone, without the collector, costs 1.6% on average and 2 to 5% on the workloads that allocate. A full collection only runs once more than 4,096 objects are alive, and then each time that number has doubled, so there is little to win back.
- **Keeping an object's position in the object** instead of in a hash map. It made a collection 14% slower, because every reference then has to touch the object it points to.
