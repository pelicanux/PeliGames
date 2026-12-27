//! What is downloaded, shared by every game: ANR and the optional recorder.
use super::{
    Screen,
    controls::{button, card, danger, folder, note, row, section},
    record,
};
use crate::component::Package;
use peligames_addon_kit::native_ui::{Control, Section, StatusTone};

pub(super) const ID: &str = "management";
pub(super) const DOWNLOAD_ANR: &str = "management.anr.download.primary";
pub(super) const REFRESH_ANR: &str = "management.anr.refresh";
pub(super) const REMOVE_ANR: &str = "management.anr.remove";
pub(super) const DOWNLOAD_RECORDER: &str = "management.recorder.download";
pub(super) const REFRESH_RECORDER: &str = "management.recorder.refresh";
pub(super) const REMOVE_RECORDER: &str = "management.recorder.remove";
pub(super) const VIEWER: &str = "management.viewer";

const LINKS: [(&str, &str); 2] = [
    ("project", "https://github.com/apex-compute/ANR"),
    ("site", "https://apexcompute.com/neural-rendering"),
];

pub(super) fn sections(screen: &Screen, in_game: bool) -> Vec<Section> {
    let t = screen.t;
    let mut main = Vec::new();
    if Package::Anr.ready(screen.root) {
        main.push(anr(screen));
        if !in_game {
            main.push(note(t.get("hub_hint")));
        }
    } else {
        main.push(card(
            "download",
            StatusTone::Accent,
            t.get("missing"),
            t.get("missing_hint"),
            Some(button(DOWNLOAD_ANR, t.get("download"), true)),
        ));
    }
    main.push(recorder(screen));
    let links = LINKS.map(|(label, url)| Control::Link {
        label: t.get(label).into(),
        url: url.into(),
    });
    vec![
        section(main),
        section(vec![Control::Inline {
            controls: links.into(),
        }]),
    ]
}

fn anr(screen: &Screen) -> Control {
    let t = screen.t;
    let rows = stored(
        screen,
        Package::Anr,
        [REFRESH_ANR, REMOVE_ANR],
        "remove_anr_confirm",
    );
    package(
        screen,
        Package::Anr,
        "hub-neural",
        [t.get("title"), t.get("anr_text")],
        rows,
    )
}

fn recorder(screen: &Screen) -> Control {
    let t = screen.t;
    let mut rows = if Package::Recorder.ready(screen.root) {
        stored(
            screen,
            Package::Recorder,
            [REFRESH_RECORDER, REMOVE_RECORDER],
            "remove_recorder_confirm",
        )
    } else {
        let download = button(DOWNLOAD_RECORDER, t.get("download"), true);
        vec![row(
            t.get("recorder_download"),
            t.get("recorder_download_hint"),
            download,
        )]
    };
    rows.extend(record::tools(screen, VIEWER));
    package(
        screen,
        Package::Recorder,
        "connection-platform",
        [t.get("recorder"), t.get("recorder_text")],
        rows,
    )
}

fn package(
    screen: &Screen,
    package: Package,
    icon: &str,
    [title, subtitle]: [&str; 2],
    body: Vec<Control>,
) -> Control {
    let version = package
        .ready(screen.root)
        .then(|| package.version(screen.root))
        .flatten();
    Control::FormCard {
        heading: Box::new(Control::IconHeading {
            icon: icon.into(),
            title: title.into(),
            subtitle: subtitle.into(),
            actions: Vec::new(),
        }),
        badge: version.unwrap_or_default(),
        body,
    }
}

fn stored(
    screen: &Screen,
    package: Package,
    [refresh, remove]: [&str; 2],
    question: &'static str,
) -> Vec<Control> {
    let t = screen.t;
    vec![
        row(
            t.get("refresh"),
            t.get("refresh_hint"),
            button(refresh, t.get("download"), true),
        ),
        row(
            t.get("folder"),
            "",
            folder(t.get("open"), package.folder(screen.root)),
        ),
        row(
            t.get("remove_package"),
            t.get("remove_package_hint"),
            danger(remove, t.get("remove"), true, t.get(question)),
        ),
    ]
}
