#!/bin/sh
set -eu

recipe=$(cd "$(dirname "$0")" && pwd)
toolchain=$(sed -nE 's/^channel = "(.*)"$/\1/p' "$recipe/../../../rust-toolchain.toml")
source=${WHIZZLER_SOURCE:-$(mktemp -d)}

unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR
export RUSTUP_TOOLCHAIN="$toolchain" CARGO_BUILD_RUSTC_WRAPPER="" RUSTC_WRAPPER=""

rustup toolchain install "$toolchain" --profile minimal --no-self-update --component rustc-dev,rust-src,llvm-tools

git -C "$source" init --quiet
git -C "$source" fetch --quiet --depth=1 https://github.com/castdrian/whizzler.git "$(cat "$recipe/revision")"
git -C "$source" checkout --quiet --force --detach FETCH_HEAD

cd "$source"
cargo build --quiet --locked --release --target-dir target -p whizzler-conductor -p whizzler-cc -p wz-core
RUSTC_BOOTSTRAP=1 cargo build --quiet --locked --release --target-dir target --manifest-path v2/crates/wz-mir/Cargo.toml

case "$(uname -s)" in
  Darwin) library=librustc_codegen_whizzler_v2.dylib ;;
  *) library=librustc_codegen_whizzler_v2.so ;;
esac

target/release/whizzler kit deploy --toolchain "$toolchain" --plugin "target/release/$library"
"${WHIZZLER_HOME:-$HOME/.whizzler}/bin/whizzler" pool shutdown
cp "$recipe/revision" "${WHIZZLER_HOME:-$HOME/.whizzler}/astral-revision"
