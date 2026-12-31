<p align="center">
  <img src="public/images/readme-header.svg" alt="PeliGames" width="900" />
</p>

<p align="center"><a href="README.md">Português</a> · <strong>English</strong></p>

<p align="center">
  <a href="https://discord.gg/78XSB9bHst"><img src="https://img.shields.io/discord/1088170837921779812?logo=discord&amp;style=for-the-badge&amp;color=5865F2&amp;label=Discord" alt="People online on Discord" /></a>
  <a href="https://matrix.to/#/%23pelicanux%3Amatrix.org"><img src="https://img.shields.io/matrix/pelicanux%3Amatrix.org?fetchMode=summary&amp;logo=matrix&amp;style=for-the-badge&amp;color=0DBD8B&amp;label=Matrix" alt="Members on Matrix" /></a>
</p>

A game launcher for Linux. It brings your library together, installs Windows games and programs with Proton, and applies mods and enhancements in a few clicks, without a terminal.

<p align="center">
  <img src="native/app/assets/welcome/library.jpg" alt="PeliGames library, with recent games at the top and every game shown by its cover" width="1200" />
</p>

> **Version 0.6:** native interface, written in Rust. Download it from [Releases](https://github.com/pelicanux/PeliGames/releases) and see [what changed](docs/releases/0.6.2.md) (in Portuguese). Gameplay capture is not available in it yet.

## What it does

- **One library:** shows games from Steam, Epic Games for Linux, Heroic, Lutris, Bottles and Faugus, plus the ones you install with PeliGames.
- **Windows games and programs:** pick the installer (`.exe` or `.msi`) and follow the steps. PeliGames suggests the name and the cover, downloads Proton if it is missing and finds the executable of the game.
- **Windows launchers:** installs the EA app, Battle.net, Ubisoft Connect and Epic Games, and the games installed by them join the library by themselves, ready for mods.
- **Settings for each game:** Proton, variables, Wine libraries, performance, and copies of the same game with separate settings.
- **Mods and enhancements:** installed as [add-ons](#add-ons), only the ones you want. Games with mods turned on get a button on the cover to start with them.
- **Full screen:** a large interface for the couch, used with a keyboard or a controller. PeliGames can be added to Steam and open straight in it.
- **PeliSocial:** posts with pictures, GIFs and videos, comments, friends, conversations and temporary voice rooms between members, with your Matrix account.
- **Drives:** automatic mounting of hard drives and SSDs.
- **Community:** Discord and Matrix chat, with voice channels and screen sharing, inside the launcher.
- **Themes:** colors and backgrounds that change the look of the launcher, such as Pixel Valley, Cartridge and 16 Bits.

## Full screen and controller

Press **F11** or use the button in the title bar. The **PeliGames** name at the top opens the menu, with the Add-on Hub, Settings and the other screens.

| Action | Keyboard | Controller |
|---|---|---|
| Move | Arrows | Directional pad or left stick |
| Choose | Enter | A |
| Back | Esc | B |
| Favorite | F | Y |
| Menu | F10 | Start |
| Back to the window | F11 | In the options |

In the regular screens of the launcher, the left stick moves a pointer, **A** clicks and the right stick scrolls. The options turn the sounds on or off and choose whether buttons are shown in the Xbox or PlayStation style. In full screen, an on-screen keyboard lets you type with the controller.

## Add-ons

Add-ons are installed from the **Add-on Hub**, in the side menu. Each one has a **Manage** screen, which downloads and updates what it uses, and appears in the details of the games it can be used with. Their code and packages are in the [pg-addons](https://github.com/pelicanux/pg-addons) repository.

| Add-on | What it is for |
|---|---|
| **Nexus Mods** | Install and organize mods from Nexus Mods |
| **DLSSNR · Mochizuki** | Neural Rendering on AMD RX 9000 cards |
| **OptiScaler** | Replace the upscaling of a game with one that suits your card |
| **Apex Neural Rendering (ANR)** | Neural frame generation |
| **AFMF** and **MAKO** | Frame generation |
| **MangoHud** | FPS and performance on the screen of the game |
| **GPU Screen Recorder** | Record the screen and your games |

> **Online games:** anti-cheat systems may take mods, frame generation and overlays for cheating, which can get an account banned. Using them in online games is at your own risk.

Nexus Mods support covers **239 games**. See the [full list and the state of each one](https://github.com/pelicanux/pg-addons/blob/main/docs/supported-games.md).

## Installation

Download the AppImage, RPM or DEB from [Releases](https://github.com/pelicanux/PeliGames/releases). glibc 2.39 or newer is needed: Ubuntu 24.04, Linux Mint 22, Debian 13, Fedora 40 and later, openSUSE Tumbleweed, Arch, CachyOS, Nobara and Bazzite.

- **AppImage:** make it executable and open it. It works as it is; if you prefer, choose **Install now** when PeliGames asks, to get the menu shortcut and the `peligames` command, without a password.
- **RPM and DEB:** install PeliGames and Pelinstall in `/opt/PeliGames`. PeliGames is in the applications menu and Pelinstall in "Open with", for `.exe` and `.msi` files.

To open a Windows installer from a terminal, use `peligames --install /path/to/program.exe`.

### Where your data is

Settings, components, mods and records are in `~/.config/PeliGames`. Games and prefixes stay in the folders you choose.

The maintenance page of the settings uninstalls the AppImage, keeping games, accounts and settings, and can also reset PeliGames, letting you choose what to keep.

## If something does not work

Use **Report error**, in the details of the game. PeliGames gathers the settings and the logs, shows you the text to review and only sends it after you confirm.

## Guides

These guides are in Portuguese.

- [Game copies](docs/game-copies.md)
- [In-game overlay](docs/in-game-overlay.md)
- [Launch options and PeliRun](docs/steam-launch-runtime.md)
- [Matrix chat](docs/matrix-community.md)

## Building from source

Builds are made on Ubuntu 24.04 or newer, on the system or in a container. After installing the [requirements](docs/compilation.md):

```sh
git clone https://github.com/pelicanux/PeliGames.git
cd PeliGames
scripts/build-release.sh none                # only the executables
scripts/build-release.sh deb,rpm,appimage    # the packages too
```

The result is in `Release/`. The [build guide](docs/compilation.md) explains each step.

To contribute, see the [organization of the code](native/README.md), the [kit for making add-ons](addons/_infra/README.md) and the [translation guide](docs/translations.md).

## Credits and license

PeliGames is developed by Pelicano and distributed under the [GNU GPL 3.0](LICENSE). Distributed derivative versions must provide the corresponding source code under the same license.

Third-party components keep their own licenses. The [full credits and notices](licenses/README.md) ship with the program and can be read in the **About** window.

## Special thanks

Thanks to the developers and communities of the projects that make gaming on Linux possible and support the tools PeliGames uses:

- [GE-Proton — GloriousEggroll](https://github.com/GloriousEggroll/proton-ge-custom)
- [Proton CachyOS — CachyOS team](https://github.com/CachyOS/proton-cachyos)
- [UMU Launcher — Open Wine Components](https://github.com/Open-Wine-Components/umu-launcher)
- [Wine](https://www.winehq.org/) and [Proton — Valve and contributors](https://github.com/ValveSoftware/Proton)
- [DXVK](https://github.com/doitsujin/dxvk)
- [VKD3D-Proton](https://github.com/HansKristian-Work/vkd3d-proton)
- [Winetricks](https://github.com/Winetricks/winetricks)
