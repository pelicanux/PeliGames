#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
# podman exec starts a non-login shell: ~/.cargo/bin is not on PATH.
# Load rustup's own environment, without depending on the caller's shell.
if [ "${1:-check}" != run ]; then
  rust_env="${CARGO_HOME:-$HOME/.cargo}/env"
  if [ -r "$rust_env" ]; then . "$rust_env"; fi
  if ! command -v cargo >/dev/null 2>&1; then
    echo "Cargo não encontrado. Configure Rust no ambiente de compilação (CARGO_HOME)." >&2
    exit 127
  fi
fi
export CARGO_BUILD_JOBS=8
export CARGO_TARGET_DIR=/tmp/peligames-gpui-check
if [ -z "${CXX:-}" ] && [ -x /usr/bin/clang++-21 ] && [ -x /usr/bin/clang-21 ]; then
  export CC=/usr/bin/clang-21
  export CXX=/usr/bin/clang++-21
fi
# Embedded to check the launcher installers. `build` prepares it once.
verifier=$CARGO_TARGET_DIR/installer-verifier/osslsigncode.gz
if [ "${1:-check}" = build ] && [ ! "$verifier" -nt scripts/installer-verifier.json ]; then
  bash scripts/installer-verifier.sh "${verifier%/*}"
fi
if [ -f "$verifier" ]; then export PELIGAMES_INSTALLER_VERIFIER="$verifier"; fi
case "${1:-check}" in
  check) exec nice -n 19 ionice -c3 cargo check --locked --manifest-path native/Cargo.toml --workspace ;;
  test) exec nice -n 19 ionice -c3 cargo test --locked --manifest-path native/Cargo.toml -p peligames-core -p peligames-desktop -p peligames-scene --lib ;;
  ui-test) exec nice -n 19 ionice -c3 cargo test --locked --manifest-path native/Cargo.toml -p peligames-native --features ui-tests -- --test-threads=1 ;;
  build)
    rm -f /tmp/peligames-gpui-check/debug/peligames-native
    exec nice -n 19 ionice -c3 cargo build --locked --manifest-path native/Cargo.toml -p peligames-native
    ;;
  run) exec /tmp/peligames-gpui-check/debug/peligames-native ;;
  *) echo "Uso: $0 check|test|ui-test|build|run" >&2; exit 2 ;;
esac
