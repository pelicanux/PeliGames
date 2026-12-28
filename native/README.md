# PeliGames launcher

The launcher is written in Rust with [GPUI](https://www.gpui.rs). The interface calls
the services directly; JSON is used for files, external APIs and the add-on protocol.

## Organization

- `app`: windows, screens, navigation, text input and presentation. Fonts, icons and
  artwork are in `app/assets`; interface texts are in `app/locales`.
- `desktop`: typed services the screens call, and startup of the user's profile.
- `core`: domain rules, storage layout, migrations, launch, installation, accounts and
  reports. No interface dependency. Option tables are in `core/config`.
- `scene`: WGPU rendering of the covers and theme effects.
- `launch-runtime`: PeliRun, the helper that starts games with their saved profile. It
  has its own lock file, is linked with musl and is embedded in the launcher by
  `core/launch_helper.rs`.
- `third_party/gpui`: the GPUI version in use, with its license.

`../tools/game-overlay` is the in-game overlay, with its own lock files. `core/game_overlay.rs`
builds and embeds it when the `game-overlay` feature is on; `app` turns it on, while add-on
services and the `core` tests leave it out. The first `check` therefore takes longer.

`../tools/storage_layout.rs` is the map of managed files, shared by the launcher and
PeliRun. Integrations with third-party mods are add-ons, kept in the
[pg-addons](https://github.com/pelicanux/pg-addons) repository and made with the kit in
[`../addons/_infra`](../addons/_infra/README.md). They have no code here: the launcher draws the screens their services describe.

The launcher uses the `~/.config/PeliGames` profile. Maintenance recovery and storage
checks run before GPUI starts its threads. Tests use temporary directories and the
`test-profile` feature, never the user's configuration.

## Development

Install the prerequisites listed in the [build guide](../docs/compilation.md) (in Portuguese).
From the repository root:

```sh
./scripts/experimento-gpui.sh check
./scripts/experimento-gpui.sh test
./scripts/experimento-gpui.sh ui-test
./scripts/experimento-gpui.sh build
./scripts/experimento-gpui.sh run
```

The script limits Cargo to eight tasks and keeps the build in `/tmp`. `run` opens an
existing build and does not compile. To build inside the `ubuntu-24-dev` container and
open the window on the desktop:

```sh
./scripts/preview-gpui.sh          # build, then open
./scripts/preview-gpui.sh watch    # rebuild and reopen when files in native/ change
./scripts/preview-gpui.sh build    # build only
./scripts/preview-gpui.sh run      # open an existing build
```

The container must already be running. `watch` keeps the open window when compilation
fails, and Ctrl+C closes only the window it started.

PeliRun is tested separately:

```sh
cargo test --manifest-path native/launch-runtime/Cargo.toml -- --test-threads=1
```

## Cover rendering

Covers are drawn on a background task with one request in flight, at a fixed 256x384
size. GPUI's image API takes CPU bytes, so `app/src/scene_bridge.rs` reads the WGPU
image back before displaying it. Replacing that adapter does not require changes to the
services or to the cover scene.
