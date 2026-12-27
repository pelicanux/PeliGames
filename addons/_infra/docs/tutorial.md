# Your first add-on

[Português](tutorial.pt-BR.md)

In this tutorial you create an add-on with one screen, change it, and open it in
PeliGames. The screen has a list where the person picks a greeting, and a text that
follows the choice and the language of PeliGames.

You need Linux, PeliGames, [Rust](https://rustup.rs) and Git. Run the commands in a
terminal, in the order they appear.

## 1. Install the tool

```sh
cargo install --git https://github.com/pelicanux/PeliGames --tag addon-kit-v0.1.0 --features tool peligames-addon-kit
```

This installs `peligames-addon`, which creates, checks and packages add-ons. The last
line of the output says that the executable `peligames-addon` was installed.

## 2. Create the project

```sh
peligames-addon new my-addon
cd my-addon
```

```text
Created my-addon in my-addon
```

The name of the folder is also the identifier of the add-on. It uses lowercase letters,
digits and hyphens, and it cannot change after people start using the add-on.

| File | What it is for |
| --- | --- |
| `manifest.json` | Name, version, author and where the add-on appears in PeliGames |
| `service/src/screen.rs` | The screen, and what each control does |
| `service/src/settings.rs` | What the add-on remembers |
| `ui/locales/` | The texts, one file for each language |
| `service/src/main.rs` | The conversation with PeliGames; you rarely change it |
| `store.json` | The page of the add-on in the Hub |
| `LICENSE` | The license that goes inside the package |

Open `manifest.json` and fill in `name`, `summary`, `author` and `repository` with your
own information. Then write in `store.json` what people see on the page of the add-on. It
starts like this:

```json
{
  "summary": {
    "en": "Shows a greeting in the style you choose.",
    "pt-BR": "Mostra uma saudação no estilo que você escolher."
  },
  "description": {
    "en": ["Pick a casual or a formal greeting. The add-on remembers your choice."],
    "pt-BR": ["Escolha uma saudação informal ou formal. O add-on lembra da sua escolha."]
  },
  "requirements": {
    "en": ["Nothing besides PeliGames."],
    "pt-BR": ["Nada além do PeliGames."]
  },
  "icon": "glyph:menu-gamepad"
}
```

For `icon`, use `glyph:` and the name of an [icon of PeliGames](controls.md#how-controls-work)
written only with lowercase letters, digits and hyphens. **An add-on imported from a file
cannot have an icon or pictures of its own yet.** PeliGames ignores `https://` pictures on
these pages.

## 3. Test it

```sh
cargo test
```

```text
test result: ok. 3 passed; 0 failed
```

The first time takes longer, because Rust downloads and compiles the libraries. The
tests choose each greeting and check that the screen changes in both languages.

## 4. Build the package

```sh
peligames-addon build
```

```text
my-addon 0.1.0: ready to import (1 screen checked)
Package: dist/my-addon-0.1.0-linux-x86_64.pg
```

This compiles the add-on, puts everything it needs in one `.pg` file, starts it the way
PeliGames does and checks its screen. When something is wrong, it says what and where.

## 5. Open it in PeliGames

1. Open the **Add-on Hub** and choose **Import package**.
2. Choose **Import local add-on** and pick the file in the `dist` folder.
3. Check the name and choose **Import and enable**.
4. Open the page of the add-on in the Hub, with the texts of `store.json`, and choose
   **Configure**.

Pick another greeting: the text changes. Close PeliGames and open it again: your choice
is still there. With PeliGames in Portuguese, the texts are in Portuguese.

## 6. Change it

Add a third greeting. In `service/src/screen.rs`:

```diff
-pub const STYLES: [&str; 2] = ["casual", "formal"];
+pub const STYLES: [&str; 3] = ["casual", "formal", "pirate"];
```

In `ui/locales/en.json`:

```diff
   "style_formal": "Formal",
+  "style_pirate": "Pirate",
   "message_casual": "Hi! Ready to play?",
+  "message_pirate": "Ahoy! Where are we sailing today?",
```

In `ui/locales/pt-BR.json`:

```diff
   "style_formal": "Formal",
+  "style_pirate": "Pirata",
   "message_casual": "Oi! Bora jogar?",
+  "message_pirate": "Ahoy! Para onde navegamos hoje?",
```

PeliGames never replaces a version it already has, so each package you import needs a
new version. In `manifest.json`:

```diff
-  "version": "0.1.0",
+  "version": "0.2.0",
```

Test and build again:

```sh
cargo test
peligames-addon build
```

```text
my-addon 0.2.0: ready to import (1 screen checked)
Package: dist/my-addon-0.2.0-linux-x86_64.pg
```

Import the new file as in step 5. The list now has three greetings.

To check a package again later, for example one you received from someone you trust:

```sh
peligames-addon check dist/my-addon-0.2.0-linux-x86_64.pg
```

```text
my-addon 0.2.0: ready to import (1 screen checked)
```

This starts the add-on, which runs as a normal program with your permissions.

## Next steps

- [Controls](controls.md): everything a screen can show.
- [Manifest and protocol](protocol.md): screens inside games, long tasks and files.
- [Opening games through an add-on](launch.md).
- [Distributing your add-on](publishing.md): how other people can use it.
