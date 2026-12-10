# Android inline hooker

LSPlant needs one inline hook primitive to patch ART. astral used Dobby for it and since 2026-12-10 uses ByteDance's shadowhook (`vendor/shadowhook`, 2.0.1) on arm64, the only ABI it ships; Dobby stays for x86_64 emulator builds.

| | Dobby | shadowhook |
| --- | ---: | ---: |
| stripped `libastral.so` (arm64) | 21,144,928 B | 21,207,264 B |
| maintained | sporadic fork | released 2026-11 |
| relocation | generic | arm64 instruction fixups, islands for short functions |

shadowhook runs in unique mode, so a second hook on the same ART function fails instead of chaining, and it links against the xDL astral already builds, without its JNI glue. Checked on the AVD: Discord starts on Phoenix, the 20 Java hooks install and plugins draw.
