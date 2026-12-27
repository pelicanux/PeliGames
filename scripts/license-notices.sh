#!/usr/bin/env bash
# Generate the dependency notices shipped in the packages (licenses/generated/).
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
metadata=$(mktemp -d /tmp/peligames-license-metadata-XXXXXX)
trap 'rm -rf "$metadata"' EXIT
# PeliRun and the in-game overlay are embedded in the launcher, each with its own locked graph.
pelirun=$(find "$root" -path '*/launch-runtime/Cargo.toml' -not -path '*/target/*' -print -quit)
[[ -n $pelirun ]] || { echo 'Código do PeliRun (launch-runtime) não encontrado.' >&2; exit 1; }
files=()
overlay="$root/tools/game-overlay"
for manifest in "$root/native/Cargo.toml" "$pelirun" "$overlay/Cargo.toml" "$overlay/audit/Cargo.toml"; do
  file="$metadata/${#files[@]}.json"
  cargo metadata --format-version 1 --locked --offline --filter-platform x86_64-unknown-linux-gnu \
    --manifest-path "$manifest" > "$file"
  files+=("$file")
done
# Notices of components that are no longer shipped must not stay behind.
rm -rf "$root/licenses/generated"
bun "$root/scripts/generate-license-notices.ts" "${files[@]}"
