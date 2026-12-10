# CI

## Merge queue

`ci.yml` also runs on `merge_group`. With the repository variable `MERGE_QUEUE` set to `true`, pull requests run the fast checks (lint, the Rust tests the change affects, the CLI) and skip the native builds; the queue builds the Android library and module and the iOS tweak once per batch before it merges. Turn the queue on in the `main` ruleset with the same required checks, then set the variable. Without it, pull requests keep building everything.

## Runners

GitHub-hosted jobs take their label from `LINUX_RUNNER` (default `ubuntu-latest`) and `ARM_RUNNER` (default `ubuntu-24.04-arm`). To move them to Ubicloud, install the Ubicloud GitHub App on the organization and set `LINUX_RUNNER` to `ubicloud-standard-4` and `ARM_RUNNER` to `ubicloud-standard-4-arm`; unset them to go back. Releases stay on Avrea.

## Android native library

`android-core` builds one job per ABI (`arm64-v8a`, `x86_64`) in parallel, each with its own mbx cache, and uploads `astral-native-android-<abi>`. `android-module` merges them before packaging.
