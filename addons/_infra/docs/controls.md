# Controls

A screen is a list of controls that your service describes and PeliGames draws. This page
has every control, with its fields and an example. If this is your first add-on, start
with the [tutorial](tutorial.md).

Most screens need only a few of them:

| To | Use |
| --- | --- |
| Show text | [`text`](#text) |
| Turn something on or off | [`setting-row`](#setting-row) with a [`switch`](#switch), or [`check`](#check) |
| Choose one option | [`select`](#select), or [`segmented`](#segmented) for two to four short options |
| Do something now | [`labeled-button`](#labeled-button) |
| Type something | [`input`](#input) |
| Show that work is in progress | A [long task](protocol.md#long-tasks), or [`progress`](#progress) |
| Download, update and remove something | The [card of a component](components.md) |
| Ask before something important | `confirmation` in a button, or [`dialog`](#dialog) |

Keep the first screen short: what a person needs in the order they need it. Put advanced
options in another category or in a subpage.

## How controls work

The examples are the JSON that the service answers with. In Rust, the same control is a
variant of `native_ui::Control`, with the kind in CamelCase:

```rust
Control::Text { label: String::new(), text: text.get("welcome") }
```

When someone uses a control, `native.action` receives its `id` and, for most controls, a
`value`, always as text. Then PeliGames asks for the screen again. The service is the one
that remembers the choice: a control returns to the old value if the new screen says so.

These fields mean the same in every control:

- `id`: identifies the control in `native.action`. Letters, digits, `-`, `_`, `.` and `:`,
  up to 160 characters, without repetition in the same category or subpage. A button whose
  `id` contains `.primary` is highlighted, such as `install.primary`. Do not use `proxy` or
  `install`, which PeliGames handles on its own.
- `label`: the text of the control, already translated.
- `hint`: a shorter explanation next to the label. It can be empty.
- `enabled`: with `false` the control is drawn dimmed and does not respond.
- `danger`: draws a button in red, for actions that remove something.
- `confirmation`: text that asks for confirmation before the button does anything.
- `icon`: name of an icon of PeliGames, which is the name of one of the files in
  [`native/app/assets/shell`](../../../native/app/assets/shell) without `.svg`, such as
  `folder`, `download`, `repair`, `search`, `settings` or `hub-info`. An unknown name draws
  nothing.
- `controls`, `actions`, `body` and `footer`: other controls, drawn inside this one. There
  can be five levels.

Limits: 16 categories, 48 sections in each, 4,096 controls in a screen and 8 KiB in each
text, except where another limit is given.

## The screen

The answer to `native.view` is a `View`, with categories, sections and controls:

### `View`

Fields: `title`, `categories`. Optional: `notice`, `refresh_ms`, `subpage`,
`select_category`.

- `notice`: a message under the content, such as the result of the last action.
- `refresh_ms`: asks for the screen again after this time, from 250 to 60,000
  milliseconds. Use it only while something is changing by itself.
- `subpage`: covers the categories with another page.
- `select_category`: opens the category with this `id`.

```json
{"title": "My add-on", "categories": [], "notice": "Settings saved."}
```

### `Category`

Fields: `id`, `label`, `icon`, `hint`, `enabled`, `sections`. Optional: `hide_header`.

A tab of the screen. The `id` follows the rules of an add-on identifier: lowercase
letters, digits and single hyphens. With only one category, PeliGames shows no tabs.
`hide_header` hides the label and the hint above the content.

```json
{"id": "general", "label": "General", "icon": "settings", "hint": "", "enabled": true, "sections": []}
```

### `Section`

Fields: `title`, `controls`. Optional: `columns`.

A group of controls with a title, which can be empty. `columns` places the controls side
by side, in up to three columns, when there is room.

```json
{"title": "Picture", "controls": [{"kind": "text", "label": "", "text": "Ready."}]}
```

### `Subpage`

Fields: `title`, `back_id`, `back_label`. Optional: `subtitle`, `breadcrumbs`,
`fullscreen`, `sections`.

A page over the categories, for details or for something that takes several steps. The
back button sends `back_id`, and the service then answers without `subpage`. Each item of
`breadcrumbs` is a [`Choice`](#choice) whose `value` is the `id` it sends; an empty one is
only text. `fullscreen` uses the whole area of the game page.

```json
{"title": "Profile", "back_id": "profile.close", "back_label": "Back", "sections": []}
```

## Text and information

### `text`

Fields: `label`, `text`.

A paragraph, with an optional label before it. Up to 64 KiB. Lines are kept.

```json
{"kind": "text", "label": "Version", "text": "1.2.0"}
```

### `heading`

Fields: `text`.

A small title inside a section.

```json
{"kind": "heading", "text": "Advanced"}
```

### `settings-heading`

Fields: `title`, `hint`. Optional: `badge`, `accent`.

A title for a group of settings, with an explanation. `badge` is a short word beside the
title; `accent` draws a smaller title in the color of the theme.

```json
{"kind": "settings-heading", "title": "Quality", "hint": "Applies to the next session.", "badge": "New"}
```

### `icon-heading`

Fields: `icon`, `title`. Optional: `subtitle`, `actions`.

A title with an icon at the left and buttons at the right.

```json
{"kind": "icon-heading", "icon": "folder", "title": "Installed files", "subtitle": "3 files"}
```

### `info`

Fields: `id`, `text`.

An information icon that shows `text` when pointed at. For explanations that few people
need. It sends nothing.

```json
{"kind": "info", "id": "quality.info", "text": "Higher values use more video memory."}
```

### `link`

Fields: `label`, `url`.

Opens a page in the browser. Only `https://` addresses.

```json
{"kind": "link", "label": "Project page", "url": "https://example.com/my-addon"}
```

### `path`

Fields: `label`, `path`.

Shows a file or folder and opens its folder. The path must be absolute.

```json
{"kind": "path", "label": "Folder", "path": "/games/example"}
```

### `folder-button`

Fields: `label`, `path`.

A button that opens a folder in the file manager. The path must be absolute.

```json
{"kind": "folder-button", "label": "Open folder", "path": "/games/example"}
```

### `accent-note`

Fields: `icon`, `text`.

A highlighted note, for one thing the person should know before going on.

```json
{"kind": "accent-note", "icon": "hub-info", "text": "Close the game before changing this."}
```

### `status-strip`

Fields: `badge`, `detail`, `success`, `actions`.

One line with the current state. `success` chooses between the positive and the neutral
color of `badge`.

```json
{"kind": "status-strip", "badge": "On", "detail": "Used the next time the game opens.", "success": true, "actions": []}
```

### `status-card`

Fields: `icon`, `title`, `subtitle`. Optional: `tone`, `body`, `actions`.

A card with the main state of the screen, such as installed or not installed, and what to
do about it. `tone` is a [`StatusTone`](#statustone).

```json
{"kind": "status-card", "icon": "check", "tone": "success", "title": "Installed", "subtitle": "Version 1.2.0",
 "actions": [{"kind": "labeled-button", "id": "remove", "label": "Remove", "icon": "library-trash", "enabled": true, "danger": true}]}
```

### `callout`

Fields: `title`. Optional: `icon`, `subtitle`, `items`, `actions`.

Explains a step that has to be done before the rest, such as connecting an account.
`items` holds up to eight [`CalloutItem`](#calloutitem), which PeliGames accepts but does
not draw yet; put what matters in `subtitle`.

```json
{"kind": "callout", "icon": "connection-chainLinked", "title": "Connect your account", "subtitle": "Needed to download files.",
 "actions": [{"kind": "labeled-button", "id": "connect.primary", "label": "Connect", "icon": "", "enabled": true}]}
```

### `empty-state`

Fields: `title`. Optional: `subtitle`, `actions`.

What to show when a list has nothing yet. `actions` holds up to eight
[`ActionTile`](#actiontile) with the ways to add the first item.

```json
{"kind": "empty-state", "title": "No profiles yet", "subtitle": "Create one to begin.",
 "actions": [{"id": "profile.new", "label": "New profile", "icon": "plusCircle"}]}
```

### `inventory`

Fields: `label`, `hint`, `items`.

A list of parts and whether each one is present. Up to 64 [`StatusItem`](#statusitem).

```json
{"kind": "inventory", "label": "Files", "hint": "", "items": [{"label": "library.dll", "value": "1.2.0", "present": true}]}
```

### `progress`

Fields: `label`, `detail`, `current`, `total`.

A progress bar. With `total` equal to 0 there is no known end. Use it with `refresh_ms`,
or answer the action with a [job](protocol.md#long-tasks), which PeliGames follows on its
own.

```json
{"kind": "progress", "label": "Downloading", "detail": "12 of 40 MB", "current": 12, "total": 40}
```

### `bar-series`

Fields: `label`, `samples`, `maximum`.

A small bar chart, with up to 120 samples between 0 and `maximum`.

```json
{"kind": "bar-series", "label": "Frame rate", "samples": [58, 60, 59.5], "maximum": 60}
```

### `comparison`

Fields: `title`, `mode`, `hint`, `notice`, `actions`, `pickers`, `labels`, `recordings`,
`metrics`, `samples`, `detailed`, `export`.

Compares two measurements side by side. `mode` is a control that changes the view, and
`pickers` holds the controls that choose each side. `labels` names the two sides and
`recordings` says what each one is. `metrics` holds up to 24
[`ComparisonMetric`](#comparisonmetric) and `samples` up to 120 points for each side.
`detailed` shows charts and descriptions instead of the table; `export` offers to save the
comparison as an image.

```json
{"kind": "comparison", "title": "Before and after", "hint": "", "notice": "",
 "mode": {"kind": "segmented", "id": "view", "value": "table", "choices": [{"value": "table", "label": "Table"}, {"value": "chart", "label": "Chart"}]},
 "actions": [], "pickers": [[], []], "labels": ["Before", "After"], "recordings": ["Monday", "Tuesday"],
 "metrics": [{"label": "Average", "group": "Frame rate", "description": "", "unit": "FPS", "values": [58, 74], "summary": true, "difference": "+28%", "tone": "success"}],
 "samples": [[58, 57], [74, 75]], "detailed": false, "export": false}
```

### `log-viewer`

Fields: `text`, `copy_label`. Optional: `more_id`, `more_label`, `empty_text`, `actions`.

A box with a log and a copy button. It follows the end of the text while the screen
refreshes, unless the person scrolled up. Up to 512 KiB: of a longer log, send the end.
`more_id` and `more_label` add a button that asks for more, and `empty_text` is shown when
there is no text.

```json
{"kind": "log-viewer", "text": "Started\nReady", "copy_label": "Copy", "empty_text": "Nothing yet"}
```

## Buttons

Buttons send their `id` without a `value`.

### `labeled-button`

Fields: `id`, `label`, `icon`, `enabled`. Optional: `danger`, `quiet`, `stretch`,
`confirmation`.

The usual button, with an icon that can be empty. `quiet` draws it without emphasis and
`stretch` makes it fill the width.

```json
{"kind": "labeled-button", "id": "apply.primary", "label": "Apply", "icon": "check", "enabled": true}
```

### `button`

Fields: `id`, `label`, `enabled`, `danger`. Optional: `confirmation`.

A plain button, without an icon.

```json
{"kind": "button", "id": "reset", "label": "Restore defaults", "enabled": true, "danger": true, "confirmation": "Your changes will be lost."}
```

### `icon-button`

Fields: `id`, `icon`, `enabled`. Optional: `label`, `danger`, `confirmation`.

A button with only an icon, for actions repeated in every line of a list. PeliGames does
not show `label` or the text of `confirmation` yet, only the Cancel and Confirm buttons: to
explain an action, use `labeled-button`.

```json
{"kind": "icon-button", "id": "remove:1", "icon": "library-trash", "label": "Remove", "enabled": true, "danger": true, "confirmation": "Remove this profile?"}
```

### `tool-button`

Fields: `id`, `icon`, `label`, `enabled`. Optional: `active`.

A button for a [`toolbar`](#toolbar). `active` marks it as turned on.

```json
{"kind": "tool-button", "id": "filter", "icon": "hub-filter", "label": "Filter", "active": false, "enabled": true}
```

### `tile-grid`

Fields: `tiles`. Optional: `stack`.

Large buttons side by side, or one under the other with `stack`. Up to 24
[`ActionTile`](#actiontile).

```json
{"kind": "tile-grid", "tiles": [{"id": "import", "label": "Import file", "icon": "folder", "extensions": ["zip"]}]}
```

### `host`

Fields: `id`, `label`, `enabled`.

Reserved. It opens features of PeliGames for add-ons made together with it, and does
nothing in other add-ons.

```json
{"kind": "host", "id": "example", "label": "Open", "enabled": true}
```

## Choices

### `switch`

Fields: `id`, `label`, `hint`, `enabled`, `checked`, `on`, `off`. Optional: `appearance`.

Turns something on or off. It sends the text of `on` or `off`, which is the new state.
`appearance` is a [`SwitchStyle`](#switchstyle).

```json
{"kind": "switch", "id": "overlay", "label": "Overlay", "hint": "", "enabled": true, "checked": false, "on": "true", "off": "false"}
```

### `check`

Fields: `id`, `label`, `hint`, `checked`, `enabled`.

A checkbox. It sends `true` or `false`, the new state.

```json
{"kind": "check", "id": "backup", "label": "Keep a copy", "hint": "", "checked": true, "enabled": true}
```

### `check-row`

Fields: `id`, `label`, `detail`, `description`, `checked`, `enabled`. Optional: `metadata`.

A checkbox with details, for choosing items of a list. `metadata` holds up to 12
[`Choice`](#choice), shown as label and value. It sends `true` or `false`.

```json
{"kind": "check-row", "id": "file:1", "label": "Main file", "metadata": [{"value": "12 MB", "label": "Size"}], "detail": "Required", "description": "", "checked": true, "enabled": true}
```

### `toggle-pill`

Fields: `id`, `label`, `selected`. Optional: `reorder`.

A small label that turns on and off, for sets such as what an overlay shows. It sends
`true` or `false`. `reorder` is a [`ReorderItem`](#reorderitem).

```json
{"kind": "toggle-pill", "id": "show:cpu", "label": "CPU", "selected": true}
```

### `select`

Fields: `id`, `label`, `value`, `choices`, `enabled`.

A list that opens. It sends the `value` of the choice. Up to 512 [`Choice`](#choice),
without repeated values.

```json
{"kind": "select", "id": "quality", "label": "Quality", "value": "high", "choices": [{"value": "low", "label": "Low"}, {"value": "high", "label": "High"}], "enabled": true}
```

### `segmented`

Fields: `id`, `value`, `choices`.

Two to four short options, all visible. It sends the `value` of the choice. Up to 32
[`Choice`](#choice).

```json
{"kind": "segmented", "id": "mode", "value": "auto", "choices": [{"value": "auto", "label": "Auto"}, {"value": "manual", "label": "Manual"}]}
```

### `segmented-options`

Fields: `id`, `value`, `choices`, `enabled`.

Like `segmented`, but each [`RadioChoice`](#radiochoice) can be turned off by itself.
`value` must be one of the choices.

```json
{"kind": "segmented-options", "id": "multiplier", "value": "2", "choices": [{"value": "2", "label": "2×"}, {"value": "4", "label": "4×", "enabled": false}], "enabled": true}
```

### `pill-tabs`

Fields: `id`, `value`, `choices`, `enabled`.

Tabs inside a category, to change what the lines below show. It sends the `value` of the
tab. Up to 32 [`Choice`](#choice).

```json
{"kind": "pill-tabs", "id": "list", "value": "all", "choices": [{"value": "all", "label": "All"}, {"value": "on", "label": "Turned on"}], "enabled": true}
```

### `radio-group`

Fields: `id`, `label`, `value`, `choices`, `enabled`.

Options one under the other, each with an explanation. It sends the `value` of the choice.
Up to 128 [`RadioChoice`](#radiochoice).

```json
{"kind": "radio-group", "id": "version", "label": "Version", "value": "stable", "choices": [{"value": "stable", "label": "Stable", "detail": "Recommended"}], "enabled": true}
```

### `choice-cards`

Fields: `id`, `value`, `choices`, `enabled`. Optional: `icons`, `pickers`.

Like `radio-group`, as cards. `icons` has one icon for each choice. `pickers` has one
[`ChoiceFile`](#choicefile) for each choice, to pick a file from the card.

```json
{"kind": "choice-cards", "id": "source", "value": "online", "choices": [{"value": "online", "label": "Download"}, {"value": "file", "label": "Use a file"}], "icons": ["download", "folder"], "enabled": true}
```

## Values

### `input`

Fields: `id`, `label`, `placeholder`, `value`, `submit_label`, `enabled`.

A text field. With an empty `submit_label` it sends the text while the person types, which
is right for searches. With a label, it has a button and sends when the button or Enter is
pressed.

```json
{"kind": "input", "id": "search", "label": "Search", "placeholder": "Name", "value": "", "submit_label": "", "enabled": true}
```

### `plain-field`

Fields: `id`, `value`, `placeholder`.

A text field without a label, to put inside a [`setting-row`](#setting-row). It sends the
text while the person types.

```json
{"kind": "plain-field", "id": "title", "value": "", "placeholder": "Title"}
```

### `number-field`

Fields: `id`, `value`, `min`, `max`, `step`.

A number that can be typed or changed with arrows. It sends the number as text; check that
it is valid, because the person may still be typing.

```json
{"kind": "number-field", "id": "limit", "value": 60, "min": 30, "max": 240, "step": 1}
```

### `optional-number-field`

Fields: `id`, `min`, `max`, `placeholder`. Optional: `value`, `step`.

A whole number that can be left empty. It sends the number, or an empty text, when the
person leaves the field, presses Enter or uses the arrows. `placeholder` says what happens
when it is empty.

```json
{"kind": "optional-number-field", "id": "rate", "value": null, "min": 1000, "max": 9000, "step": 1000, "placeholder": "Automatic"}
```

### `range`

Fields: `id`, `value`, `min`, `max`, `step`, `unit`. Optional: `preview`.

A slider. It sends the number when released. `unit` is a [`RangeUnit`](#rangeunit).
`preview` is a [`RangePreview`](#rangepreview), which changes the `position-preview` of the
same screen while the slider moves.

```json
{"kind": "range", "id": "opacity", "value": 0.8, "min": 0, "max": 1, "step": 0.05, "unit": "percent"}
```

### `color-field`

Fields: `id`, `value`, `enabled`.

A color, as six hexadecimal digits without `#`. It sends the text while the person types.

```json
{"kind": "color-field", "id": "color", "value": "33CC99", "enabled": true}
```

### `file-picker`

Fields: `id`, `label`, `hint`, `extensions`, `directory`, `enabled`.

Opens the file dialog and sends the absolute path that was chosen. `extensions` limits the
files, without the dot, up to 32; `directory` asks for a folder.

```json
{"kind": "file-picker", "id": "archive", "label": "Choose file", "hint": "", "extensions": ["zip", "7z"], "directory": false, "enabled": true}
```

### `shortcut`

Fields: `id`, `label`, `value`, `enabled`.

Records one key and sends its Windows virtual-key code, such as `0x2D` for Insert. The
button that restores the default always sends `0x2D`.

```json
{"kind": "shortcut", "id": "menu.key", "label": "Menu key", "value": "0x2D", "enabled": true}
```

### `key-binding`

Fields: `id`, `label`, `value`, `default`, `enabled`.

Records a combination of keys and sends it with the names Linux uses, joined by `+`.
`default` is what the restore button sends.

```json
{"kind": "key-binding", "id": "toggle.key", "label": "Show or hide", "value": "Shift_R+F12", "default": "Shift_R+F12", "enabled": true}
```

## Organization

### `setting-row`

Fields: `label`, `hint`, `controls`. Optional: `reorder`, `marker`, `icon`.

The usual line of a settings screen: name and explanation at the left, controls at the
right. `icon` highlights the line, for the main setting of the screen. `marker` is a color,
as a number, for a dot before the name. `reorder` is a [`ReorderItem`](#reorderitem).

```json
{"kind": "setting-row", "label": "Overlay", "hint": "Shows the frame rate while you play.",
 "controls": [{"kind": "switch", "id": "overlay", "label": "", "hint": "", "enabled": true, "checked": true, "on": "true", "off": "false"}]}
```

### `row`

Fields: `label`, `text`, `controls`.

A line with a label, a text and controls, separated from the next one.

```json
{"kind": "row", "label": "Profile", "text": "Default", "controls": [{"kind": "button", "id": "profile.edit", "label": "Edit", "enabled": true, "danger": false}]}
```

### `inline`

Fields: `controls`.

Controls side by side, which move to the next line when there is no room.

```json
{"kind": "inline", "controls": [{"kind": "text", "label": "", "text": "One"}, {"kind": "text", "label": "", "text": "Two"}]}
```

### `split`

Fields: `left`, `right`. Optional: `left_percent`.

Two columns. `left_percent` is the width of the left one, from 15 to 85; without it, 55. In
narrow windows the columns go one under the other.

```json
{"kind": "split", "left": [{"kind": "text", "label": "", "text": "Left"}], "right": [{"kind": "text", "label": "", "text": "Right"}], "left_percent": 60}
```

### `toolbar`

Fields: `controls`. Optional: `text`.

A bar above a list, with a text at the left and buttons at the right.

```json
{"kind": "toolbar", "text": "12 items", "controls": [{"kind": "tool-button", "id": "search.open", "icon": "search", "label": "Search", "enabled": true}]}
```

### `form-card`

Fields: `heading`, `badge`, `body`.

A card for a form. `heading` is one control, usually an `icon-heading`, and `badge` is a
short word that can be empty.

```json
{"kind": "form-card", "heading": {"kind": "icon-heading", "icon": "settings", "title": "New profile"}, "badge": "",
 "body": [{"kind": "plain-field", "id": "profile.name", "value": "", "placeholder": "Name"}]}
```

### `item`

Fields: `title`. Optional: `badge`, `leading`, `subtitle`, `accent`, `actions`, `reorder`.

One element of a list. `leading` holds the controls before the title, such as a checkbox;
`badge` is a short text before it, such as a position. `accent` says whether the
element is on: `true` highlights it and `false` dims it. `reorder` is a [`ReorderItem`](#reorderitem).

```json
{"kind": "item", "badge": "1", "title": "First", "subtitle": "1.0", "accent": true,
 "reorder": {"action": "order", "group": "items", "value": "first"}}
```

### `expandable-item`

Fields: `id`, `header`. Optional: `body`.

An `item` that opens to show more. The service decides: with `body` it is open, without it
is closed. The `header` must be an `item`, usually with a button whose action opens or
closes it.

```json
{"kind": "expandable-item", "id": "first", "header": {"kind": "item", "title": "First",
 "actions": [{"kind": "icon-button", "id": "first.open", "icon": "chevronDown", "label": "Details", "enabled": true}]},
 "body": [{"kind": "text", "label": "", "text": "More about it."}]}
```

### `scroll-list`

Fields: `id`, `max_height`, `items`.

A list with its own scroll bar. `max_height` goes from 120 to 900 pixels.

```json
{"kind": "scroll-list", "id": "results", "max_height": 400, "items": [{"kind": "item", "title": "First"}]}
```

### `file-row`

Fields: `id`, `title`, `metadata`, `description`, `actions`. Optional: `selected`.

A file with its details, which opens and closes by itself to show `description`. `metadata`
holds up to 12 [`Choice`](#choice), shown as label and value.

```json
{"kind": "file-row", "id": "file.1", "title": "Main file", "metadata": [{"value": "12 MB", "label": "Size"}], "description": "Everything you need.", "actions": []}
```

### `disclosure-grid`

Fields: `id`, `label`, `cards`.

A group of cards that opens and closes by itself, for things that are rarely needed. Each
one is a [`DisclosureCard`](#disclosurecard).

```json
{"kind": "disclosure-grid", "id": "old", "label": "Earlier versions", "cards": [
 {"title": "1.1.0", "metadata": "10 MB", "detail": "March", "action_id": "use:1.1.0", "action_icon": "download", "action_label": "Use", "action_enabled": true}]}
```

### `dialog`

Fields: `title`, `icon`, `close_id`, `close_label`, `controls`. Optional: `wide`, `footer`.

A window over the screen. Closing it sends `close_id`, and the service then answers without
the dialog. It must be directly in a section, not inside another control.

```json
{"kind": "dialog", "title": "Remove profile?", "icon": "library-trash", "close_id": "remove.cancel", "close_label": "Close",
 "controls": [{"kind": "text", "label": "", "text": "The games keep their files."}],
 "footer": [{"kind": "button", "id": "remove.confirm", "label": "Remove", "enabled": true, "danger": true}]}
```

### `page-footer`

Fields: `actions`.

Buttons fixed at the bottom of a [`Subpage`](#subpage) with `fullscreen`. There can be only
one, directly in a section of the subpage.

```json
{"kind": "page-footer", "actions": [{"kind": "labeled-button", "id": "next.primary", "label": "Next", "icon": "", "enabled": true}]}
```

### `pagination`

Fields: `page`, `total_pages`, `prev_id`, `next_id`, `enabled`. Optional: `page_size_id`,
`page_size`, `page_sizes`.

Goes through the pages of a list. The arrows send `prev_id` and `next_id`. The other three
fields add a list with how many items each page has, which sends `page_size_id` with the
chosen `value`.

```json
{"kind": "pagination", "page": 1, "total_pages": 4, "prev_id": "page.prev", "next_id": "page.next", "enabled": true}
```

## Pictures and previews

Pictures are `https://` addresses or PNG and JPEG data in the form
`data:image/png;base64,…` or `data:image/jpeg;base64,…`, up to 512 KiB each.

### `media-grid`

Fields: `items`.

Cards with pictures. Up to 120 [`MediaCard`](#mediacard); each sends its `id`.

```json
{"kind": "media-grid", "items": [{"id": "open:1", "title": "Example", "subtitle": "By someone", "image_url": "https://example.com/1.jpg"}]}
```

### `media-hero`

Fields: `title`. Optional: `subtitle`, `hint`, `image_url`, `actions`.

One large picture with a title and buttons, for a details page.

```json
{"kind": "media-hero", "title": "Example", "subtitle": "By someone", "image_url": "https://example.com/1.jpg"}
```

### `position-preview`

Fields: `id`, `hint`, `positions`, `frame`. Optional: `actions`, `footer`, `status`.

A small screen where the person chooses where an overlay goes. `positions` has exactly nine
[`Choice`](#choice), from the top left to the bottom right, line by line. It sends the
`value` of the position. `frame` is a [`PreviewFrame`](#previewframe).

```json
{"kind": "position-preview", "id": "position", "hint": "", "positions": [
 {"value": "top-left", "label": "Top left"}, {"value": "top", "label": "Top"}, {"value": "top-right", "label": "Top right"},
 {"value": "left", "label": "Left"}, {"value": "center", "label": "Center"}, {"value": "right", "label": "Right"},
 {"value": "bottom-left", "label": "Bottom left"}, {"value": "bottom", "label": "Bottom"}, {"value": "bottom-right", "label": "Bottom right"}],
 "frame": {"position": "top-left", "horizontal": false, "font_scale": 1, "background_color": 0, "background_opacity": 0.5, "opacity": 1, "radius": 8, "offset_x": 0, "offset_y": 0, "lines": [{"label": "FPS", "value": "60", "color": 16777215}]}}
```

### `palette-choices`

Fields: `id`, `choices`.

Sets of colors. Up to 16 [`PaletteChoice`](#palettechoice). It sends the `name`.

```json
{"kind": "palette-choices", "id": "palette", "choices": [{"name": "Forest", "colors": [3394713, 1118481], "selected": true}]}
```

### `preview-grid`

Fields: `id`, `styles`.

Ready-made looks for an overlay. Up to 12 [`PreviewStyle`](#previewstyle). It sends the
`value` of the style.

```json
{"kind": "preview-grid", "id": "style", "styles": [{"value": "simple", "label": "Simple", "description": "Only the frame rate", "selected": true,
 "frame": {"position": "top-left", "horizontal": true, "font_scale": 1, "background_color": 0, "background_opacity": 0.5, "opacity": 1, "radius": 8, "offset_x": 0, "offset_y": 0, "lines": []}}]}
```

## Shared types

Colors in these types are numbers from 0 to 16,777,215, which is `0xRRGGBB`.

### `Choice`

Fields: `value`, `label`.

An option: `value` is what the service receives and `label` is what the person reads.

```json
{"value": "high", "label": "High"}
```

### `RadioChoice`

Fields: `value`, `label`. Optional: `detail`, `enabled`.

An option with an explanation.

```json
{"value": "stable", "label": "Stable", "detail": "Recommended", "enabled": true}
```

### `ChoiceFile`

Fields: `id`, `extensions`.

Turns a card of `choice-cards` into a file picker. It sends its own `id` with the absolute
path. With an empty `extensions`, the card is a normal choice.

```json
{"id": "source.file", "extensions": ["zip"]}
```

### `ActionTile`

Fields: `id`, `label`, `icon`. Optional: `enabled`, `highlight`, `extensions`.

A large button. With `extensions` it opens the file dialog and sends the absolute path;
without, it sends no value.

```json
{"id": "import", "label": "Import file", "icon": "folder", "highlight": true, "extensions": ["zip"]}
```

### `CalloutItem`

Fields: `title`. Optional: `icon`, `text`.

```json
{"icon": "hub-info", "title": "In your browser", "text": "Your password stays there."}
```

### `StatusItem`

Fields: `label`, `value`, `present`.

```json
{"label": "library.dll", "value": "1.2.0", "present": true}
```

### `DisclosureCard`

Fields: `title`, `metadata`, `detail`, `action_id`, `action_icon`, `action_label`,
`action_enabled`. Optional: `description`.

A card with one button, which sends `action_id`.

```json
{"title": "1.1.0", "metadata": "10 MB", "detail": "March", "action_id": "use:1.1.0", "action_icon": "download", "action_label": "Use", "action_enabled": true}
```

### `MediaCard`

Fields: `id`, `title`. Optional: `subtitle`, `meta`, `summary`, `image_url`, `badge`,
`loading`, `enabled`.

`loading` shows that the card is still being prepared.

```json
{"id": "open:1", "title": "Example", "meta": "12 downloads", "badge": "New"}
```

### `ReorderItem`

Fields: `action`, `group`, `value`.

Lets the person drag an element among the others with the same `group`. `action` is the
`id` that the service receives, and `value` identifies the element, without `:`. Dropping a
`setting-row` or a `toggle-pill` on another sends `dragged:target`. An `item` sends
`dragged:target:before` or `dragged:target:after`, and Alt with the arrow keys sends
`dragged:up` or `dragged:down`.

```json
{"action": "order", "group": "items", "value": "first"}
```

### `Comparison`

Fields: `title`, `mode`, `hint`, `notice`, `actions`, `pickers`, `labels`, `recordings`,
`metrics`, `samples`, `detailed`, `export`.

The Rust type inside `Control::Comparison`. See [`comparison`](#comparison).

```json
{"title": "", "mode": {"kind": "text", "label": "", "text": ""}, "hint": "", "notice": "", "actions": [], "pickers": [[], []], "labels": ["", ""], "recordings": ["", ""], "metrics": [], "samples": [[], []], "detailed": false, "export": false}
```

### `ComparisonMetric`

Fields: `label`, `group`, `description`, `unit`, `summary`, `values`, `difference`, `tone`.

One line of a comparison. `values` has the two sides, and `null` means not measured.
`summary` puts it in the short table, `difference` is the text of the last column and
`tone` is its [`StatusTone`](#statustone).

```json
{"label": "Average", "group": "Frame rate", "description": "", "unit": "FPS", "values": [58, null], "summary": true, "difference": "", "tone": "muted"}
```

### `PreviewFrame`

Fields: `position`, `horizontal`, `font_scale`, `background_color`, `background_opacity`,
`opacity`, `radius`, `offset_x`, `offset_y`, `lines`. Optional: `graph_color`.

The overlay drawn in a preview. `position` is one of the values of the control. Limits:
`font_scale` from 0.25 to 4, opacities from 0 to 1, `radius` from 0 to 32, offsets from -200
to 200 and 48 `lines`, each a [`PreviewLine`](#previewline). `graph_color` adds a chart.

```json
{"position": "top-left", "horizontal": false, "font_scale": 1, "background_color": 0, "background_opacity": 0.5, "opacity": 1, "radius": 8, "offset_x": 0, "offset_y": 0, "lines": [], "graph_color": 65280}
```

### `PreviewLine`

Fields: `label`, `value`, `color`.

```json
{"label": "FPS", "value": "60", "color": 16777215}
```

### `PreviewStyle`

Fields: `value`, `label`, `description`, `selected`, `frame`.

```json
{"value": "simple", "label": "Simple", "description": "Only the frame rate", "selected": false,
 "frame": {"position": "top-left", "horizontal": true, "font_scale": 1, "background_color": 0, "background_opacity": 0.5, "opacity": 1, "radius": 8, "offset_x": 0, "offset_y": 0, "lines": []}}
```

### `PaletteChoice`

Fields: `name`, `colors`, `selected`.

Up to eight colors.

```json
{"name": "Forest", "colors": [3394713, 1118481], "selected": true}
```

### `StatusTone`

Values: `accent`, `success`, `danger`, `muted`.

### `SwitchStyle`

Values: `round`, `rail`.

### `RangeUnit`

Values: `number`, `pixels`, `percent`. With `percent`, a value of 0.8 is shown as 80%.

### `RangePreview`

Values: `font`, `background-opacity`, `corners`.
