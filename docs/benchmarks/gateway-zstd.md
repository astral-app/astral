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

## Handing messages on

Measured on 2026-12-25 with `cargo bench -p astral-core --bench gateway`, decoding included, as the median of 100 runs. A build shared the Mac, so read the ratios here too. astral packed every message again before; now an unchanged one passes in the server's own bytes, and messages after a changed one go out in plain blocks.

| stream | packed again | passed on | plain blocks |
| --- | --- | --- | --- |
| 200 messages | 380 µs | 72 µs | 77 µs |
| 4 member chunks | 212 µs | 102 µs | 92 µs |
