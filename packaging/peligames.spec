# Built by rpm.sh, which prepares the installed tree and defines launcher_version and launcher_tree.
%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none
%global _binary_payload w6.gzdio
%global _rpmformat 4

Name: peligames
Version: %{launcher_version}
Release: 1
Summary: Instalando jogos na base da humilhação
License: GPL-3.0-only
URL: https://github.com/pelicanux/PeliGames

# `peli-games` was the package name of the first releases.
Obsoletes: peli-games
Provides: peli-games

# rpmbuild finds the linked libraries. Library and file names are used below because package
# names differ between Fedora and openSUSE. These libraries are opened with dlopen: Vulkan draws
# the interface; the screen sharing library aborts the program when one of the others is missing.
Requires: libvulkan.so.1()(64bit)
Requires: libwayland-client.so.0()(64bit)
Requires: libdrm.so.2()(64bit)
Requires: libgbm.so.1()(64bit)
Requires: libva.so.2()(64bit)
Requires: libva-drm.so.2()(64bit)
Requires: libX11.so.6()(64bit)
Requires: libXext.so.6()(64bit)
Requires: libXfixes.so.3()(64bit)
Requires: libXrandr.so.2()(64bit)
Requires: libXdamage.so.1()(64bit)
Requires: libXcomposite.so.1()(64bit)
# Keyring, disks and HTTPS certificates.
Requires: /usr/bin/secret-tool
Requires: udisks2
Requires: ca-certificates
# Used by single features: administrator requests, file dialogs, links, UMU and audio capture.
Recommends: /usr/bin/pkexec
Recommends: xdg-desktop-portal
Recommends: xdg-utils
Recommends: python3
Recommends: /usr/bin/pactl

%description
PeliGames integra biblioteca, Proton, ferramentas Wine, Pelinstall e gerenciamento de mods.

%install
mkdir -p %{buildroot}
cp -a %{launcher_tree}/. %{buildroot}/

%files
%defattr(-,root,root,-)
/opt/PeliGames
/usr/bin/peligames
/usr/bin/pelinstall
/usr/lib/PeliGames
/usr/share/applications/PeliGames.desktop
/usr/share/applications/pelinstall.desktop
/usr/share/icons/hicolor/*/apps/peligames.*
