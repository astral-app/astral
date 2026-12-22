# ruzstd for the gateway

Measured on 2026-12-22 with `ruzstd` 0.9.1 against `zstd` 0.13, to see whether the gateway could decode without C. The bar was about 10% of `zstd`'s speed. `zstd` stays.

The streams are the ones `crates/core/benches/gateway.rs` builds, decoded frame by frame. Each time is the fastest of 3,000 runs, the two decoders taking turns. A build shared the Mac, so read the ratios, not the times.

| stream | level | zstd | ruzstd | ruzstd / zstd |
| --- | --- | --- | --- | --- |
| 200 messages, 166 kB | -5 | 84 µs | 281 µs | 3.36 |
| 200 messages, 166 kB | 3 | 87 µs | 369 µs | 4.25 |
| 8 member chunks, 637 kB | -5 | 162 µs | 342 µs | 2.11 |
| 8 member chunks, 637 kB | 3 | 148 µs | 277 µs | 1.87 |

`ruzstd` also can't serve a live stream as it is. It hands out bytes only once they leave the compression window, so none of the 200 messages came out.
