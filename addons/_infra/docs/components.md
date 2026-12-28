# Downloaded components

An add-on that downloads something, such as a mod or a tool, has to say whether it is there,
which version it is and whether there is a newer one. The module `managed` of the kit has a
card that says it the same way in every add-on. Use it in the page where people manage what
the add-on keeps.

The card is made of ordinary [controls](controls.md), so it works in any PeliGames that
accepts the add-on. The button that was pressed shows the
progress.

## What the card shows

| State | Main button |
| --- | --- |
| Not installed | Download |
| Installed: the origin was never asked | None |
| Up to date | None |
| Update available | Update to the new version |
| Incomplete files | Repair |
| Downloading or repairing | The one that was pressed, which shows the progress and can cancel |
| Failed, with the reason | Try again |

Beside the state are the installed version, the newest one and when that was checked. When they
are the same, there is only one. When the origin does not answer, the card says so and keeps the
last version it knew.

All the buttons are in one row: the main one and then, always in this order, **Check for
updates**, **Repair**, **Open folder** and **Remove**. In a narrow page the row breaks.

```rust
use peligames_addon_kit::managed::Component;

let card = Component {
    id: "management.tool",
    language: &context.language,
    title: "Tool",
    text: "What it is for, in one sentence.",
    installed: installed.as_deref(),
    latest: versions.latest.get("tool").map(String::as_str),
    checked: Some(versions.checked),
    status: activity.status("management.tool"),
    folder: &folder,
    repair_question: "Download the files again? The games do not change.",
    remove_question: "Remove the files?",
    details: Vec::new(),
}
.card();
```

`title`, `text` and the two questions are yours, already translated. The other words come with
the kit, in English and Portuguese. Say in the questions what happens to the games that use the
component. `details` has other rows for the same card.

### Components that are different

`card_of` receives what a component has of its own, in a `Particular`:

| Field | When to use it |
| --- | --- |
| `incomplete` | Files are missing. The card asks for a repair |
| `fixed` | Your code sets the version, and there is no origin to ask for a newer one. Put that version in `latest`. The card says where it comes from, and has no **Check for updates** |
| `in_use` | A game uses the files. **Remove** is not shown; say why in `details` |
| `locked` | Nothing can be changed now, such as while the game is open. The buttons stay visible, disabled |

```rust
let card = component.card_of(Particular { fixed: true, ..Default::default() });
```

## Answering the buttons

Each button sends the `id` of the component followed by the operation. `Operation::of` separates
them:

```rust
match Operation::of(&action.id) {
    Some((component, Operation::Download)) => { /* the newest version */ }
    Some((component, Operation::Check)) => { /* only ask which one is the newest */ }
    Some((component, Operation::Repair)) => { /* the installed version, again */ }
    Some((component, Operation::Remove)) => { /* delete the files */ }
    Some((_, Operation::Cancel)) => { jobs.stop(); }
    None => { /* another control */ }
}
```

Do the first three as [long tasks](protocol.md#long-tasks) and answer with
`{"job": 1, "refresh": true}`. Replace the files only when the new ones are complete, so that a
failure leaves the component as it was.

`Activity` remembers what is running and how it ended, for the card to say it:

```rust
let work = activity.begin(&["management.tool"], Operation::Download);
// In the task:
work.finish(result.map_err(|error| explain(error)));
```

If the person stops the work, end it with `work.cancel()` instead: the card goes back to what it
was and says that nothing changed. [Stopping a task](protocol.md#stopping-a-task) has an example.

With the `jobs` feature, `activity.start` does all of this. It receives one future that can be
stopped, which only downloads, and what to do with the result, which cannot be stopped and is
where files are replaced:

```rust
activity.start(
    (&jobs, &runtime),
    &["management.tool"],
    Operation::Download,
    move |report| async move { download(report).await },
    move |package, report| async move { install(package, report).await },
)
```

It returns the answer to the action. Both give the reason of a failure already translated.

While `activity.running()`, send `refresh_ms` in the screen. Ask it before you read the versions
from the disk, so that work that ends in between still gets one more screen. Someone who closes the page and
comes back during a download then sees it end.

## Asking for the newest version

`Versions` keeps the last answer of the origin in a file of your component directory, so that a
page opens with it and without a network:

```rust
let versions = Versions::read(&root.join("latest-versions.json"));
Versions::answered([("tool".into(), "1.2.0".into())]).save(&root.join("latest-versions.json"))?;
```

Ask the origin when the person chooses **Check for updates**, when something is downloaded, and
when the page of the components opens with an answer that is not `is_recent()` and
`activity.may_check(…)`. Never ask from other pages: a screen inside a game brings every category
at once, and the service does not know which one is open.

## Testing without a network

`Origin` is one way to ask for a file: an address, a size limit and who follows the progress.
Implement it with your HTTP client. In the tests, use a `Shelf` in its place, with the files
that you `put` there; it can also `hold` a download half way, to test stopping it. It needs the
`origin-fixture` feature, which belongs in `[dev-dependencies]`.

When the version is made of several files, ask for them with `get_all`: they arrive at the same
time and the button shows one percentage for all of them. Compare the SHA-256 that the origin
publishes, in its list of releases or in `File::sha256`, before you replace anything. In the
tests, `Shelf::sum` says the one that comes with a file; `put` other content to see it refused.
