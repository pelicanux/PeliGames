#!/usr/bin/env bash
# Builds the AppImage from the compiled executables, on the distribution they were compiled on:
# the libraries they link to and their copyright files come from its packages.
set -euo pipefail
source "$(dirname "$0")/common.sh"
usage='Uso: appimage.sh --check | PASTA_DOS_EXECUTAVEIS PASTA_DE_SAIDA'

# The runtime is the program at the start of the AppImage that mounts or extracts the rest.
runtime_url=https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
runtime_sha256=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
runtime=${PELIGAMES_APPIMAGE_RUNTIME:-}
find_runtime() {
  if [[ -n $runtime ]]; then
    [[ -f $runtime ]] || { echo "Runtime do AppImage não encontrado: $runtime" >&2; return 1; }
    return
  fi
  runtime="${XDG_CACHE_HOME:-$HOME/.cache}/PeliGames-build/appimage/runtime-x86_64-20251108"
  if [[ ! -f $runtime ]]; then
    cat >&2 <<HELP
Falta o runtime do AppImage. Baixe-o uma vez, antes de compilar:
  curl --fail --location --create-dirs -o '$runtime' \\
    $runtime_url
HELP
    return 1
  fi
  printf '%s  %s\n' "$runtime_sha256" "$runtime" | sha256sum --check --status || {
    echo "O SHA-256 do runtime do AppImage não confere: $runtime" >&2
    return 1
  }
}
require_commands dpkg-query ldd mksquashfs patchelf readelf sha256sum
find_runtime
[[ ${1:-} != --check ]] || exit 0
binaries=$(realpath "${1:?$usage}")
output=$(realpath "${2:?$usage}")

# Left to the system: the C runtime, and what must match its drivers, display and audio servers.
# https://github.com/AppImageCommunity/pkg2appimage/blob/master/excludelist
system_libraries=(
  ld-linux-x86-64.so.2 libc.so.6 libm.so.6 libdl.so.2 libpthread.so.0 librt.so.1 libresolv.so.2
  libgcc_s.so.1 libstdc++.so.6 libz.so.1 libexpat.so.1 libasound.so.2 libpipewire-0.3.so.0
  libGL.so.1 libEGL.so.1 libGLX.so.0 libGLdispatch.so.0 libOpenGL.so.0 libvulkan.so.1
  libdrm.so.2 libgbm.so.1 libwayland-client.so.0 libX11.so.6 libX11-xcb.so.1 libxcb.so.1
  libfontconfig.so.1 libfreetype.so.6 libharfbuzz.so.0 libfribidi.so.0
)

work=$(mktemp -d /tmp/peligames-appimage-XXXXXX)
trap 'rm -rf "$work"' EXIT
app="$work/PeliGames.AppDir"
install -Dm755 -t "$app/usr/bin" "$binaries/peligames" "$binaries/pelinstall"
mkdir -p "$app/usr/lib"
install_shared_files "$app"

declare -A resolved=()
while read -r name arrow path _; do
  if [[ $arrow == '=>' ]]; then resolved[$name]=$path; fi
done < <(ldd "$binaries/peligames" && ldd "$binaries/pelinstall")

copy_copyright() {
  local library package
  library=$(realpath "$1")
  # Depending on the package, dpkg records the path with or without the /usr prefix.
  package=$(dpkg-query --search "$library" "${library#/usr}" 2>/dev/null | head -n1 | cut -d: -f1) || true
  [[ -n $package && -f "/usr/share/doc/$package/copyright" ]] || {
    echo "Aviso de licença não encontrado para $library" >&2
    return 1
  }
  install -Dm644 "/usr/share/doc/$package/copyright" "$app/usr/share/doc/$package/copyright"
}

# Copies the libraries that a file needs, and the ones those need.
bundle_libraries() {
  local name path
  for name in $(LC_ALL=C readelf -d "$1" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p'); do
    if [[ " ${system_libraries[*]} " == *" $name "* || -f "$app/usr/lib/$name" ]]; then continue; fi
    path=${resolved[$name]:-}
    [[ $path == /* ]] || { echo "Biblioteca não encontrada: $name" >&2; return 1; }
    install -m644 "$path" "$app/usr/lib/$name"
    copy_copyright "$path"
    bundle_libraries "$app/usr/lib/$name"
  done
}
for name in peligames pelinstall; do bundle_libraries "$app/usr/bin/$name"; done
# The copyright files refer to license texts that only Debian systems have.
grep -rhoE '/usr/share/common-licenses/[A-Za-z0-9.-]*[A-Za-z0-9]' "$app/usr/share/doc" | sort -u |
  while read -r license; do install -Dm644 "$license" "$app$license"; done
# Relative search paths instead of LD_LIBRARY_PATH, which games and tools would inherit.
patchelf --set-rpath "\$ORIGIN/../lib" "$app/usr/bin/peligames"
for library in "$app/usr/lib/"*.so*; do patchelf --set-rpath "\$ORIGIN" "$library"; done

ln -s usr/bin/peligames "$app/AppRun"
ln -s usr/share/applications/PeliGames.desktop "$app/PeliGames.desktop"
ln -s usr/share/icons/hicolor/256x256/apps/peligames.png "$app/peligames.png"
ln -s peligames.png "$app/.DirIcon"

mksquashfs "$app" "$work/contents" -root-owned -noappend -no-xattrs -comp zstd -quiet -no-progress
cat "$runtime" "$work/contents" > "$work/image"
publish_file "$work/image" "$output/$appimage_file" 755
