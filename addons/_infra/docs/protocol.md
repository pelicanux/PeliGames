# Manifest and protocol

How PeliGames finds an add-on, talks to it and shows its screens. The template made by
`peligames-addon new` already follows this page; see the [tutorial](tutorial.md) first.

## The manifest

`manifest.json` describes the add-on:

| Field | Content |
| --- | --- |
| `schema_version`, `host_api` | 1 and 1. See [Compatibility](compatibility.md) |
| `id` | Identifier: lowercase letters, digits and single hyphens. It never changes |
| `version` | Version of the add-on, such as `1.2.0`, without build metadata |
| `name`, `summary`, `author`, `license` | What people see. `license` is an SPDX expression |
| `repository` | Address of the project, with `https://` |
| `host_version` | Versions of the contract it accepts. See [Compatibility](compatibility.md) |
| `platforms` | `linux-x86_64` or `linux-aarch64` |
| `entrypoints` | `service`, the program, and `ui`, the file `ui/index.native.json` |
| `contributions` | Where its screens appear |
| `dependencies` | Other add-ons it needs, with the accepted versions. Usually empty |
| `capabilities` | What it needs to do |
| `category` | Optional. `mods`, `frame-generation` or `captures`, its place in the Hub |
| `group` | Optional. A name shared by add-ons that are alternatives to each other |
| `component_directory` | Optional. Another folder for its files, starting with `components/` |

[`manifest.schema.json`](../config/manifest.schema.json) gives completion and checks in
editors that support JSON Schema. `peligames-addon validate-manifest` checks the rest.

An add-on without screens has `ui` as `null` and no `contributions`.

