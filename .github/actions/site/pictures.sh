#!/usr/bin/env bash
set -euo pipefail

STORE="https://files.astral.llc"
UPLOAD="https://api.astral.llc/v1/addon-pictures"
AUDIENCE="https://api.astral.llc"
LIST="catalog/pictures.txt"
POINTER="version https://git-lfs.github.com/spec/v1"
BATCH=400
AT_ONCE=16

catalog_pictures() {
  find site/catalog -type f \( -path '*/emoji/*' -o -path '*/animated/*' \) | LC_ALL=C sort
}

wanted() {
  local pictures="$RUNNER_TEMP/pictures.all" pointers="$RUNNER_TEMP/pictures.pointers"
  catalog_pictures > "$pictures"
  tr '\n' '\0' < "$pictures" | { xargs -0 grep -lF "$POINTER" || true; } | LC_ALL=C sort > "$pointers"
  {
    tr '\n' '\0' < "$pointers" | xargs -0 -r awk '/^oid sha256:/ { print substr($2, 8) "  " FILENAME }'
    LC_ALL=C comm -23 "$pictures" "$pointers" | tr '\n' '\0' | xargs -0 -r sha256sum
  } | sed 's|  site/| |' | LC_ALL=C sort
}

token() {
  curl --fail --silent --show-error --retry 5 -H "Authorization: Bearer $ACTIONS_ID_TOKEN_REQUEST_TOKEN" "$ACTIONS_ID_TOKEN_REQUEST_URL&audience=$AUDIENCE" | jq -r .value
}

send() {
  local digest="$1" path="$2" file="$3"
  curl --fail --silent --show-error --retry 5 --retry-all-errors --output /dev/null \
    -X PUT -H "Authorization: Bearer $UPLOAD_TOKEN" -H "x-sha256: $digest" --data-binary "@$file" "$UPLOAD/$path"
}

send_picture() {
  local digest="${1%% *}" path="${1#* }"
  local file="site/$path"
  if grep -qF "$POINTER" "$file"; then
    file=".git/lfs/objects/${digest:0:2}/${digest:2:2}/$digest"
  fi
  send "$digest" "$path" "$file"
}

served_from_store() {
  local picture headers
  picture="$(git ls-files 'packages/addons/emoji-packs/fluent/emoji/*' | head -n 1)"
  headers="$(curl --silent --show-error --head --retry 3 "https://astral.llc/catalog/emoji-packs/fluent/emoji/${picture##*/}?t=$(date +%s)" | tr -d '\r')"
  grep -qE '^HTTP/[0-9.]+ 200' <<<"$headers" && ! grep -qi '^x-github-request-id:' <<<"$headers"
}

store() {
  local work="$RUNNER_TEMP/pictures" status
  mkdir -p "$work"
  wanted > "$work/wanted"
  status="$(curl --silent --show-error --retry 5 --retry-all-errors -H "Cache-Control: no-cache" "$STORE/$LIST?t=$(date +%s)" -o "$work/stored" -w '%{http_code}')"
  case "$status" in
    200) ;;
    404) : > "$work/stored" ;;
    *) echo "::error::Could not read which pictures are stored (HTTP $status)" && exit 1 ;;
  esac
  LC_ALL=C comm -23 "$work/wanted" "$work/stored" > "$work/missing"
  echo "$(wc -l < "$work/missing" | tr -d ' ') of $(wc -l < "$work/wanted" | tr -d ' ') pack pictures are new in the store." >> "$GITHUB_STEP_SUMMARY"
  if [ -s "$work/missing" ]; then
    if [ "$SERVED" = true ]; then
      git lfs fetch origin "$SIGNED"
    fi
    split -l "$BATCH" "$work/missing" "$work/batch-"
    export -f send send_picture
    export POINTER UPLOAD UPLOAD_TOKEN
    for batch in "$work"/batch-*; do
      UPLOAD_TOKEN="$(token)"
      echo "::add-mask::$UPLOAD_TOKEN"
      tr '\n' '\0' < "$batch" | xargs -0 -n 1 -P "$AT_ONCE" bash -c 'set -euo pipefail; send_picture "$1"' _
    done
  fi
  if ! cmp -s "$work/wanted" "$work/stored"; then
    UPLOAD_TOKEN="$(token)"
    echo "::add-mask::$UPLOAD_TOKEN"
    send "$(sha256sum "$work/wanted" | cut -d ' ' -f1)" "$LIST" "$work/wanted"
  fi
  if [ "$SERVED" = true ]; then
    catalog_pictures | tr '\n' '\0' | xargs -0 rm -f
  fi
}

case "${1:-}" in
  served)
    if served_from_store; then
      echo "served=true" >> "$GITHUB_OUTPUT"
      echo "astral.llc serves the pack pictures from their own store." >> "$GITHUB_STEP_SUMMARY"
    fi
    ;;
  store) store ;;
  *) echo "usage: pictures.sh served|store" >&2 && exit 2 ;;
esac
