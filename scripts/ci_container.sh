#!/usr/bin/env bash
# Resolve, pull or run inside the prebaked GHCR builder image, falling back
# transparently to the Ubuntu host when the image has not been published yet.
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
TOOLCHAIN=${LUNITA_RUST_TOOLCHAIN:-1.100.1}
OWNER=$(printf '%s' "${GITHUB_REPOSITORY_OWNER:-tuysh}" | tr '[:upper:]' '[:lower:]')
HASH=$(sha256sum "$ROOT/packaging/ci/Dockerfile" "$ROOT/scripts/linux_dependencies.sh" | sha256sum | cut -c1-12)
IMAGE="ghcr.io/${OWNER}/lunita-studio-ci:ubuntu-22.04-rust-${TOOLCHAIN}-${HASH}"
STATE_FILE="${RUNNER_TEMP:-/tmp}/lunita-ci-image"

case ${1:-} in
  image)
    printf '%s\n' "$IMAGE"
    ;;
  prepare)
    mode=${2:-checks}
    rm -f "$STATE_FILE"
    if [[ ${LUNITA_DISABLE_CONTAINER:-} != 1 ]] && command -v docker >/dev/null 2>&1 \
       && docker pull --quiet "$IMAGE" >/dev/null 2>&1; then
      printf '%s\n' "$IMAGE" > "$STATE_FILE"
      [[ -n ${GITHUB_OUTPUT:-} ]] && echo "container=true" >> "$GITHUB_OUTPUT"
      echo "Using prebaked builder container: $IMAGE"
      exit 0
    fi
    [[ -n ${GITHUB_OUTPUT:-} ]] && echo "container=false" >> "$GITHUB_OUTPUT"
    echo "Prebaked image unavailable ($IMAGE); preparing host environment in parallel"
    if [[ $mode == release ]]; then
      bash "$ROOT/scripts/linux_dependencies.sh" release &
      components=()
    else
      bash "$ROOT/scripts/linux_dependencies.sh" &
      components=(--component clippy,rustfmt)
    fi
    deps=$!
    rustup toolchain install "$TOOLCHAIN" --profile minimal "${components[@]}" --no-self-update
    wait "$deps"
    ;;
  run)
    shift
    if [[ -s $STATE_FILE ]]; then
      img=$(<"$STATE_FILE")
      mkdir -p "$HOME/.cargo"
      exec docker run --rm \
        --user "$(id -u):$(id -g)" \
        --shm-size=4g \
        -e CI="${CI:-true}" \
        -e HOME=/tmp \
        -e CARGO_HOME="$HOME/.cargo" \
        -e CARGO_INCREMENTAL="${CARGO_INCREMENTAL:-0}" \
        -e CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="${CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS:--C link-arg=-fuse-ld=lld}" \
        -e GITHUB_REF_TYPE="${GITHUB_REF_TYPE:-}" \
        -e GITHUB_REF_NAME="${GITHUB_REF_NAME:-}" \
        -e SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-}" \
        -e TAG="${TAG:-}" \
        -v "$HOME/.cargo:$HOME/.cargo" \
        -v "$ROOT:$ROOT" \
        -w "$PWD" \
        "$img" "$@"
    else
      sysroot=$(RUSTUP_TOOLCHAIN="$TOOLCHAIN" rustc --print sysroot)
      lld_dir="$sysroot/lib/rustlib/x86_64-unknown-linux-gnu/bin/gcc-ld"
      export RUSTUP_TOOLCHAIN="$TOOLCHAIN"
      export PATH="$sysroot/bin:$lld_dir:$PATH"
      export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="${CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS:--C link-arg=-fuse-ld=lld}"
      exec "$@"
    fi
    ;;
  *)
    echo "Usage: $0 {image|prepare [checks|release]|run <command...>}" >&2
    exit 2
    ;;
esac
