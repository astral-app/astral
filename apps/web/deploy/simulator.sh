#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
cd "$root"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
rustc --edition 2024 -o "$work/closure" .github/actions/cli-key/closure.rs

sources=(
	.cargo
	Cargo.lock
	Cargo.toml
	apps/web/deploy/simulator.sh
	apps/web/public/discord-fonts
	apps/web/public/discord-icons
	apps/web/src/studio/discord-data
	crates/tools-build/src/wasm_glue.rs
	crates/tools-checks/src/icon_pack.rs
	crates/tools-checks/src/studio.rs
	docs/themes/palettes
	keys
	packages/addons/internal
	packages/sdk
	rust-toolchain.toml
	vendor
	version.txt
)

while read -r crate; do
	sources+=("$crate")
done < <("$work/closure" crates/studio crates/paint-web)

digest() {
	git -c safe.directory="$root" ls-files --stage -- "${sources[@]}" | sha256sum | cut -d' ' -f1
}

compiled_from() {
	cat target/wasm32-wasip1/wasm/astral_studio.d target/wasm32-unknown-unknown/wasm/astral_paint_web.d |
		sed 's/^[^:]*: //' |
		tr ' ' '\n' |
		xargs -r realpath -m --relative-to="$root" |
		grep -vE '^(\.\.|target)/' |
		sort -u
}

check() {
	local listed missing
	listed="$(printf '%s\n' "${sources[@]}" | sed -e 's/[.]/\\./g' -e 's#.*#^&(/|$)#')"
	missing="$(compiled_from | grep -vE "$listed" || true)"

	if [ -n "$missing" ]; then
		echo "The simulator is also made of these files, which apps/web/deploy/simulator.sh does not list:" >&2
		echo "$missing" >&2
		exit 1
	fi
}

"$1"
