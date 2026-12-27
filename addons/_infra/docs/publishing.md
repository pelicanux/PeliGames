# Distributing an add-on

## What exists today

- **You can share a package.** Anyone can import a `.pg` file from their computer in the
  Add-on Hub. Publish it where you publish your project, such as the releases of your
  repository.
- **The Hub does not list add-ons from other people.** Its catalog has only the ones made
  together with PeliGames, and there is no process to submit others.
- **Packages from outside the catalog do not update by themselves.** The person imports each
  new version.
- **There is no isolation and no signature.** PeliGames checks that a package is whole and that
  the installed files do not change, but not who made it or what it does. The service runs with
  the permissions of the person, and can read and change the same files.

So tell the people who use your add-on what it does, publish its source code, and give the
SHA-256 of the file so that they can check the download:

```sh
sha256sum dist/my-addon-0.2.0-linux-x86_64.pg
```

## Importing a package

1. Open the **Add-on Hub** and choose **Import package**.
2. Choose **Import local add-on** and pick the `.pg` or `.zip` file.
3. Check the name, the version and the author, and choose **Import and enable**.

The package is marked **Local · experimental**. Choosing a file does not start its service, and
PeliGames refuses a file that changes between the choice and the import. Nothing is sent
anywhere. Turning off, going back to an earlier version and removing work as for any add-on.

- A version that is installed cannot be replaced by different files. Increase `version` in the
  manifest for each package you import.
- The add-ons it depends on must already be installed, in versions it accepts.
- The ZIP of a mod is not an add-on. The add-on is the program that manages the mod.
- Removing an add-on does not remove mods from the games. Offer that on your screen.

## The page in the Hub

`store.json`, at the root of the package, is the page of the add-on in the Hub. Without it,
the add-on has a generic icon and only the `summary` of the manifest. Every field is
optional, and the file can have up to 256 KiB:

| Field | Content |
| --- | --- |
| `summary` | One sentence |
| `description`, `requirements` | Lists of paragraphs |
| `icon` | `glyph:` and the name of an icon of PeliGames |
| `links` | Up to 12, each with `url`, an `https://` address, and `label` |
| `changes` | Up to 12 versions, each with `version` and `notes`, a list of paragraphs |
| `screenshots` | Up to 12, each with `image` and `caption`. See the limitation below |

The texts are given for each language. PeliGames uses the language of the person, or
English:

```json
{
  "summary": {"en": "Keeps copies of your saves.", "pt-BR": "Guarda cópias dos seus saves."},
  "description": {"en": ["Makes a copy when a game closes."], "pt-BR": ["Faz uma cópia quando um jogo fecha."]},
  "requirements": {"en": ["Games for Windows."], "pt-BR": ["Jogos para Windows."]},
  "icon": "glyph:floppy",
  "links": [{"url": "https://example.com/my-addon", "label": {"en": "Project page", "pt-BR": "Página do projeto"}}],
  "changes": [{"version": "0.2.0", "notes": {"en": ["Faster copies."], "pt-BR": ["Cópias mais rápidas."]}}]
}
```

**An add-on imported from a file cannot have an icon or pictures of its own yet.** Nobody
reviewed the page, so PeliGames does not download anything because of it: `https://` in `icon`
and `screenshots` is ignored. Pictures inside the package are not supported either. What works
is `glyph:` with the name of one of the
[icons of PeliGames](controls.md#how-controls-work) that has only lowercase letters, digits and
hyphens. Texts, requirements, links and changes work normally.

PeliGames ignores a `store.json` with a mistake. `peligames-addon build` and `check` say what is
wrong with it.

## What goes in a package

`peligames-addon build` puts these files in the package:

- the compiled service, in the place that `entrypoints.service` says;
- `ui/index.native.json`;
- `store.json`, the page in the Hub, if the project has one;
- `LICENSE`, with the license of your add-on;
- the files of the `licenses/` folder of the project, if there is one;
- `licenses/Rust-Dependencies.txt`, with the licenses of the libraries inside your program.

If a library comes without the text of its license, `build` warns you: add the text to
`licenses/`. Do the same with files from other people that you include in some other way.

The kit uses the GPL-3.0-only license, and it becomes part of your program. The license of an
add-on made with it has to be compatible. A service that follows the
[messages](protocol.md#messages) without using the kit does not have this condition from the
kit.

Each package is for one platform. Compile it on a system that is not newer than the ones people
use: a program compiled on a recent distribution may not start on an older one, because of the
system library (glibc). A container with an older distribution solves this.

For a build of your own, put the same files in a folder without anything else, such as caches,
source or credentials, and use `peligames-addon pack`. It does not compile, does not replace an
existing file, and shows the size and the SHA-256 of the package.

## The official catalog

This part is for the add-ons kept in this repository.

[`catalog.json`](../config/catalog.json) has the manifest of each add-on and, for each platform,
the address, the size and the SHA-256 of its package. Packages come only from the PeliGames
repositories, `PeliGames` and `pg-addons`. Before an entry is added, its contents, licenses,
dependencies and capabilities are reviewed: a checksum says that a file is the same, not that
it can be trusted.

The Hub reads the catalog from the latest release of `pg-addons`, so a new add-on or version
does not need a new PeliGames. The last valid catalog is kept for use without a network, and a damaged one is
replaced by the one that comes with PeliGames, without affecting what is installed.

When installing, PeliGames first resolves the dependencies and the compatibility, then downloads
and checks every file, prepares the new versions apart and changes to all of them together.
Earlier versions stay available. A version that is in use, or that another add-on needs, cannot
be removed, and an interrupted removal is completed later. Packages are in
`addons/installed/<id>/<version>` and the selection in `settings/addons.json`, inside the folder
of PeliGames, apart from downloaded components, games and profiles.

`category` places the add-on in the Hub, and `group` joins the ones that are alternatives to
each other. The tab of a game appears when at least one enabled add-on has a screen for it.

### Publishing a release

1. Build each service with `--features native-ui`, and the packager of the kit, on a compatible
   Linux and with the same target folder. Remap the build paths, so that the programs have no
   personal folders.
2. Generate the notices of the Rust libraries.
3. Package:

   ```sh
   bun addons/_infra/tools/package-release.ts TARGET_DIR OUTPUT_DIR addons-v0.1.0
   ```

   It packages the services, the descriptors and the notices for Linux x86_64, and validates the
   catalog it generates.
4. Check each package with `peligames-addon check` and look at its contents.
5. Send the packages to the release first. Publish the catalog only when they can be downloaded
   and their sizes and SHA-256 match.
