# Changelog of the add-on kit

What changes for people who write add-ons. See the
[compatibility rules](../docs/compatibility.md).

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
