# Compatibility

This page says what an add-on can count on when PeliGames changes, and what a change to the
kit has to respect.

## The numbers

| Number | Where it is | What it promises |
| --- | --- | --- |
| `schema_version` | `manifest.json` and `ui/index.native.json` | How these files are read. It is 1. |
| `host_api` | `manifest.json` and the first message | How PeliGames and the service talk: messages, start and stop. It is 1. |
| `host_version` | `manifest.json` | The versions of the contract the add-on accepts. The contract is now 0.5.5. |
| Version of the kit | `Cargo.toml` of the kit and the `addon-kit-v…` tag | The Rust code: names, functions and commands. It is 0.1.0. |

The contract is everything the two sides exchange: the manifest, the controls, the
messages and the information about the game. **Its version is not the version of
PeliGames.** PeliGames 0.6.0, for example, still offers contract 0.5.5, and an add-on that
asks for `>=0.6.0` does not install in it.

`peligames-addon new` writes the right value in `host_version`:

```json
"host_version": ">=0.5.5, <0.6.0"
```

The first number is the oldest contract that has everything the add-on uses. The second is
the next one that may break it.

## What can change

While the contract is 0.x:

| Change | Contract | Add-ons already published |
| --- | --- | --- |
| New control, new optional field, new target or capability | 0.5.5 → 0.5.6 | Keep working |
| New information inside `launch` | 0.5.5 → 0.5.6 | Keep working |
| Field, control or value removed or renamed | 0.5.x → 0.6.0 | Need a new version |
| Field that becomes required or changes type or meaning | 0.5.x → 0.6.0 | Need a new version |
| Limit that becomes smaller | 0.5.x → 0.6.0 | Need a new version |
| New information in the context, outside `launch` | 0.5.x → 0.6.0 | Need a new version |

The context is stricter because packages refuse information that their kit did not know.
It can grow without breaking them only when PeliGames sends the new part just to add-ons
that ask for it, as it does with `launch` and the `native-launch` capability.

An add-on that starts to use something new raises the first number of `host_version`. Older
versions of PeliGames then refuse the package instead of opening a screen they cannot
draw.

`host_api` and `schema_version` change only if the messages or the files stop being
readable by the other side. An add-on for another number does not install.

The look of the controls is not part of the contract. Colors, sizes and positions can
change in any version.

## How a change is announced

Every change to the contract or to the kit is written in the
[changelog of the kit](../sdk/CHANGELOG.md), with what an add-on has to do. An incompatible
one also says since when the old form is refused.

## Changing the contract

For those who work on the kit. The file
[`sdk/tests/contract.json`](../sdk/tests/contract.json) records the whole format, and a test
compares it with the code. When the test fails:

1. If the change was not intended, undo it.
2. See in the table above which number changes. `HOST_VERSION`, in the kit, and
   `ADDON_HOST_VERSION`, in the launcher, change together.
3. Document new controls in [Controls](controls.md); another test requires it.
4. Write the change in the changelog.
5. Record the new format:

```sh
cargo test --manifest-path addons/_infra/sdk/Cargo.toml --test contract -- --ignored
```

The test does not see limits, such as the largest text, or the meaning of a field. Those
depend on whoever makes the change.
