#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
output="$1"
attempts="${BUNDLE_ATTEMPTS:-24}"
archive="$(mktemp)"
url="https://api.astral.llc/v1/website/$("$root/apps/web/deploy/inputs.sh").tar.zst"

for ((attempt = 1; attempt <= attempts; attempt++)); do
	if curl --fail --silent --show-error --location --output "$archive" "$url"; then
		mkdir -p "$output"
		tar --zstd -xf "$archive" -C "$output"
		rm -f "$archive"
		echo "Using the bundle CI built: $url"
		exit 0
	fi

	sleep 10
done

rm -f "$archive"
echo "CI has no bundle at $url" >&2
exit 1
