#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
ignored=()

while read -r path; do
	if [[ -n $path && $path != \#* ]]; then
		ignored+=(":(exclude)$path")
	fi
done <"$root/apps/web/deploy-ignore"

git -c safe.directory="$root" -C "$root" ls-files --stage -- . "${ignored[@]}" | sha256sum | cut -d' ' -f1
