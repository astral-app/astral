# Android hooks

Java methods are hooked by `crates/art`, which replaced LSPlant, xDL and their C++ build on 2026-12-12. It points a method's entry at a trampoline into a small class generated per hook, and replaces the ART functions that would undo that: class initialization, native registration, the JIT's code collection and compile tasks. ART's functions are looked up in `libart.so`, first among the exported symbols and then in its compressed `.gnu_debugdata`.

Those replacements need one inline hook primitive. astral used Dobby, then ByteDance's shadowhook on arm64, and since 2026-12-11 uses its own Rust hooker, `crates/hook`, on both ABIs.

| | shadowhook + Dobby | `astral-hook` |
| --- | ---: | ---: |
| stripped `libastral.so` (arm64) | 21,207,264 B | 21,232,864 B |
| C/C++ sources built | 54 (Dobby) + shadowhook | none |
| arm64 relocation | arm64 fixups, islands | branches, conditional branches, `adr`/`adrp`, literal loads |
| x86_64 relocation | Dobby | iced-x86 block encoder, trampoline within ±2 GB |

A hook overwrites the first 16 bytes (arm64: `ldr x17, #8; br x17; .quad target`) or 14 bytes (x86_64: `jmp [rip]; .quad target`), and the trampoline runs the relocated prologue then jumps back. A second hook on the same function is refused, as shadowhook's unique mode did. The relocated arm64 code is executed in a test on Apple silicon; the device check on the AVD is still to do.
