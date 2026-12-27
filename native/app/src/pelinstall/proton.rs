//! PelinstallProtonPicker: the suggestion on top, every other version in a searchable list.
use super::{
    Assistant, List, Mode,
    look::{Choice, Look},
};
use crate::{
    screens::library::model::collator,
    widgets::{icons, input::TextInput},
};
use gpui::{prelude::*, *};
use peligames_desktop::installation::InstalledProton;
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Family {
    Ge,
    CachyOs,
    Wine,
    Steam,
    Others,
}

const FAMILIES: [Family; 5] = [
    Family::Ge,
    Family::CachyOs,
    Family::Wine,
    Family::Steam,
    Family::Others,
];

impl Family {
    fn of(proton: &InstalledProton) -> Self {
        let name = proton.name.to_lowercase();
        let text = format!("{name} {}", proton.path.to_lowercase());
        let numbered = name
            .strip_prefix("proton")
            .and_then(|rest| rest.chars().next())
            .is_some_and(|next| next.is_whitespace() || next.is_ascii_digit());
        if text.contains("ge-proton") {
            Self::Ge
        } else if text.contains("cachyos") {
            Self::CachyOs
        } else if name.starts_with("wine ") || name.starts_with("wine-") {
            Self::Wine
        } else if text.contains("steamapps/common") || numbered || name.contains("experimental") {
            Self::Steam
        } else {
            Self::Others
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Ge => "GE",
            Self::CachyOs => "CachyOS",
            Self::Wine => "Wine",
            Self::Steam => "Steam",
            Self::Others => "Outros",
        }
    }

    fn preferred(setting: Option<&str>) -> Option<Self> {
        match setting? {
            "cachyos-proton" => Some(Self::CachyOs),
            "ge-proton" => Some(Self::Ge),
            _ => None,
        }
    }
}

/// "Latest" builds first, then the highest version number in the name.
fn newest_first(a: &InstalledProton, b: &InstalledProton) -> Ordering {
    let latest = |proton: &InstalledProton| proton.name.to_lowercase().contains("latest");
    latest(b)
        .cmp(&latest(a))
        .then_with(|| collator("en").compare(&b.name, &a.name))
}

/// The preferred family of the settings, else GE, else the first one. `sorted` is newest first.
fn recommended<'a>(
    sorted: &'a [InstalledProton],
    preferred: Option<Family>,
) -> Option<&'a InstalledProton> {
    let newest = |family: Family| sorted.iter().find(|proton| Family::of(proton) == family);
    preferred
        .and_then(newest)
        .or_else(|| newest(Family::Ge))
        .or_else(|| sorted.first())
}

#[derive(Default, PartialEq)]
enum Status {
    #[default]
    Loading,
    Ready,
    Failed,
}

pub(super) struct Picker {
    pub query: Entity<TextInput>,
    /// Path of the chosen version.
    pub value: String,
    installed: Vec<InstalledProton>,
    preferred: Option<Family>,
    status: Status,
    family: Option<Family>,
    open: bool,
    revision: u64,
}

impl Picker {
    pub fn new(query: Entity<TextInput>) -> Self {
        Self {
            query,
            value: String::new(),
            installed: Vec::new(),
            preferred: None,
            status: Status::default(),
            family: None,
            open: false,
            revision: 0,
        }
    }

    fn receive(&mut self, mut installed: Vec<InstalledProton>, preferred: Option<Family>) {
        installed.sort_by(newest_first);
        // Nothing chosen yet: the suggestion comes selected and can be changed.
        if self.value.is_empty()
            && let Some(proton) = recommended(&installed, preferred)
        {
            self.value = proton.path.clone();
        }
        self.installed = installed;
        self.preferred = preferred;
        self.status = Status::Ready;
    }
}

impl Assistant {
    pub(super) fn scan_protons(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.proton.revision += 1;
        self.proton.status = Status::Loading;
        let revision = self.proton.revision;
        self.run(
            window,
            cx,
            |services, home| {
                let preferred = services.preferred_proton_family().ok().flatten();
                services
                    .installation_runners(home)
                    .map(|installed| (installed, Family::preferred(preferred.as_deref())))
            },
            move |assistant, found, _, _| {
                if assistant.proton.revision != revision {
                    return;
                }
                match found {
                    Ok((installed, preferred)) => assistant.proton.receive(installed, preferred),
                    Err(_) => assistant.proton.status = Status::Failed,
                }
            },
        );
    }

