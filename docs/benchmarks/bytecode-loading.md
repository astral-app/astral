# Loading plugin bytecode

Measured 2026-12-11 on Apple silicon: open, load and touch every cache line of a plugin's `.luac`, 20,000 times, mean per load.

| file | size | `read` | `mmap` |
| --- | ---: | ---: | ---: |
| gif-paste `main.luac` | 3,755 B | 12.7 µs | 15.6 µs |
| reviewdb `main.luac` | 19,513 B | 13.5 µs | 16.6 µs |
| shiki-codeblocks `devicons.luac` | 81,083 B | 18.4 µs | 20.9 µs |

The largest bytecode file in the catalog is 81 KB, and at these sizes mapping, faulting and unmapping cost more than one `read` into a buffer, so plugins keep reading bytecode with `read`.
