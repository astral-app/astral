#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
output="$1"

rm -rf "$root/target/studio"
if [ -n "${SIMULATOR:-}" ]; then
	mkdir -p "$root/target"
	tar --zstd -xf "$SIMULATOR" -C "$root/target"
fi
cd "$root/apps/web"
bun install --frozen-lockfile
bun run build
bun scripts/boot-phone.ts
bun scripts/engine-differences.ts
mkdir -p "$output"
cp -a dist package.json bun.lock "$output/"
bun build scripts/serve.ts --target bun --outdir "$output/scripts"
touch "$output/scripts/migrate.js"
cd "$output"
bun install --production --frozen-lockfile
