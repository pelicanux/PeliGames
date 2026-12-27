#!/usr/bin/env bash
# Publish installable packages from Release; standalone binaries stay local.
set -euo pipefail
repo=pelicanux/PeliGames
root=$(cd "$(dirname "$0")/.." && pwd)
source "$root/packaging/common.sh"
tag="v$version"
# Launchers only offer an experimental release to whoever chose to receive test versions.
prerelease=true
if [[ ${1:-} == --stable ]]; then prerelease=false; shift; fi
notes=${1:?Usage: scripts/publish-release.sh [--stable] /path/to/release-notes.md}
[[ -f "$notes" ]] || { echo 'Release notes file not found.' >&2; exit 1; }
command -v gh >/dev/null || { echo 'Install GitHub CLI and run gh auth login.' >&2; exit 1; }
# The current version only, with the hashes of its executables.
assets=("$appimage_file" "$deb_file" "$rpm_file" "PeliGames_${version}_binaries.sha256")
for index in "${!assets[@]}"; do
  assets[index]="$root/Release/${assets[index]}"
  [[ -f "${assets[index]}" ]] || { echo "Missing ${assets[index]}. Run ./compilar.sh --all first." >&2; exit 1; }
done
# The AppImage name has no version: it must come from a build after the version bump.
[[ "$root/Release/$appimage_file" -nt "$root/native/Cargo.toml" ]] || { echo "$appimage_file é anterior à versão $version. Compile de novo." >&2; exit 1; }
# Refuse overwriting an existing version: every published update gets a new version.
if gh release view "$tag" --repo "$repo" >/dev/null 2>&1; then
  echo "Release $tag already exists. Increase the version before publishing." >&2; exit 1
fi
gh release create "$tag" "${assets[@]}" --repo "$repo" --target "$(git -C "$root" rev-parse HEAD)" --title "PeliGames $version" --notes-file "$notes" --draft --prerelease="$prerelease"
# The release becomes visible to the updater only after every package was uploaded.
gh release edit "$tag" --repo "$repo" --draft=false --prerelease="$prerelease" --latest
