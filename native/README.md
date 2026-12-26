# Native desktop workspace

The native desktop host uses GPUI and calls Rust services directly. It does not
link Tauri, Wry, WebKit, CEF or Slint. The existing desktop host remains available
in `src-tauri` during the transition.

## Organization

- `core`: shared domain models, storage layout, migrations, configuration, playtime
  and Steam discovery. The Tauri host imports these implementations too.
- `desktop`: typed native application services and desktop profile setup.
- `app`: GPUI navigation, screens, Unicode text input and native presentation.
- `scene`: independent WGPU perspective and diagonal reflection for cover artwork.

The native entry point uses the standard `~/.config/PeliGames` profile (via
`peligames_core::paths::launcher_root`), running pending maintenance recovery
and storage layout checks before GPUI spawns worker threads. Tests run against
isolated temporary directories and the `test-profile` feature so test runs
never touch user configuration.

## Development

From the repository root:

```sh
./scripts/experimento-gpui.sh check
./scripts/experimento-gpui.sh test
./scripts/experimento-gpui.sh build
./scripts/experimento-gpui.sh run
```

The script limits Cargo to eight tasks and puts build intermediates in `/tmp`.
`run` requires an existing build and does not compile. On Linux, install GPUI's
Wayland/X11 and graphics development dependencies in the build environment.
Do not ship the experimental development profile as a stable release.

## Interactive preview

```sh
./scripts/preview-gpui.sh          # build in ubuntu-24-dev, then open on desktop
./scripts/preview-gpui.sh watch    # rebuild/reopen when native source/assets change
./scripts/preview-gpui.sh build    # build only
./scripts/preview-gpui.sh run      # open an existing build
```

The development container must already be running. The watch command observes
`native/` every two seconds. It retains the existing window if compilation fails.
Ctrl+C closes only the window started by this script. It does not implement
in-process hot reload: source changes still compile and restart the native app.

## Current functionality

Library entries can be added, filtered, scanned in the isolated Steam home and
removed from the experimental index. Removal preserves game files. Interface
preferences persist in the experimental profile. The Hub reads the shared
catalog and the experimental add-on registry. Demonstration covers are optional
local assets; their absence does not prevent the application from opening.

Game execution, runner management, Matrix authentication/calls, Nexus OAuth,
monitoring editors, installer workflows and native add-on controls are not yet
connected. Their controls explicitly report that migration is pending. The
existing JavaScript add-on UI bundles cannot run in GPUI; their Rust services
and package contracts can be retained while native controls are implemented.

Internal service calls use Rust structures. JSON remains a persistence format,
external API format and independent add-on service protocol.

## Graphics boundary

Cover rendering happens on a background task, with one request in flight and
coalesced pointer updates. A fixed 256x384 offscreen image bounds transfer cost.
The published GPUI 0.2.2 image API uses CPU bytes, so the experimental adapter
reads the WGPU image back before GPUI displays it. It is not zero-copy and must
be profiled before production adoption. Replacing this adapter must not require
changing application services or the cover scene.

Hold-to-launch animations are intentionally deferred. The current checks cover
shader validation, storage behavior and Rust type correctness; they do not
substitute for interactive graphics and accessibility testing.
