#!/usr/bin/env bash
# Compiles the launcher and builds its packages into Release/. Publishes nothing.
set -euo pipefail
cd "$(dirname "$0")/.."
usage='Uso: scripts/build-release.sh [deb,rpm,appimage | none]'
formats=()
if [[ ${1:-} != none ]]; then IFS=, read -ra formats <<< "${1:-deb,rpm,appimage}"; fi
# A missing tool must stop here, not after the compilation.
for format in "${formats[@]}"; do
  case "$format" in deb|rpm|appimage) ;; *) echo "$usage" >&2; exit 2 ;; esac
  bash "packaging/$format.sh" --check
done

build_target=$(mktemp -d /tmp/peligames-release-XXXXXX)
trap 'rm -rf "$build_target"' EXIT
if [[ $(findmnt -no FSTYPE -T "$build_target" | sort -u) != tmpfs ]]; then
  echo 'A compilação precisa de /tmp em memória RAM (tmpfs).' >&2
  exit 1
fi
export CARGO_TARGET_DIR="$build_target"
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-$(nproc)}
export CARGO_INCREMENTAL=0
# Panic messages carry source paths: keep the folders of who compiles out of the packages.
# The last match wins, so the project comes after the home that may contain it.
export RUSTFLAGS="--remap-path-prefix=$HOME=/build ${RUSTFLAGS:-} --remap-path-prefix=$PWD=/peligames"
export PATH="${BUN_INSTALL:-$HOME/.bun}/bin:${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
source scripts/native-voice-toolchain.sh
bash scripts/license-notices.sh
# After the notices of the dependencies, which start licenses/generated/ over.
export PELIGAMES_INSTALLER_VERIFIER="$build_target/installer-verifier/osslsigncode.gz"
bash scripts/installer-verifier.sh "$(dirname "$PELIGAMES_INSTALLER_VERIFIER")"
cargo build --release --locked --offline --manifest-path native/Cargo.toml -p peligames-native --bins

source packaging/common.sh
binaries="$build_target/packaged"
install -Dm755 "$build_target/release/peligames-native" "$binaries/peligames"
install -Dm755 "$build_target/release/pelinstall" "$binaries/pelinstall"
mkdir -p Release
rm -rf Release/licenses
install_licenses Release/licenses
for name in peligames pelinstall; do publish_file "$binaries/$name" "Release/$name" 755; done
for format in "${formats[@]}"; do bash "packaging/$format.sh" "$binaries" Release; done
# Started by root in a container, the results still belong to the owner of the project.
if [[ $EUID -eq 0 ]]; then chown -R "$(stat -c '%u:%g' .)" Release licenses/generated; fi