    fn proton_option(
        &self,
        proton: &InstalledProton,
        detail: String,
        tag: Option<String>,
        compact: bool,
        look: Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path = proton.path.clone();
        let choice = Choice {
            name: proton.name.clone(),
            detail,
            tag,
            selected: self.proton.value == proton.path,
            compact,
        };
        let id = SharedString::from(format!("installer-proton-{path}"));
        look.option(id.into(), choice, self.busy)
            .on_click(cx.listener(move |assistant, _, _, cx| {
                assistant.proton.value = path.clone();
                cx.notify();
            }))
            .into_any_element()
    }

    fn manage_link(&self, look: Look, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_shrink_0()
            .child(
                look.control(div().id("installer-manage-protons"), false, 1.)
                    .debug_selector(|| "installer-manage-protons".into())
                    .text_color(rgb(look.accent_high))
                    .text_size(look.rem(0.8125))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.text("download_or_manage_proton_versions"))
                    .on_click(cx.listener(|assistant, _, window, cx| {
                        assistant.manage_protons(window, cx)
                    })),
            )
            .into_any_element()
    }

    pub(super) fn proton_step(
        &self,
        look: Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let heading = look.heading(self.text(match self.mode {
            Some(Mode::Add) => "run_with_which_proton",
            Some(Mode::Repair) => "repair_with_which_proton",
            _ => "install_with_which_proton",
        }));
        let mut content = vec![heading.into_any_element()];
        let picker = &self.proton;
        let Some(suggestion) = recommended(&picker.installed, picker.preferred) else {
            let status = match picker.status {
                Status::Loading => {
                    let status = self.text("looking_for_proton_versions");
                    content.push(look.hint(status).into_any_element());
                    return content;
                }
                Status::Failed => "could_not_list_the_proton_versions",
                Status::Ready => "no_proton_version_installed",
            };
            content.push(look.hint(self.text(status)).into_any_element());
            content.push(self.manage_link(look, cx));
            return content;
        };
        let detail = |proton: &InstalledProton| match Family::of(proton) {
            Family::Others => proton.path.clone(),
            family => family.name().into(),
        };
        let others: Vec<_> = picker
            .installed
            .iter()
            .filter(|proton| proton.path != suggestion.path)
            .collect();
        // A version saved in the game is kept even after it was uninstalled.
        let chosen = others
            .iter()
            .find(|proton| proton.path == picker.value)
            .map(|proton| (*proton).clone())
            .or_else(|| {
                (!picker.value.is_empty() && picker.value != suggestion.path).then(|| {
                    InstalledProton {
                        name: super::card::file_name(&picker.value).into(),
                        path: picker.value.clone(),
                        managed_by_peligames: false,
                    }
                })
            });
        let mut main = vec![self.proton_option(
            suggestion,
            detail(suggestion),
            Some(self.text("recommended")),
            false,
            look,
            cx,
        )];
        if let Some(chosen) = &chosen {
            let detail = self.text("chosen_by_you");
            main.push(self.proton_option(chosen, detail, None, false, look, cx));
        }
        content.push(
            div()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .gap(px(8.))
                .children(main)
                .into_any_element(),
        );
        if !others.is_empty() {
            let open = picker.open || chosen.is_some();
            content.push(self.other_versions(&others, open, detail, look, window, cx));
        }
        content.push(self.manage_link(look, cx));
        content
    }

    fn other_versions(
        &self,
        others: &[&InstalledProton],
        open: bool,
        detail: impl Fn(&InstalledProton) -> String,
        look: Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let summary = look
            .control(div().id("installer-other-protons"), false, 1.)
            .debug_selector(|| "installer-other-protons".into())
            .px(px(14.))
            .py(px(11.))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(look.rem(0.84375))
            .font_weight(FontWeight::SEMIBOLD)
            .child(self.text("other_installed_versions"))
            .child(
                div()
                    .px(px(7.))
                    .py(px(1.))
                    .rounded_full()
                    .bg(look.card_strong)
                    .text_color(rgb(look.muted))
                    .text_size(look.rem(0.6875))
                    .child(others.len().to_string()),
            )
            .child(div().flex_1())
            .child(
                icons::icon_colored("installer-more", rgb(look.muted))
                    .size(px(15.))
                    .when(open, |arrow| {
                        arrow.with_transformation(Transformation::rotate(percentage(0.25)))
                    }),
            )
            .on_click(cx.listener(|assistant, _, _, cx| {
                assistant.proton.open ^= true;
                cx.notify();
            }));
        let more = look.panel().flex().flex_col().flex_shrink_0().child(summary);
        if !open {
            return more.into_any_element();
        }
        let query = self.proton.query.read(cx);
        let words = query.content.trim().to_lowercase();
        let focused = query.focus_handle(cx).is_focused(window);
        let families: Vec<_> = FAMILIES
            .into_iter()
            .filter(|family| others.iter().any(|proton| Family::of(proton) == *family))
            .collect();
        let selected = self.proton.family.filter(|family| families.contains(family));
        let mut rows: Vec<_> = others
            .iter()
            .filter(|proton| selected.is_none_or(|family| Family::of(proton) == family))
            .filter(|proton| proton.name.to_lowercase().contains(&words))
            .map(|proton| self.proton_option(proton, detail(proton), None, true, look, cx))
            .collect();
        if rows.is_empty() {
            let empty = self.text("no_version_found");
            rows.push(look.hint(empty).mt_0().into_any_element());
        }
        let filters = (families.len() > 1).then(|| {
            let all = std::iter::once(None).chain(families.into_iter().map(Some));
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .children(all.map(|family| {
                    let name = family
                        .map(|family| family.name().to_owned())
                        .unwrap_or_else(|| self.text("all"));
                    let pressed = family == selected;
                    let id = SharedString::from(format!(
                        "installer-family-{}",
                        family.map_or("all", Family::name)
                    ));
                    look.control(div().id(id), false, 1.)
                        .px(px(11.))
                        .py(px(5.))
                        .rounded_full()
                        .border_1()
                        .border_color(if pressed {
                            look.accent(0.55)
                        } else {
                            look.line.into()
                        })
                        .bg(if pressed {
                            look.accent(0.18)
                        } else {
                            look.card.into()
                        })
                        .text_color(rgb(if pressed { look.text } else { look.muted }))
                        .text_size(look.rem(0.78125))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name)
                        .on_click(cx.listener(move |assistant, _, _, cx| {
                            assistant.proton.family = family;
                            cx.notify();
                        }))
                }))
        });
        let search = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                icons::icon_colored("installer-search", rgb(look.muted))
                    .size(px(15.))
                    .flex_shrink_0(),
            )
            .child(div().flex_1().min_w_0().child(self.proton.query.clone()));
        more.child(
            div()
                .px(px(12.))
                .pb(px(12.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(look.field(focused, search).h(px(38.)))
                .children(filters)
                .child(self.scrolling("installer-protons", List::Protons, 178., rows, cx)),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proton(name: &str, path: &str) -> InstalledProton {
        InstalledProton {
            name: name.into(),
            path: path.into(),
            managed_by_peligames: false,
        }
    }

    #[core::prelude::v1::test]
    fn families_follow_the_name_and_the_folder() {
        let family = |name, path| Family::of(&proton(name, path));
        assert_eq!(family("GE-Proton10-4", "/c/GE-Proton10-4"), Family::Ge);
        assert_eq!(family("proton-cachyos-10", "/c/x"), Family::CachyOs);
        assert_eq!(family("Wine 10.1", "/usr"), Family::Wine);
        assert_eq!(family("Proton 9.0", "/x"), Family::Steam);
        assert_eq!(family("Meu", "/s/steamapps/common/Meu"), Family::Steam);
        assert_eq!(family("Proton-tkg", "/x"), Family::Others);
    }

    #[core::prelude::v1::test]
    fn the_suggestion_is_the_newest_of_the_preferred_family() {
        let installed = {
            let mut list = vec![
                proton("GE-Proton9-27", "/ge9"),
                proton("GE-Proton10-4", "/ge10"),
                proton("GE-Proton Latest", "/latest"),
                proton("proton-cachyos-10", "/cachy"),
            ];
            list.sort_by(newest_first);
            list
        };
        let path = |preferred| recommended(&installed, preferred).unwrap().path.as_str();
        assert_eq!(path(None), "/latest");
        assert_eq!(path(Some(Family::CachyOs)), "/cachy");
        assert_eq!(installed[1].path, "/cachy");
        assert_eq!(
            installed[2..].iter().map(|p| p.path.as_str()).collect::<Vec<_>>(),
            ["/ge10", "/ge9"]
        );
    }
}
