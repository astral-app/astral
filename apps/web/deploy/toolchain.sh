#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"

apt-get install -y --no-install-recommends build-essential clang pkg-config libssl-dev libsqlite3-dev fonts-dejavu-core
curl --fail --silent --show-error --location https://sh.rustup.rs -o /tmp/rustup.sh
sh /tmp/rustup.sh -y --no-modify-path --profile minimal --default-toolchain none
rm /tmp/rustup.sh
cd "$root"
rustup toolchain install
rustup target add wasm32-wasip1
