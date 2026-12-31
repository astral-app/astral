api="$GITHUB_API_URL/repos/$GITHUB_REPOSITORY/actions"

ask() {
  curl --fail --silent --show-error --location --max-time 30 --header "Authorization: Bearer $TOKEN" "$api/$1"
}

cli_is_stored() {
  local ref stored
  for ref in refs/heads/main "$GITHUB_REF"; do
    stored=$(ask "caches?key=$KEY&ref=$ref" | jq --arg key "$KEY" '[.actions_caches[] | select(.key == $key)] | length') || stored=0
    if [ "${stored:-0}" -gt 0 ]; then
      return 0
    fi
  done
  return 1
}

build_unless_stored() {
  local build asked=$SECONDS
  set -m
  "$@" &
  build=$!
  set +m
  while kill -0 "$build" 2> /dev/null; do
    if [ $((SECONDS - asked)) -ge 20 ]; then
      asked=$SECONDS
      if cli_is_stored; then
        docker kill "astral-cli-$GITHUB_RUN_ID" > /dev/null 2>&1 || true
        kill -KILL -- "-$build" 2> /dev/null || true
        wait "$build" 2> /dev/null || true
        echo "Another job finished the astral CLI first, so this build stops"
        echo "stored=true" >> "$GITHUB_OUTPUT"
        return 0
      fi
    fi
    sleep 1
  done
  wait "$build" || return
  echo "built=true" >> "$GITHUB_OUTPUT"
}
