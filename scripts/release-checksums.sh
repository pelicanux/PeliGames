#!/usr/bin/env bash
# Lists the SHA-256 of the executables inside each package of Release/, as
# PeliGames_<version>_binaries.sha256. Published with the release, it tells an
# official build from a local one.
# Runs on the host: needs bsdtar (reads .deb and .rpm) and sha256sum.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
source "$root/packaging/common.sh"
release="$root/Release"
appimage="$release/$appimage_file"
deb="$release/$deb_file"
rpm="$release/$rpm_file"
for package in "$appimage" "$deb" "$rpm"; do
  [[ -f "$package" ]] || { echo "Pacote ausente: $package" >&2; exit 1; }
done
# The AppImage name has no version: it must come from a build after the version bump.
[[ "$appimage" -nt "$root/native/Cargo.toml" ]] || { echo "$appimage_file é anterior à versão $version. Compile de novo." >&2; exit 1; }
command -v bsdtar >/dev/null || { echo 'Instale bsdtar (libarchive) para ler os pacotes.' >&2; exit 1; }
work=$(mktemp -d /tmp/peligames-checksums-XXXXXX)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/appimage" "$work/deb" "$work/rpm"
# The AppImage runtime extracts without FUSE.
(cd "$work/appimage" && APPIMAGE_EXTRACT_AND_RUN=1 "$appimage" --appimage-extract >/dev/null)
bsdtar -xOf "$deb" 'data.tar*' | bsdtar -xf - -C "$work/deb"
bsdtar -xf "$rpm" -C "$work/rpm"
output="$release/PeliGames_${version}_binaries.sha256"
{
  for format in appimage deb rpm; do
    while IFS= read -r -d '' file; do
      printf '%s  %s/%s\n' "$(sha256sum "$file" | cut -d' ' -f1)" "$format" "${file#"$work/$format/"}"
    done < <(find "$work/$format" -type f \( -name peligames -o -name pelinstall \) -print0 | sort -z)
  done
} > "$output.part"
[[ $(wc -l < "$output.part") -ge 6 ]] || { rm -f "$output.part"; echo 'Executáveis não encontrados em todos os pacotes.' >&2; exit 1; }
mv -f "$output.part" "$output"
echo "Hashes dos executáveis: $output"
