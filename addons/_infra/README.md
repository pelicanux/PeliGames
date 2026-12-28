# PeliGames add-ons

An add-on gives PeliGames a new feature without changing PeliGames. It is a program that
describes its screens; PeliGames draws them with its own look and starts the add-on when
someone opens them.

## Create an add-on

Start with the tutorial. In a few commands you create an add-on, change it and open it in
PeliGames:

- [Your first add-on](docs/tutorial.md)
- [Seu primeiro add-on](docs/tutorial.pt-BR.md) (português)

After that, look up what you need:

| Page | What it answers |
| --- | --- |
| [Controls](docs/controls.md) | What can a screen show? |
| [Manifest and protocol](docs/protocol.md) | How do I open a screen inside a game, run long tasks or keep files? |
| [Downloaded components](docs/components.md) | How do I show what my add-on downloads, and its updates? |
| [Opening games through an add-on](docs/launch.md) | How does my add-on take part in the start of a game? |
| [Distributing an add-on](docs/publishing.md) | How do other people use it? |
| [Compatibility](docs/compatibility.md) | Will it keep working when PeliGames changes? |
| [Changelog of the kit](sdk/CHANGELOG.md) | What is new for add-ons? |

An add-on runs as a normal program, with the permissions of the person who uses it.
PeliGames does not isolate it from the system. Import only add-ons you trust, and tell the
people who use yours what it does.

## The kit

The kit is the Rust library `peligames-addon-kit` and the `peligames-addon` command, both in
`sdk/`. It does not depend on the code of PeliGames. The template that `peligames-addon new`
uses is in `template/`; an add-on made from it can live in its own repository, with its own
versions. Mods from other people and their licenses stay separate from the add-on that
manages them.

## Validate and package

`peligames-addon build` compiles, packages and checks a project. These commands do one part
at a time, for add-ons with their own build:

```sh
peligames-addon validate-manifest manifest.json
peligames-addon pack manifest.json PAYLOAD_DIRECTORY OUTPUT.pg
peligames-addon check OUTPUT.pg
```

[Distributing an add-on](docs/publishing.md#what-goes-in-a-package) says what the payload
directory has. Inside this repository, replace `peligames-addon` with:

```sh
cargo run --manifest-path addons/_infra/sdk/Cargo.toml --features tool --
```

## Native launch integrations

Add-ons that take part in the start of a game declare `native-launch`. See
[Opening games through an add-on](docs/launch.md).

## In this repository

Each add-on made together with PeliGames has its own folder in `addons/<id>/`. What they
share is in `addons/_infra/`, which is not an add-on:

- `sdk/`: the kit.
- `template/`: the project that `peligames-addon new` creates.
- `docs/`: these pages.
- `shared/`: libraries that add-ons and the launcher use, without features of any mod.
- `config/`: the official catalog and the schema of the manifest.

[ANR](https://github.com/pelicanux/pg-addons/blob/main/addons/anr/service/src/native.rs), [OptiScaler](https://github.com/pelicanux/pg-addons/blob/main/addons/optiscaler/README.md) and
[DLSSNR Mochizuki](https://github.com/pelicanux/pg-addons/blob/main/addons/dlssnr-mochizuki/README.md) are complete examples, with downloads,
installation in games and settings.

To create an add-on with the kit of this folder instead of the published one, give its path:

```sh
peligames-addon new my-addon --kit PELIGAMES_FOLDER/addons/_infra/sdk
```

To test the kit and the template:

```sh
cargo test --manifest-path addons/_infra/sdk/Cargo.toml
cargo test --manifest-path addons/_infra/sdk/Cargo.toml --features tool,fixture -- --test-threads=1
cargo test --manifest-path addons/_infra/template/Cargo.toml
```

The tests use temporary folders and never your PeliGames settings. One of them follows the
[tutorial](docs/tutorial.md) from the first command to the last, and others keep
[Controls](docs/controls.md) and the [format](docs/compatibility.md#changing-the-contract)
up to date. They work without a network once the libraries are downloaded.
