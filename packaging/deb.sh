#!/usr/bin/env bash
# Builds the DEB from the compiled executables. Needs dpkg-dev on the distribution they were
# compiled on: dpkg-shlibdeps names the packages of the libraries they link to.
set -euo pipefail
source "$(dirname "$0")/common.sh"
usage='Uso: deb.sh --check | PASTA_DOS_EXECUTAVEIS PASTA_DE_SAIDA'
require_commands dpkg-deb dpkg-shlibdeps
[[ ${1:-} != --check ]] || exit 0
binaries=$(realpath "${1:?$usage}")
output=$(realpath "${2:?$usage}")

# Opened with dlopen, so dpkg-shlibdeps cannot see them. Vulkan draws the interface; the
# screen sharing library aborts the whole program when one of the others is missing.
depends=(
  libvulkan1 libwayland-client0 libdrm2 libgbm1 libva2 libva-drm2
  libx11-6 libxext6 libxfixes3 libxrandr2 libxdamage1 libxcomposite1
  # Keyring, disks and HTTPS certificates.
  libsecret-tools udisks2 ca-certificates
)
# Used by single features: administrator requests, file dialogs, links, UMU and audio capture.
recommends=(pkexec xdg-desktop-portal xdg-utils python3 pulseaudio-utils)
join() { local list; printf -v list '%s, ' "$@"; echo "${list%, }"; }

work=$(mktemp -d /tmp/peligames-deb-XXXXXX)
trap 'rm -rf "$work"' EXIT
tree="$work/tree"
mkdir -p "$tree/DEBIAN" "$work/shlibs/debian"
install_system_tree "$binaries" "$tree"

printf 'Source: peligames\n\nPackage: peligames\nArchitecture: amd64\n' > "$work/shlibs/debian/control"
linked=$(cd "$work/shlibs" && dpkg-shlibdeps -O "$tree/opt/PeliGames/peligames" "$tree/opt/PeliGames/pelinstall")
linked=${linked#shlibs:Depends=}
[[ -n $linked ]] || { echo 'Dependências dos executáveis não identificadas.' >&2; exit 1; }

(cd "$tree" && find opt usr -type f -print0 | sort -z | xargs -0 md5sum) > "$tree/DEBIAN/md5sums"
# `peli-games` was the package name of the first releases.
cat > "$tree/DEBIAN/control" <<CONTROL
Package: peligames
Version: $version
Architecture: amd64
Installed-Size: $(du -sk --exclude=DEBIAN "$tree" | cut -f1)
Maintainer: Pelicano
Section: games
Priority: optional
Homepage: https://github.com/pelicanux/PeliGames
Depends: $linked, $(join "${depends[@]}")
Recommends: $(join "${recommends[@]}")
Conflicts: peli-games
Replaces: peli-games
Description: Instalando jogos na base da humilhação
 PeliGames integra biblioteca, Proton, ferramentas Wine, Pelinstall e gerenciamento de mods.
CONTROL

dpkg-deb --build --root-owner-group -Zxz "$tree" "$work/package.deb"
publish_file "$work/package.deb" "$output/$deb_file"
