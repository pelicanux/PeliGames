# Changelog of the add-on kit

What changes for people who write add-ons. See the
[compatibility rules](../docs/compatibility.md).

## Unreleased

Contract 0.5.5, without changes: add-ons that use what is below work in the same versions of
PeliGames.

- `managed` has the card of a [downloaded component](../docs/components.md): its state, the
  installed and the newest version, and the buttons to download, update, check, repair and
  remove it.
- `managed::Particular` describes components with incomplete files, with a version set by the
  add-on, in use or locked. `Activity::start` runs an operation of the card as a task that can
  be stopped, and `managed::Origin` with `Shelf` tests downloads without a network.
- An action can answer `{"job": 1, "refresh": true}` for the screen to show at once that a
  [long task](../docs/protocol.md#long-tasks) started. Older versions of PeliGames ignore
  `refresh`.
- PeliGames draws the progress of a long task in the button that started it, with the speed.
  Add-ons do not need to change.
- `jobs::Jobs::start_stoppable` makes tasks that the person can
  [stop](../docs/protocol.md#stopping-a-task): `job.inspect` answers with `cancel` while it is
  possible. Older versions of PeliGames ignore it.
- `native.covers` puts a [button on the covers](../docs/protocol.md#a-button-on-the-covers) of
  the library to start a game with the add-on. Older versions of PeliGames never call it.

## 0.1.0

Contract 0.5.5. First version meant for use outside the PeliGames repository.

- `peligames-addon new`, `build` and `check` create, package and check an add-on. They need
  the `tool` feature.
- The template is a complete add-on: a translated screen, a control, saved settings and
  tests.
- A package can have `store.json`, its page in the Hub, with texts, links and an icon of
  PeliGames. `build` includes it and `check` verifies it.
- `manifest::HOST_VERSION` has the version of the contract.
- `ServiceHost::with_visible_diagnostics` shows what a service writes to stderr.
- The message about an invalid or repeated `id` says which one it is.
