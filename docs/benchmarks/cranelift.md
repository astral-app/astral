# Cranelift for test builds

Measured 2026-12-11 on an M-series Mac with nightly-2026-12-23 and `rustc-codegen-cranelift-preview`, rebuilding `astral-wire`'s tests after touching the crate.

| Backend | Rebuild |
| --- | --- |
| LLVM (`cargo test`) | 4.5 s |
| Cranelift for workspace crates, LLVM for dependencies (`cargo test --profile cranelift`) | 2.9 s |

Cranelift is opt-in, not the test default. It replaces AArch64 NEON intrinsics it lacks with traps, so `image_convert::reads_jpeg_and_gif_pixels` panics, because the image decoders' generic SIMD code is instantiated inside workspace crates. Building `astral-core` with Cranelift also left the core suite spinning for over two hours of CPU time. Use `--profile cranelift` for quick loops on crates without image or SIMD work, such as `astral-wire`, `astral-lint` and the tools, and plain `cargo test` before committing.

## TPDE

Nightly rustc has `-Zllvm-tpde=try|only`, which hands debug codegen to the TPDE-LLVM backend, a fast single-pass replacement for LLVM's `-O0` pipeline. It loads a `tpde-plugin` library from the sysroot, and rustup ships none for `aarch64-apple-darwin` as of nightly-2026-12-23: every build stops with "TPDE backend not found in the sysroot". `repo::tpde_flags` adds `-Zllvm-tpde=try` to debug Android builds as soon as `libtpde-plugin` appears in the sysroot's `lib` folder, and `astral doctor` reports whether it is there. TPDE emits ELF only, so iOS and macOS builds keep LLVM. It would speed up the debug builds Cranelift cannot take, such as `astral-core` with its image decoders, because TPDE keeps LLVM's intrinsics. Probe with `RUSTFLAGS=-Zllvm-tpde=try cargo build` on a new crate, then time `astral-wire`'s tests as in the table above.
