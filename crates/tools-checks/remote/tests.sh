set -euo pipefail

commit=$1
base=$2
home="$HOME/.local/share/astral-remote"
cache="$HOME/.local/share/astral-runner/cache"
work="$home/work"
name=astral-remote

say() { printf 'remote: %s\n' "$*"; }

ci_runs() { pgrep -f Runner.Worker > /dev/null; }

give_way() {
  local paused=
  while kill -0 $$ 2> /dev/null; do
    if ci_runs; then
      if [ -z "$paused" ] && docker pause "$name" > /dev/null 2>&1; then
        paused=1
        say "paused while a CI job runs"
      fi
    elif [ -n "$paused" ]; then
      docker unpause "$name" > /dev/null 2>&1 || true
      paused=
      say "going on"
    fi
    sleep 2
  done
}

if [ -f "$home/running" ] && grep -qs astral-remote-tests "/proc/$(cat "$home/running")/cmdline"; then
  say "stopping the run before this one"
  kill "$(cat "$home/running")" || true
fi
echo $$ > "$home/running"
docker unpause "$name" > /dev/null 2>&1 || true
docker restart --time 0 "$name" > /dev/null 2>&1 || true

cd "$work"
git checkout --quiet --force --detach "$commit"
git clean --quiet -d --force
image=$(sed -nE 's/^base = "(.*)"$/\1/p' .github/ci-image/images.toml)
recipe=.github/actions/whizzler
compiler=$(cat rust-toolchain.toml "$recipe/revision" "$recipe/install.sh" | sha256sum | cut -c1-16)

if [ "$(docker inspect --format '{{.Config.Image}} {{.State.Running}}' "$name" 2> /dev/null)" != "$image true" ]; then
  say "starting the container"
  docker rm --force "$name" > /dev/null 2>&1 || true
  docker run --detach --name "$name" --init --cpu-shares 2 --oom-score-adj 900 --memory 5g --cap-add SYS_PTRACE \
    --tmpfs /test-files:size=2g,exec \
    --volume "$cache:/astral-cache" \
    --volume "$cache/cargo-registry:/opt/cargo/registry" \
    --volume "$cache/cargo-git:/opt/cargo/git" \
    --volume "$work:/__w/astral/astral" \
    --workdir /__w/astral/astral "$image" sleep infinity > /dev/null
fi

if docker exec "$name" test ! -d /astral-cache/target/remote; then
  ! ci_runs || say "waiting for CI to finish before copying its build"
  while ci_runs; do sleep 5; done
fi

give_way &
watcher=$!
trap 'kill "$watcher" 2> /dev/null; docker unpause "$name" > /dev/null 2>&1 || true' EXIT

docker exec --interactive --env "ASTRAL_BASE=$base" --env "COMPILER=$compiler" "$name" bash -s <<'INSIDE'
set -euo pipefail
export HOME=/root WHIZZLER_HOME=/opt/whizzler WHIZZLER_STORE=/astral-cache/whizzler/depot WHIZZLER_STORE_MAX_SIZE=60G
export WHIZZLER_STRICT=1 WHIZZLER_LTO=off WHIZZLER_LAZY_LIBS=0 WHIZZLER_REPLAY=0 WHIZZLER_HOTEDIT_OFF=1 WHIZZLER_TARGET_SWEEP=0
export CARGO_UNSTABLE_CHECKSUM_FRESHNESS=true RUSTC_BOOTSTRAP=1
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_STRIP=debuginfo CARGO_PROFILE_TEST_STRIP=debuginfo
export ASTRAL_NATIVE_CACHE=/astral-cache/native ASTRAL_PASSED_TESTS=/astral-cache/passed-tests ASTRAL_FULL=0 CI=true
export TMPDIR=/test-files PATH="$WHIZZLER_HOME/bin:/opt/astral-tools:$PATH"
RUSTUP_TOOLCHAIN=$(sed -nE 's/^channel = "(.*)"$/\1/p' rust-toolchain.toml)
export RUSTUP_TOOLCHAIN

if [ "$(cat /opt/astral-compiler 2> /dev/null)" != "$COMPILER" ]; then
  echo "remote: setting up the compiler"
  kit="/astral-cache/whizzler/kits/whizzler-Linux-X64-$COMPILER-portable"
  (cd "$kit" && sha256sum --check --status SHA256SUMS) || { echo "remote: CI has not built this compiler yet"; exit 1; }
  rm -rf "$WHIZZLER_HOME"
  mkdir -p "$WHIZZLER_HOME" /opt/astral-tools
  cp -R "$kit/bin" "$kit/backend" "$WHIZZLER_HOME/"
  field() { sed -nE "/^  $1:/,/default:/s/^ +default: //p" .github/actions/wild/action.yml | tr -d '"'; }
  version=$(field version)
  file="wild-linker-$version-x86_64-unknown-linux-gnu"
  curl -fsSL -o /tmp/wild.tar.gz "https://github.com/davidlattimore/wild/releases/download/$version/$file.tar.gz"
  echo "$(field sha256)  /tmp/wild.tar.gz" | sha256sum --check --quiet
  tar -xzf /tmp/wild.tar.gz -C /opt/astral-tools --strip-components=1 "$file/wild"
  printf '#!/bin/sh\nexec clang --ld-path=/opt/astral-tools/wild "$@"\n' > /opt/astral-tools/clang-wild
  chmod +x /opt/astral-tools/clang-wild
  command -v strace > /dev/null || { apt-get update -qq && apt-get install -qq -y strace > /dev/null; }
  curl -fsSL https://get.nexte.st/latest/linux | tar -xz -C /opt/astral-tools
  echo "$COMPILER" > /opt/astral-compiler
fi
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=/opt/astral-tools/clang-wild

kept=/astral-cache/target/remote
if [ -d "$kept" ] && { [ "$(cat "$kept/.compiler")" != "$COMPILER" ] || [ "$(du -s --block-size=1G "$kept" | cut -f1)" -gt 60 ]; }; then
  rm -rf "$kept"
fi
if [ ! -d "$kept" ]; then
  echo "remote: starting from CI's last build"
  if [ "$(cat /astral-cache/target/rust-tests/.compiler 2> /dev/null)" = "$COMPILER" ]; then
    rm -rf "$kept.new"
    cp -a --reflink=always /astral-cache/target/rust-tests "$kept.new"
  else
    mkdir -p "$kept.new"
  fi
  echo "$COMPILER" > "$kept.new/.compiler"
  mv -T "$kept.new" "$kept"
fi
ln -sfn "$kept" target

whizzler build --quiet -p astral-start
cp target/debug/astral-start /opt/astral-tools/astral-start
astral-start test --only rust
INSIDE
