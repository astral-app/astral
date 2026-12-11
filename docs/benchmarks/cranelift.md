# Cranelift for test builds

Measured 2026-12-11 on an M-series Mac with nightly-2026-11-13 and `rustc-codegen-cranelift-preview`, rebuilding `astral-wire`'s tests after touching the crate.

| Backend | Rebuild |
| --- | --- |
| LLVM (`cargo test`) | 4.5 s |
| Cranelift for workspace crates, LLVM for dependencies (`cargo test --profile cranelift`) | 2.9 s |

Cranelift is opt-in, not the test default. It replaces AArch64 NEON intrinsics it lacks with traps, so `image_convert::reads_jpeg_and_gif_pixels` panics, because the image decoders' generic SIMD code is instantiated inside workspace crates. Building `astral-core` with Cranelift also left the core suite spinning for over two hours of CPU time. Use `--profile cranelift` for quick loops on crates without image or SIMD work, such as `astral-wire`, `astral-lint` and the tools, and plain `cargo test` before committing.
