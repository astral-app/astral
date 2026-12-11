# llvm-bolt

Measured 2026-12-11 on GitHub's arm64 Ubuntu runner with llvm-bolt 20, against the `astral-wire` rewrite and `astral-core` gateway benches built with `--emit-relocs`, fat LTO and one codegen unit. The rule was to wire BOLT into the Android release only for a gain of 3% or more.

| Attempt | Result |
| --- | --- |
| Relocation mode, instrumented | `luaV_execute` uses Pluto's computed-goto table (`disptab`), which BOLT cannot rewrite; skipping the function still fails the rewrite |
| Non-relocation mode, instrumented | refused: instrumentation needs relocations |
| Non-relocation mode, `perf` sampling, `ext-tsp` block order | profile collected (6,706 samples, 82 hot functions); the bolted binary crashes |
| Same, without function splitting, jump tables, tail-call folding or ICF | still crashes |

Non-relocation rewriting is not supported on AArch64, and relocation mode needs Pluto without computed goto, which Pluto only offers in its debug and time-limit builds. So BOLT is not wired into the release; release natives keep PGO, LTO and the immediate-abort standard library instead. Worth retrying when llvm-bolt handles indirect-goto tables on AArch64.
