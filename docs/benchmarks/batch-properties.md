# Batch property lookups

Why `find_string` reads through a per-batch index, measured on 2026-12-10 with `astral-ota-bench native` over a 37-batch capture from the vphone and the 86 repository addons, 40 rounds each.

The decorators ask a heavy batch about 19,500 string questions, but only of 1,463 nodes and 3,757 distinct (node, property) pairs. Each question used to walk the node's property list from the start, stepping element by element over every style map on the way, so `Cursor::skip_value` under `find_string` was the largest share of the busy samples.

`wire/property_index.rs` now records the string properties of a node the first time one is asked for, in a table per scanned buffer that the next `wire_scan` of that buffer clears. Lookups on a prefix of a scanned buffer, which is what `span_bytes` hands the C callers, share the same table.

| | before | after |
| --- | ---: | ---: |
| mean | 0.375 ms | 0.350 ms |
| p95 | 1.65 ms | 1.60 ms |
| p99 | 4.88 ms | 4.48 ms |

Two cheaper-looking versions lost: one table for the latest buffer only was cleared by every rescan of an output buffer (p99 5.46 ms), and remembering where each top-level map ends helped too few lookups to pay for itself (p99 5.05 ms).
