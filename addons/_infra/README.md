# Add-on package kit

The kit defines the package format, dependency resolution, version registry and
stdio protocol for independently distributed PeliGames integrations. It also
provides an offline validator and packager. Third-party mods and their licenses
remain separate from the PeliGames integration that manages them.

Services start on their first explicit request, after package verification and a
versioned handshake. Installed UI contributions appear in Settings → Add-ons;
their code loads only when opened. Reviewed packages are published in the official catalog.

## Source layout

Each integration has its own directory under `addons/<id>/`. Shared development
and host infrastructure lives under `addons/_infra/`:

- `sdk/`: Rust contracts, package tooling and service lifecycle.
- `shared/`: neutral libraries shared with the host.
- `template/`: starting point for a new integration.
- `config/`: reviewed catalog and manifest schema.
- `tools/`: release packaging.

Only actual integrations belong next to `_infra/`; infrastructure directories
are not installable add-ons.

## Create an integration

1. Copy `template/` to a new add-on directory.
2. Change the identifier, version, project URL, author and summary in `manifest.json`.
3. Implement the service using `sdk` with `default-features = false`. The example
   demonstrates initialization, a request, error handling and shutdown.
4. Describe the interface in the service, as explained in
   [Native interface](#native-interface). Build the service for each declared
   platform. Stage **only distributable output**
   in a separate payload directory, including its `LICENSE` and all required
   third-party notices. Do not include source caches, credentials or development files.
5. Validate the manifest and package the staged directory using the commands below.

The manifest uses `schema_version: 1` and `host_api: 1`. Its version is canonical
SemVer, without build metadata. Use readable lowercase IDs such as `my-addon`.
The `host_version` and dependency values are SemVer requirements. A package declares
its supported OS/architecture pairs and must contain each declared entrypoint.
Interface contributions declare a target, unique route and title. An optional
`descriptions` map supplies card descriptions by language tag (for example, `en`
and `pt-BR`). Keep these messages in the integration recipe; the host selects its
current language, then the base language, English or the original title. They require
the interface entrypoint `ui/index.native.json`.
[`manifest.schema.json`](config/manifest.schema.json) provides editor completion and
structural validation. The Rust SDK also validates SemVer compatibility, dependency
graphs and package paths; use its validator before submitting an integration.

`capabilities` declares integration needs for review. It **does not provide an OS
sandbox**. Do not pass authentication secrets to add-on interfaces or manifests.

## Develop outside the launcher

An add-on can live in its own source project, with its own UI, service, tests and
release versions. Copy the template into that project, then point the service's
`peligames-addon-kit` dependency at the SDK copy used by your development environment. These are build-time contracts, not imports
of launcher internals. Keep resources used by a service inside its own project;
do not reference files under the launcher's `native/` directory.

The distributable package contains the interface descriptor and service executable. The
host reads the manifest and connects them through the generic UI/service APIs.
The service owns feature-specific logic; it is not linked into the launcher just
to register a new integration. The UI uses the host's controls and theme so it
appears alongside the application's existing menus.

Installing or updating that package does not require rebuilding the launcher,
provided its declared host API and version requirements are supported. Closing
and disabling follow the lifecycle described below; removing a package removes
its integration files, separately from any mods previously installed in games.

## Validate and package

From the repository root, with Rust installed:

```sh
cargo run --manifest-path addons/_infra/sdk/Cargo.toml -- validate-manifest addons/_infra/template/manifest.json
cargo run --manifest-path addons/_infra/sdk/Cargo.toml -- validate-catalog addons/_infra/config/catalog.json
cargo run --manifest-path addons/_infra/sdk/Cargo.toml -- pack manifest.json /absolute/path/to/payload example-0.1.0-linux-x86_64.zip
```

`pack` packages existing output; it does not compile a service or interface. The
output ZIP must not already exist. The command prints the exact archive size and
SHA-256 digest for a reviewed catalog entry. To compile the example separately:

```sh
cargo build --release --manifest-path addons/_infra/template/service/Cargo.toml
```

Stage the resulting executable as `bin/example-service` and include the license
text. Keep build output outside the payload directory. Each platform needs its own archive, checksum and byte count. For a
service-only integration, set `entrypoints.ui` to null and clear `contributions`.

## Catalog and installation

`catalog.json` contains reviewed manifests and platform artifacts. Each artifact
declares `url`, `sha256` and `bytes`. Downloads are restricted to the official
PeliGames GitHub Releases repository. A checksum provided by an arbitrary download
source does not establish trust. Publishing an artifact requires review of its
contents, licenses, dependencies and capabilities before adding it to the catalog.

The host resolves compatibility and the complete dependency selection before any
download. It verifies the archive, checks every declared file and stages a new
version separately. The selected versions change together after preparation.
Previously installed versions remain available for explicit rollback. Different
bytes cannot silently replace an already installed version number.

The [OptiScaler integration](../optiscaler/README.md) owns its interface,
translations, installation, settings and downloads. The launcher discovers its
menus from package contributions and calls its independent service through the
generic protocol. It is available in the official catalog for Linux x86_64.

The [Mochizuki integration](../dlssnr-mochizuki/README.md) owns NR backend downloads,
model preparation, game installation and configuration. It uses the same generic
UI, service, translation and local-package contracts.

The shared storage map places integration packages under `addons/installed/<id>/<version>`
and the authoritative selection in `settings/addons.json` within the PeliGames
configuration directory. These paths are distinct from downloaded third-party
components, game files and user profiles. SDK callers supply explicit paths and
serialize registry operations; the native host performs that serialization.

Disabling/removing an integration does not uninstall mods from games. Removal of
an enabled version, a referenced version or a dependency still needed by an enabled
add-on is refused. Host consumers can pin versions for profiles/jobs. The manager
can restore an interrupted removal before committing a new operation. No service
is started by package installation itself.

## Service protocol

Use one JSON-RPC 2.0 object per line on stdin/stdout. Send diagnostics to stderr.
`peligames_addon_kit::service::serve` provides the bounded protocol loop,
handshake, response envelopes and shutdown handling for service implementations.
The maximum message length is 1 MiB. A service must initialize before handling
feature requests and terminate on `shutdown` or EOF. A service loader must verify the returned
`host_api`, `addon_id` and `addon_version` against the selected package.

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"host_api":1}}
```

```json
{"jsonrpc":"2.0","id":1,"result":{"host_api":1,"addon_id":"example-service","addon_version":"0.1.0"}}
```

An interface/service loader must verify the registered receipt and payload through
the SDK immediately before loading or executing an entrypoint. An `enabled` registry
flag means the package is selected for use; it does not mean a process is running.

## External links

The launcher only transports links; the add-on that registers a link scheme decides
what a link means. Services receive the launcher executable in the
`PELIGAMES_LAUNCHER` environment variable. Register the scheme with the desktop using
this command, where `example-service` is the add-on ID:

```text
<PELIGAMES_LAUNCHER> --addon-link example-service <link>
```

The launcher opens, or brings its open window forward, and starts the service
executable with the link as its only argument. That short-lived process must pass the
link to the running service, or keep it for the next start, and exit within 20
seconds. A non-zero exit code is reported to the user as a refused link.

## Host service lifecycle

Enable the SDK's `runtime` feature in the launcher. Service executables need only
the protocol/manifest API and should keep `default-features = false`.

The launcher calls every add-on through the same generic interface, without code
specific to one integration.

`initialize` and `shutdown` are reserved to the host. The first request validates
the selected package and its dependency closure, starts the executable directly
without a shell, and verifies its declared API/identity/version. Later requests
reuse that worker. Dependencies are verified without automatically starting their
services. Querying status or installing a package does not start any service.

Each integration has its own serialized request stream and bounded queue (eight
waiting requests by default). Startup/verification has a ten-second deadline;
requests have a fifteen-second deadline. Both request and response messages are
limited to 1 MiB. Cancelling a caller does not abandon a partially read response.
A valid service error is returned to the caller while keeping the session usable.
Malformed output, timeout, unexpected exit or a mismatched handshake stops that
worker. The host does not automatically restart a failed worker: explicitly stop
it before retrying. Other integrations keep their independent queues.

Close a service when its feature finishes using it. The launcher also stops
affected workers when their selected version/dependencies change, when disabled,
and on normal application exit. Graceful shutdown has a one-second deadline
(eight seconds for declared background services),
followed by forced termination and a bounded reap. Unix workers get their own
process group so descendants cannot keep the integration alive. Windows currently
terminates the direct child; equivalent descendant cleanup needs a Windows job
object implementation before enabling Windows packages with subprocesses.

SDK embedders must serialize submission with registry mutations. Submit under that
lock, release it before awaiting `Pending::wait`, and call `reconcile` after changing
selection. Disable and reconcile before removing package files. The launcher
implements this coordination. The runtime is created on demand; it is not started
by the application's welcome/library screens.

Workers receive a limited desktop environment, with arbitrary credential variables
and AppImage loader hooks omitted. This does not restrict their filesystem access
or create a sandbox. Stderr is drained with bounded buffers and discarded; it is
not automatically appended to launcher reports. Status exposes identity, version,
phase, PID and error category. Request parameters are not logged by the runtime.

## Test

### Native launch integrations

A reviewed recipe declaring `native-launch` must provide a service entrypoint.
PeliRun verifies the selected package and its dependency closure, then invokes
that service with `--peligames-launch <LaunchContext JSON> -- <original argv...>`.
The context contains the managed component directory, opaque integration
settings, monitoring/Gamescope flags and enabled core option identifiers.
PeliRun replaces the context's storage path with the one declared by the recipe.
Services must preserve literal arguments and use process replacement for the
game, without introducing a shell. Native launch does not start a stdio worker
or depend on the launcher remaining open. Disabled packages, removed packages and
versions whose files are gone bypass this entrypoint and the game opens normally;
modified or incompatible active packages fail verification.

The call goes outside every other wrapper, in direct launches and in PeliRun profiles.
Steam runs one of those profiles, so its launch options stay the same when the choice
changes:

```text
<pelirun> --addon <id> <launcher folder> <launcher version> <LaunchContext JSON> -- <original argv...>
```

With several integrations in the same game, each one starts the next, in alphabetical order
of identifier: the first is the outermost and the last receives the game's own command.
Do not assume that the program after `--` is the game.

A game whose settings select no integration keeps exactly the command it had. Launchers
installed as Flatpak start their games without the call, or, in the case of Steam, cannot
read the launcher folder and bypass it: refuse those games when `flatpak` is true.

#### Choosing whether a game uses the integration

The host saves the choice; the service only asks for it. Answer `native.action`, or
finish a job, with:

```json
{"launch": {"selection": {"enabled": true, "data": {"any": "settings"}}}}
```

`enabled` and `data` are both required. `data` is a JSON object owned by the service and
comes back unchanged except for `enabled`, which the host writes inside it to match the
choice. It is what the launch entrypoint later receives in `LaunchContext.settings`. To
turn the integration off, send `enabled: false` with the same `data`, so that its settings
are kept.

The host refuses the choice, keeps what was saved and shows the reason when:

- `enabled` is not a boolean or `data` is not an object;
- `data`, with `enabled` inside, exceeds 32 KiB, or the game already holds 16 integrations;
- the package is disabled or does not declare `native-launch`;
- the game is running, or is the base of another copy and cannot be changed;
- the launcher cannot control how that game opens.

A game that used an old wrapper script of the integration arrives with `selection` already
filled in: `data.legacy_profile` is the path of the script, whose `.json` neighbour holds the
old settings. The first choice replaces it.

Turning on a `frame-generation` package turns off every other one in the same
game without discarding its settings; other categories can be combined.

A `launch` answer with `line` instead of `selection` keeps its own meaning: it sets, or
with `null` removes, the environment the integration needs in the game's launch options,
and requires `game-files`.

#### What the interface receives

Packages that declare `native-launch` get a `launch` block in the
[context](sdk/src/native_ui/launch.rs) of the views and actions opened from a game. Pages
without a game, such as the preferences opened from the Add-on Hub, have no `launch`:

| Field | Content |
| --- | --- |
| `supported` | The launcher can save a choice for this game |
| `selection` | `enabled` and `data` last saved, or null |
| `directory` | Folder of the game's executable, for reading |
| `flatpak` | The game belongs to a launcher installed as Flatpak |
| `gamescope`, `monitoring` | Whether each one is on for this game |
| `options` | Identifiers of the launch options turned on |
| `competing` | Names of what turning this one on would turn off |
| `executable` | `bits` (32, 64 or null) and `windows` |
| `graphics_devices` | `name` and `pci_address` of each device |
| `steam_libraries` | Steam library folders |

Every integration also receives `running` in the context, and a new view is requested
when the game opens or closes. Packages without `game-files` receive no `directory` in
the context and open without one.

Unknown fields inside `launch` are ignored by the SDK, and packages that do not declare
the capability never receive the block.

Choices are saved in `addon_launch` with the game's settings. Legacy
top-level values can be read by identifier without linking their schema into
the host. Enabling, disabling, updating or removing a package that declares
`native-launch` refreshes exported launch profiles.

`jobs` supplies bounded operation tracking and `protocol::TransferProgress` for
services that download components. `files` supplies managed directory checks
and a Linux loaded-library removal guard. These are neutral facilities shared
by integrations; they do not implement any particular mod's behavior.

```sh
CARGO_BUILD_JOBS=8 CARGO_TARGET_DIR=/tmp/peligames-addon-tests cargo test --manifest-path addons/_infra/sdk/Cargo.toml
CARGO_BUILD_JOBS=8 CARGO_TARGET_DIR=/tmp/peligames-addon-tests cargo test --manifest-path addons/_infra/sdk/Cargo.toml --features runtime -- --test-threads=1
CARGO_BUILD_JOBS=8 CARGO_TARGET_DIR=/tmp/peligames-addon-tests cargo test --manifest-path addons/_infra/template/service/Cargo.toml
```

Tests use temporary fixture profiles and never discover the user's configuration.

## Store categories and catalog updates

Use `category` (`mods`, `frame-generation` or `captures`) to place an integration
in the store. Independent backends can share a readable `group`, such as `dlssnr`.
Declare `game-mods`, `game-frame-generation`, `game-captures` or `game-overview`
contributions for the game interface. A game tab is available when at least one
enabled integration contributes to it. Performance and the core game settings
remain part of the launcher.

The store refreshes its reviewed catalog from this repository's official
`addons/_infra/config/catalog.json`. Publishing a compatible integration and its
catalog entry does not require a new launcher release. Each artifact must still
come from the configured official release origin and match its declared size and
SHA-256. The host validates and atomically caches the catalog; an offline request
preserves the last valid cache. A damaged cache falls back to the bundled catalog
and leaves installed packages manageable.

## Native interface

The launcher draws add-on screens itself. Declare `ui/index.native.json`, containing
`{"schema_version":1}`, as the `ui` entrypoint and answer two service methods:

- `native.view` receives the context (language and selected game) and returns the
  title, categories and controls to draw.
- `native.action` receives the same context plus the control used and its new value,
  performs the operation and returns the updated view.

The data types live in `peligames_addon_kit::native_ui`
([contract](sdk/src/native_ui/mod.rs), [controls](sdk/src/native_ui/controls.rs)).
The result of `native.action` can also ask the launcher to open something:

| Result | What the launcher does |
|---|---|
| `{"open_url": "https://…"}` | Opens the page in the browser. Other schemes are ignored. |
| `{"open_file": "/absolute/path/video.mkv"}` | Opens an existing local file with the desktop's default program. Only media, plain text and PDF files are accepted; links are resolved first, and programs, scripts and desktop entries are refused. When no program opens the file, the launcher shows a notice. |

Images in a view are `https` addresses or embedded `data:image/png;base64,` and
`data:image/jpeg;base64,` data of up to 512 KiB each.

For `game-mods`, `game-monitoring` and `game-captures`, `context.directory` is the
game's root folder, or the executable's folder when the root is unknown. It can be
absent, and a missing executable does not block the panel. Other game targets
receive the executable's folder. Declare the `game-files` capability to receive a folder.

Texts come from the add-on's own catalogs, such as `ui/locales/en.json` and
`ui/locales/pt-BR.json`. The [ANR integration](../anr/service/src/native.rs) is a complete example.
Build the `.pg` packages of the integrations in this repository with
`bun addons/_infra/tools/package-release.ts TARGET_DIR OUTPUT_DIR RELEASE_TAG`.

## Install a local experiment

Open the add-on store in the left sidebar and choose **Import local add-on**.
Select the package produced by `pack`, review its name, version and author, then
choose **Import and enable**. No GitHub repository, release or catalog entry is
required. A mod's upstream ZIP is not an add-on package: stage the integration's
service and interface descriptor and package its manifest with the SDK first.

Local packages are marked **Local · experimental**. They use the same compatibility,
file-inventory, checksum and extraction checks as catalog packages. Reviewing a
file does not execute its service; installation also checks that the ZIP has not
changed since selection. Enable, disable, rollback and removal use the same store.
Dependencies must already be installed in compatible versions. Increment the
manifest version when changing an experiment: an installed version cannot be
replaced with different contents. Local import does not upload the ZIP anywhere.

The MAKO integration is maintained in [`../mako/`](../mako/README.md). Its runtime,
profiles and tuning logic are owned by that package; the launcher provides only
shared activation, file selection, translations and verified launch dispatch.


## Background services

Declare `background-service` for integrations that must keep an explicit user
operation running after their panel closes, such as recording or replay. Workers
remain lazy: installing the package does not start them. Closing the last view
releases its UI resources while retaining the worker. Disabling, removing or
changing the selected package, and exiting PeliGames, stop the worker. It has up
to eight seconds to finalize its own child processes before forced cleanup.
Do not rely on a view's timers to manage a recording's lifetime.

## Publish a release

Build each service with `--features native-ui`, and the SDK packager, in a compatible
Linux environment, using a shared Cargo target directory. Remap build paths so binaries contain no personal
source paths. Generate third-party Rust notices before staging a release. Then run:

```sh
bun addons/_infra/tools/package-release.ts TARGET_DIR OUTPUT_DIR addons-v0.1.0
```

The tool stages only compiled services, interface descriptors and license
notices. It packages Linux x86_64 artifacts and validates the generated catalog.
Test each service handshake and inspect every archive before publishing. Upload
the packages to the matching GitHub release first; publish its catalog only after the
assets are downloadable and their byte counts and SHA-256 digests match.