The page of the add-on in the Hub is another file, `store.json`. See
[The page in the Hub](publishing.md#the-page-in-the-hub).

### Where the screens appear

Each item of `contributions` has a `target`, a `route`, which is a name without repetition,
and a `title`:

| `target` | Where |
| --- | --- |
| `settings` | **Configure**, in the page of the add-on in the Hub |
| `game-mods`, `game-frame-generation`, `game-captures`, `game-monitoring` | A tab in the page of each game |
| `game-overview` | Reserved for add-ons made together with PeliGames. Answer with one `text` control while the add-on is in the game; its category `enabled` tells whether it is turned on. A frame generator that works in the files of the game also sends a `switch`, checked while it is on: the launcher uses it to turn the add-on off when the person chooses another generator |

An add-on can have one screen in `settings` and one in the games; of several for games,
PeliGames opens the first. `descriptions` is optional and has the text of the card in the
game page for each language, such as `{"en": "…", "pt-BR": "…"}`; without the language of
the person, PeliGames uses the base language, English or the title. `reset_category` is
also optional: it is the category of the game screen that has the buttons that undo what
the add-on did.

### Capabilities

| Capability | When |
| --- | --- |
| `game-files` | Reads or changes files of the game |
| `component-downloads` | Downloads files |
| `launch-profiles` | Keeps profiles used when games start |
| `native-launch` | [Takes part in the start of games](launch.md) |
| `background-service` | [Keeps working](#working-in-the-background) after its screen closes |

They tell people and PeliGames what the add-on does. They **do not isolate it**: a service
can do whatever the person who runs it can. Never ask for passwords or keys in a screen or
put them in the manifest.

## The screens

The `ui` entrypoint is a file with only `{"schema_version":1}`. The content comes from the
service, which answers two methods:

- `native.view` receives the context and returns the [screen](controls.md#the-screen).
- `native.action` receives the context and the control that was used, and does what it asks.
  PeliGames then calls `native.view` again. If the action answers with an error, PeliGames
  shows its message and keeps the screen as it was.

The parameters have the folder of the add-on and the request:

```json
{
  "host": {"component_directory": "/home/…/components/addons/my-addon"},
  "request": {
    "context": {"language": "en", "directory": null, "native_game": false},
    "action": {"id": "style", "value": "formal"}
  }
}
```

`component_directory` is where the add-on keeps what it saves and downloads. It may not
exist yet. In Rust, these are `protocol::ServiceCall` and `native_ui::Request`.

### The context

| Field | Content |
| --- | --- |
| `language` | Language of PeliGames, such as `en` or `pt-BR` |
| `directory` | Folder of the game, for add-ons with `game-files`. It can be missing |
| `native_game` | The game is for Linux |
| `running` | The game is open. A new screen is requested when it opens or closes |
| `game_id`, `game_name` | The game. `game_id` is the one to use as a key |
| `launcher`, `app_id` | Where the game comes from and its number there |
| `prefix`, `proton` | Folders of the Wine prefix and of the chosen Proton |
| `executable` | The program of the game |
| `launch` | [How the game opens](launch.md#what-the-screen-receives), for add-ons with `native-launch` |
| `overview`, `optiscaler_recommended`, `menu_shortcuts`, `graphics_devices` | Used by add-ons made together with PeliGames |

In `settings` there is no game: `game_id` is null, and that is how the service knows which
screen was requested.

For `game-mods`, `game-monitoring` and `game-captures`, `directory` is the main folder of the
game, or the one of the executable when the main folder is unknown. For
`game-frame-generation` it is the folder of the executable.

### What an action can answer

Usually `null`. These answers ask PeliGames for something:

| Answer | What PeliGames does |
| --- | --- |
| `{"open_url": "https://…"}` | Opens the page in the browser. Other addresses are ignored |
| `{"open_file": "/absolute/path/video.mkv"}` | Opens the file with the default program. Only media, plain text and PDF; links are followed first, and programs, scripts and desktop entries are refused |
| `{"job": 1}` | Follows a [long task](#long-tasks) |
| `{"job": 1, "refresh": true}` | The same, and asks for the screen again as soon as the task starts, so that it can say what is happening. Older versions of PeliGames only follow the task |
| `{"launch": …}` | Changes [how the game opens](launch.md#choosing-whether-a-game-uses-the-add-on) |

### A button on the covers

An add-on for `game-mods` that also declares `background-service` can put a button on the
covers of the library, to start a game its own way. PeliGames calls `native.covers` when the
library opens or changes, and every few seconds while a game started this way is open:

```json
{"host": {"component_directory": "…"}, "request": {"language": "en", "games": [{"id": "game-1", "directory": "/games/one"}]}}
```

Answer with the games that have the button now:

```json
{"actions": [{"game": "game-1", "action": "mods.play", "label": "With mods", "running": false}]}
```

Pressing it sends `native.action` with that `action` and the context of the game, which can
answer with a [long task](#long-tasks) or an error to show. While the game is open, answer
with `running` true and the action that closes it. `label` has up to 40 characters.

Answer from what is already known, without waiting for other work: the library does not wait
for it, and a service that takes too long is closed. An error means that there is no button.
In Rust, these are `native_ui::CoversRequest` and `native_ui::Covers`. Older versions of
PeliGames never call it.

### Long tasks

An answer has 15 seconds, and while it does not come the screen waits. For downloads and
other long work, start a task, answer with its number and tell its progress when PeliGames
calls `job.inspect` with `{"id": 1}`:

```json
{"id": 1, "done": false, "progress": {"phase": "downloading", "downloaded": 3, "total": 10}, "result": null, "error": null}
```

PeliGames draws the progress in the button that started the task: the percentage and the speed
take the place of its label, and a line goes around it until it closes. Without a `total`, the
button has the name of the phase and a piece of the line goes around. When that button is not in
the page, the progress is at the end of it. `downloaded` and `total` are in bytes, and `total`
can be null. `phase` is a short text in the language of the person. `checking`, `connecting`,
`downloading`, `verifying`, `extracting` and `installing` are translated by PeliGames, but older
versions show them as they are.

When `done` is true, `error` has the message to show or `result` has
the answer of the action, which can be any of the ones above. In Rust, the `jobs` feature of
the kit has `jobs::Jobs`, which does this for one task at a time, and
`protocol::TransferProgress`. For something that is downloaded and kept, see
[Downloaded components](components.md).

#### Stopping a task

While the task can be stopped, add to the answer of `job.inspect` the `id` of the action that
stops it:

```json
{"id": 1, "done": false, "progress": {"phase": "downloading", "downloaded": 3, "total": 10}, "cancel": "tool.cancel"}
```

Under the mouse, or with the focus of the keyboard, the button of the task then says **Cancel**.
Pressing it sends `native.action` with that `id`, while the task runs. Stop the work, leave what
was there before, and end the task without an error: the screen says what happened.

Leave `cancel` out when the task cannot be stopped, and in the parts that cannot be interrupted,
such as replacing files. The button then only shows the progress. Older versions of PeliGames
ignore `cancel` and never send the action.

In Rust, `Jobs::start_stoppable` gives the task a `Stop`. Only what is inside `during` can be
stopped:

```rust
let job = jobs.start_stoppable(&runtime, "tool.cancel", |progress, stop| async move {
    let Some(file) = stop.during(download(progress)).await else {
        return Ok(Value::Null); // Nothing was written.
    };
    replace(file?)?;
    Ok(Value::Null)
})?;
```

Answer the action `tool.cancel` with `jobs.stop()`.

### Texts

The texts come from the add-on, already in the language of the context. The template keeps
them in `ui/locales/`, compiled into the service.

## Messages

`service::serve` takes care of this section. It matters if you write a service in another
language.

PeliGames starts the program and exchanges JSON-RPC 2.0 messages with it, one JSON object in
each line, up to 1 MiB. Requests arrive on stdin and answers go to stdout. **Nothing else can
be written to stdout.** Use stderr for your own messages: PeliGames discards them, and
`peligames-addon check` shows them.

The first message is `initialize`, and the answer has the identifier and the version of the
manifest:

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"host_api":1}}
```

```json
{"jsonrpc":"2.0","id":1,"result":{"host_api":1,"addon_id":"my-addon","addon_version":"0.1.0"}}
```

An error is `{"jsonrpc":"2.0","id":2,"error":{"code":-32000,"message":"…"}}`, and the message
is shown to the person. Use the code `-32601` for a method you do not know. The service ends
when it receives `shutdown` or when stdin closes.

## When the service runs

- Installing or listing an add-on does not start it. It starts in the first request, after
  PeliGames checks that its files are the ones that were installed.
- The program is started directly, without a shell, with a small part of the environment of
  the desktop. Variables with credentials and those of the AppImage are left out.
- The same process answers the following requests, one at a time and in order. Up to eight
  can wait.
- It has 10 seconds to start and 15 for each answer.
- After an invalid message, a delay or an unexpected end, the service is stopped. It starts
  again after the add-on is turned off and on, or PeliGames is reopened. An error in the
  answer does not stop it.
- It is stopped when the add-on is turned off, removed or changed to another version, and when
  PeliGames closes. It may also be stopped when no screen is using it, so save what matters
  right away. It has one second to finish, and then it and the programs it started are ended.

### Working in the background

Declare `background-service` for something the person asked for that goes on after the screen
closes, such as a recording. The service then keeps running until the add-on is turned off,
removed or changed, or PeliGames closes, and has eight seconds to finish. Each answer has 30
seconds. It still starts only in the first request. Do not use `refresh_ms` to control the
work: it stops with the screen.

## Links from other programs

An add-on can receive links with a scheme of its own, such as the return of a login in the
browser. The variable `PELIGAMES_LAUNCHER` has the program of PeliGames. Register the scheme in
the desktop with this command:

```text
<PELIGAMES_LAUNCHER> --addon-link my-addon <link>
```

PeliGames opens, or comes to the front, and starts the service with the link as its only
argument. This second process gives the link to the one that is running, or keeps it for the
next time, and ends within 20 seconds. If it ends with an error, PeliGames says that the link
was refused. PeliGames does not interpret the link.

## Using the runtime of the kit

This is for programs that start add-ons, such as PeliGames; services do not need it. The
`runtime` feature has `ServiceHost`:

- Verify the installed files with the kit right before reading or starting an entrypoint. That
  an add-on is enabled does not mean it is running.
- Hold the lock of the registry while calling `submit`, release it before `Pending::wait` and
  call `reconcile` after changing what is selected. Turn off and reconcile before removing
  files.
- Dependencies are verified, but their services are not started.
- Giving up on a request does not leave half of an answer in the channel.
- `statuses` has the identity, version, phase, PID and kind of error of each service. Requests
  are not logged.
- On Linux each service has its own process group. On Windows only the service itself is
  ended; the programs it starts need a job object before Windows packages can be supported.

`files` has checks for managed folders and for libraries that are in use on Linux.
