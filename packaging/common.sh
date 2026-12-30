# Sourced by the package builders: names, version and the files every format installs.
umask 022
packaging=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
project=$(dirname "$packaging")

# The workspace version is the only place where the launcher version is declared.
version=$(awk '/^\[/ { section = $0 }
  section == "[workspace.package]" && /^version *=/ { gsub(/^[^"]*"|".*$/, ""); print; exit }' \
  "$project/native/Cargo.toml")
# DEB and RPM order pre-release suffixes differently from semver, which the updater uses.
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || {
  echo "Versão inválida em native/Cargo.toml: '$version' (esperado X.Y.Z)." >&2
  exit 1
}

# Installed launchers choose the update by these names: format and architecture must stay in
# them. The AppImage has no version because updates replace it in place.
deb_file="PeliGames_${version}_amd64.deb"
rpm_file="PeliGames-${version}-1.x86_64.rpm"
appimage_file=PeliGames-x86_64.AppImage

require_commands() {
  local command
  for command in "$@"; do
    command -v "$command" >/dev/null || {
      echo "Comando necessário não encontrado: $command" >&2
      return 1
    }
  done
}

# Launcher entry, icons and licenses, at the same paths in every format.
install_shared_files() {
  local root=$1 size
  install -Dm644 "$packaging/linux/PeliGames.desktop" "$root/usr/share/applications/PeliGames.desktop"
  for size in 32x32 128x128 256x256; do
    install -Dm644 "$packaging/icons/$size.png" "$root/usr/share/icons/hicolor/$size/apps/peligames.png"
  done
  install -Dm644 "$project/native/app/assets/shell/peligames-icon.svg" \
    "$root/usr/share/icons/hicolor/scalable/apps/peligames.svg"
  install_licenses "$root/usr/lib/PeliGames/licenses"
}

install_licenses() {
  local destination=$1
  [[ -s "$project/licenses/generated/Rust-Dependencies.txt" ]] || {
    echo 'Avisos das dependências ausentes. Execute scripts/license-notices.sh.' >&2
    return 1
  }
  mkdir -p "$destination"
  cp -r "$project/licenses/." "$destination/"
  # Private review notes, ignored by Git.
  rm -f "$destination/AUDIT.md"
  install -m644 "$project/LICENSE" "$destination/PeliGames-GPL-3.0.txt"
  chmod -R u=rwX,go=rX "$destination"
}

# DEB and RPM: the executables live in /opt, with commands in /usr/bin.
install_system_tree() {
  local binaries=$1 root=$2 name
  for name in peligames pelinstall; do
    install -Dm755 "$binaries/$name" "$root/opt/PeliGames/$name"
    install -Dm755 "$packaging/linux/$name" "$root/usr/bin/$name"
  done
  install -Dm644 "$packaging/linux/pelinstall.desktop" "$root/usr/share/applications/pelinstall.desktop"
  install_shared_files "$root"
}

# Replaces a file atomically, even one that is running.
publish_file() {
  local source=$1 destination=$2 staged
  staged=$(mktemp "$(dirname "$destination")/.$(basename "$destination").XXXXXX")
  if ! { cp "$source" "$staged" && chmod "${3:-644}" "$staged" && mv -f "$staged" "$destination"; }; then
    rm -f "$staged"
    return 1
  fi
  echo "Pronto: $destination"
}
