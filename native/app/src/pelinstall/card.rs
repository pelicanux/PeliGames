//! Choice cards and the file at the top of every step.
use super::{Assistant, Mode, Step, look::Look};
use crate::widgets::icons;
use gpui::{prelude::*, *};
use std::{path::Path, sync::Arc};

/// Icon of the file shown at the top, read from the file itself.
#[derive(Default)]
pub(super) struct FileIcon {
    source: String,
    image: Option<Arc<Image>>,
}

#[derive(Clone, Copy, Default)]
pub(super) struct CardState {
    pub pressed: bool,
    pub danger: bool,
    pub disabled: bool,
}

impl Look {
    pub fn card(
        &self,
        id: &'static str,
        badge: Div,
        title: String,
        hint: String,
        state: CardState,
    ) -> Stateful<Div> {
        let look = *self;
        self.control(div().id(id), state.disabled, 0.5)
            .debug_selector(move || id.into())
            .relative()
            .min_w_0()
            .p(px(14.))
            .flex()
            .items_center()
            .gap(px(12.))
            .rounded(px(16.))
            .border_1()
            .border_color(if state.pressed {
                self.accent(1.)
            } else {
                self.line.into()
            })
            .bg(if state.pressed {
                self.accent(0.12)
            } else {
                self.card.into()
            })
            .when(!state.disabled, |card| {
                let border = look.accent(if state.pressed { 1. } else { 0.55 });
                let fill = if state.pressed {
                    look.accent(0.12)
                } else {
                    look.card_strong.into()
                };
                card.hover(move |card| card.top(px(-2.)).border_color(border).bg(fill))
            })
            .child(badge)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(self.rem(0.9375))
                            .font_weight(FontWeight::BOLD)
                            .when(state.danger, |title| {
                                title.text_color(rgb(super::look::DANGER))
                            })
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(self.rem(0.78125))
                            .line_height(relative(1.4))
                            .text_color(rgb(self.muted))
                            .child(hint),
                    ),
            )
    }

    /// Name and path of a file or game, each in one line.
    pub fn names(&self, name: String, path: String) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .truncate()
                    .text_size(self.rem(0.9375))
                    .font_weight(FontWeight::BOLD)
                    .child(name),
            )
            .when(!path.is_empty(), |names| {
                names.child(
                    div()
                        .mt(px(2.))
                        .truncate()
                        .text_size(self.rem(0.75))
                        .text_color(rgb(self.muted))
                        .child(path),
                )
            })
    }

    pub fn file_row(&self) -> Div {
        self.panel()
            .rounded(px(16.))
            .px(px(14.))
            .py(px(12.))
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(14.))
    }
}

pub(super) fn cards(cards: impl IntoIterator<Item = Stateful<Div>>) -> AnyElement {
    div()
        .grid()
        .grid_cols(2)
        .flex_shrink_0()
        .gap(px(10.))
        .children(cards)
        .into_any_element()
}

pub(super) fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

impl Assistant {
    /// Path shown at the top: of the library entry first, then of the file being installed.
    fn shown_path(&self) -> String {
        match self.target().filter(|_| self.step == Step::Start) {
            Some(target) => target.program.executable.clone(),
            None => self.file.clone(),
        }
    }

    pub(super) fn load_icon(&mut self, cx: &mut Context<Self>) {
        let source = self.shown_path();
        if source == self.icon.source {
            return;
        }
        self.icon = FileIcon {
            source: source.clone(),
            image: None,
        };
        if source.is_empty() {
            return;
        }
        let path = source.clone();
        let work = cx
            .background_executor()
            .spawn(async move { peligames_desktop::pelinstall::icon(Path::new(&path)) });
        cx.spawn(async move |this, cx| {
            let Some(bytes) = work.await else { return };
            let _ = this.update(cx, |assistant, cx| {
                if assistant.icon.source == source {
                    assistant.icon.image =
                        Some(Arc::new(Image::from_bytes(ImageFormat::Png, bytes)));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn file_card(&self, look: Look, cx: &App) -> AnyElement {
        let path = self.shown_path();
        let entry = self.target().filter(|_| self.step == Step::Start);
        let name = [
            self.name(cx),
            entry
                .map(|entry| entry.program.name.clone())
                .unwrap_or_default(),
            file_name(&self.file).to_owned(),
        ]
        .into_iter()
        .find(|name| !name.is_empty())
        .unwrap_or_else(|| self.text("no_executable_selected"));
        let (chip, good) = match self.step {
            Step::Running => (self.text("in_progress"), false),
            Step::Done if self.error.is_none() => {
                let key = if self.mode == Some(Mode::Repair) {
                    "repaired"
                } else {
                    "in_the_library"
                };
                (self.text(key), true)
            }
            Step::Start if entry.is_some() => (self.text("in_the_library"), true),
            Step::Removed => (self.text("removed"), false),
            _ if self.mode == Some(Mode::Add) => (self.text("windows_program"), false),
            _ => ("Windows · .exe".into(), false),
        };
        let play = Hsla::from(rgb(super::look::PLAY));
        look.file_row()
            .debug_selector(|| "installer-file".into())
            .child(
                div()
                    .relative()
                    .size(px(48.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(13.))
                    .bg(linear_gradient(
                        150.,
                        linear_color_stop(rgb(0x5aa9ff), 0.),
                        linear_color_stop(rgb(0x2058d8), 1.),
                    ))
                    .shadow(vec![BoxShadow {
                        color: rgb(0x2058d8).into(),
                        offset: point(px(0.), px(6.)),
                        blur_radius: px(16.),
                        spread_radius: px(-6.),
                    }])
                    .child(super::look::gloss(px(13.)))
                    .child(match &self.icon.image {
                        Some(image) => img(image.clone())
                            .size(px(40.))
                            .object_fit(ObjectFit::Contain)
                            .into_any_element(),
                        None => icons::icon_colored("menu-document", rgb(0xffffff))
                            .size(px(24.))
                            .into_any_element(),
                    }),
            )
            .child(look.names(name, path))
            .child(
                div()
                    .debug_selector(|| "installer-chip".into())
                    .flex_shrink_0()
                    .px(px(9.))
                    .py(px(4.))
                    .rounded_full()
                    .border_1()
                    .border_color(if good {
                        play.opacity(0.35)
                    } else {
                        look.line.into()
                    })
                    .bg(look.card_strong)
                    .text_color(if good { play } else { rgb(look.muted).into() })
                    .text_size(look.rem(0.71875))
                    .font_weight(FontWeight::BOLD)
                    .child(chip),
            )
            .into_any_element()
    }
}
