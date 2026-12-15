# serde derive cost, and whether facet would pay

`facet` replaces serde's per-type generated code with one reflected shape per type and generic (de)serializers that walk it. Whether that is worth a migration depends on how much of the build serde's derives are. Measured on 2026-12-15, debug profile, Apple silicon, on `astral-lint`, the workspace crate with the most serde derives.

`cargo +nightly rustc -p astral-lint --lib -- -Zmacro-stats`:

| Macro | Uses | Expanded lines | Per use |
| --- | --- | --- | --- |
| `#[derive(Deserialize)]` | 16 | 10,405 | 650 |
| `#[derive(Serialize)]` | 28 | 1,387 | 50 |
| every other macro | | 2,970 | |

The crate's own source is 7,315 lines, so serde's expansion is 1.6 times the hand-written code. `-Ztime-passes` on the same crate:

| Pass | Seconds |
| --- | --- |
| macro expansion | 0.11 |
| type checking | 0.29 |
| codegen | 1.02 |
| LLVM | 2.26 |
| total | 7.05 |

## Verdict

Not worth a migration. Expansion itself costs a tenth of a second; the generated `Deserialize` code mostly costs at codegen and LLVM, where [llvm-lines.md](llvm-lines.md) puts `serde_json` at 3% of astral-core's IR. Moving to facet would also mean replacing `toml`, `toml_edit` and `serde_json`, which are built on serde's traits, across every crate. The cheaper lever, if serde ever shows up, is fewer `Deserialize` derives: the large `visit_map` bodies come from types deserialized through several formats, as `settings::layout::Row` is three times.

To repeat: `CARGO_TARGET_DIR=<scratch> cargo +nightly rustc -p <crate> --lib -- -Zmacro-stats` and `-Ztime-passes`.
