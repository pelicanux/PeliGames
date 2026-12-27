#!/usr/bin/env bash
# Builds the RPM from the compiled executables. In a Distrobox container without rpmbuild,
# the host's one is used.
set -euo pipefail
source "$(dirname "$0")/common.sh"
usage='Uso: rpm.sh --check | PASTA_DOS_EXECUTAVEIS PASTA_DE_SAIDA'
if ! command -v rpmbuild >/dev/null; then
  if command -v distrobox-host-exec >/dev/null && distrobox-host-exec sh -c 'command -v rpmbuild' >/dev/null; then
    exec distrobox-host-exec bash "$packaging/rpm.sh" "$@"
  fi
  echo 'Para gerar o RPM, instale rpmbuild (pacote rpm-build no Fedora, rpm no Ubuntu).' >&2
  exit 1
fi
[[ ${1:-} != --check ]] || exit 0
binaries=$(realpath "${1:?$usage}")
output=$(realpath "${2:?$usage}")

work=$(mktemp -d /tmp/peligames-rpm-XXXXXX)
trap 'rm -rf "$work"' EXIT
install_system_tree "$binaries" "$work/tree"
rpmbuild -bb --quiet --target x86_64 --buildroot "$work/buildroot" \
  --define "_topdir $work" --define "_tmppath $work" \
  --define "launcher_version $version" --define "launcher_tree $work/tree" \
  "$packaging/peligames.spec"
publish_file "$work/RPMS/x86_64/peligames-$version-1.x86_64.rpm" "$output/$rpm_file"
