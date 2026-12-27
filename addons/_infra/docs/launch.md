# Opening games through an add-on

An add-on that declares the `native-launch` capability can take part in the start of a game,
for example to turn on a layer or run it inside another program. The person chooses this for
each game, on the screen of the add-on. It needs a `service` entrypoint.

## Choosing whether a game uses the add-on

PeliGames saves the choice; the service only asks for it. Answer `native.action`, or finish a
[long task](protocol.md#long-tasks), with:

```json
{"launch": {"selection": {"enabled": true, "data": {"any": "settings"}}}}
```

`enabled` and `data` are both required. `data` is a JSON object that belongs to the add-on.
It comes back unchanged except for `enabled`, which PeliGames writes inside it to match the
choice, and it is what the program receives when the game opens. To stop using the add-on,
send `enabled: false` with the same `data`, so that its settings are kept.

PeliGames refuses the choice, keeps what was saved and shows the reason when:

- `enabled` is not a boolean or `data` is not an object;
- `data`, with `enabled` inside, is larger than 32 KiB, or the game already has 16 add-ons;
- the add-on is turned off or does not declare `native-launch`;
- the game is running, or is the base of another copy and cannot be changed;
- PeliGames cannot control how that game opens.

Turning on an add-on of the `frame-generation` category turns off the others of that category
in the same game, without losing their settings. Other categories can be combined.

A game that used an old wrapper script of the add-on arrives with `selection` already filled
in: `data.legacy_profile` is the path of the script, and the `.json` next to it has the old
settings. The first choice replaces it.

A `launch` answer can have `line` instead of `selection`: it sets, or with `null` removes, the
environment that the add-on needs in the launch options of the game. This requires
`game-files`.

## What the screen receives

The [context](protocol.md#the-context) of a game screen has a `launch` block. The screen in
`settings` does not:

| Field | Content |
| --- | --- |
| `supported` | PeliGames can save a choice for this game |
| `selection` | `enabled` and `data` last saved, or null |
| `directory` | Folder of the game's program, to read |
| `flatpak` | The game belongs to a launcher installed as Flatpak |
| `gamescope`, `monitoring` | Whether each one is on for this game |
| `options` | Identifiers of the launch options that are on |
| `competing` | Names of what turning this one on would turn off |
| `executable` | `bits` (32, 64 or null) and `windows` |
| `graphics_devices` | `name` and `pci_address` of each device |
| `steam_libraries` | Folders of the Steam libraries |

The kit ignores fields it does not know inside `launch`. Without `game-files`, the context has
no `directory`, and the screen opens without it.

## When the game opens

PeliRun, the part of PeliGames that starts games, checks the files of the add-on and of its
dependencies and runs the service like this:

```text
<service> --peligames-launch <LaunchContext JSON> -- <original command…>
```

`LaunchContext` has `component_directory`, `settings` (the `data` of the choice),
`gamescope`, `monitoring` and `options`. In Rust, it is `protocol::LaunchContext`. The service
prepares what it needs and **replaces itself** with the command after `--`, keeping every
argument as it came and without a shell. There are no messages in this mode, and PeliGames may
already be closed.

With several add-ons in a game, each one starts the next, in alphabetical order of identifier:
the first is the outermost, and the last receives the command of the game. Do not assume that
the program after `--` is the game.

This happens outside every other wrapper, both in direct launches and in PeliRun profiles.
Steam runs one of those profiles, so its launch options stay the same when the choice changes:

```text
<pelirun> --addon <id> <launcher folder> <launcher version> <LaunchContext JSON> -- <original command…>
```

- A game without a chosen add-on keeps exactly the command it had.
- If the add-on is turned off, was removed or lost its files, the game opens without it. If
  its files were changed or it is not compatible, the game does not open.
- Launchers installed as Flatpak start games without the add-on, and the Flatpak Steam cannot
  read the folder of PeliGames and skips it. Refuse those games when `flatpak` is true.

The choices are saved with the settings of each game, in `addon_launch`. Turning on, turning
off, updating or removing an add-on with `native-launch` updates the launch profiles.
