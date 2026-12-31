//! What is filled in each stage, but for the Proton, which has a list of its own.
use super::{stages::Stage, *};
use crate::widgets::{button, icons::icon_colored};
use peligames_desktop::pelinstall::ShortcutPlaces;

pub(super) fn frame(cx: &App) -> Div {
    div()
        .min_w_0()
        .min_h(px(38.))
        .w_full()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(11.))
        .py(px(8.))
        .border_1()
        .border_color(palette(cx).line)
        .rounded(px(10.))
        .bg(palette(cx).card)
}

impl Shell {
    pub(super) fn program_stage(&self, cx: &mut Context<Self>) -> Div {
        let scale = self.preferences.scale;
        let focused = self.game_path.focus_handle(cx);
        let picture = match self.installation_program.picture() {
            Some(picture) => img(picture).size(px(22.)).flex_shrink_0().into_any_element(),
            None => icon(cx, "menu-document")
                .size(px(18.))
                .flex_shrink_0()
                .text_color(rgb(palette(cx).muted))
                .into_any_element(),
        };
        let path = frame(cx)
            .child(picture)
            .child(div().flex_1().min_w_0().child(self.game_path.clone()))
            .on_mouse_down(MouseButton::Left, move |_, window, _| {
                focused.focus(window);
                // The panel around it takes the focus otherwise.
                window.prevent_default();
            });
        let accent = Hsla::from(rgb(palette(cx).accent));
        let pick =
            button(cx, "pick-executable", icon_colored("folderSearch", accent).size(px(17.)))
                .debug_selector(|| "installation-pick-program".into())
                .flex_shrink_0()
                .h(px(38.))
                .px(px(14.))
                .rounded(px(10.))
                .bg(accent.opacity(0.14))
                .border_color(accent.opacity(0.4))
                .text_size(px(13. * scale))
                .font_weight(FontWeight::MEDIUM)
                .child(self.step_text("pick_program"))
                .on_click(cx.listener(|s, _, _, cx| s.pick_install_path(false, cx)));
        let error = self.installation_program.error().map(|error| {
            div()
                .debug_selector(|| "installation-program-error".into())
                .text_size(px(12. * scale))
                .text_color(rgb(0xf87171))
                .child(error.clone())
        });
        let content = div()
            .flex()
            .flex_col()
            .gap(px(7.))
            .child(div().flex().gap(px(8.)).child(path).child(pick))
            .children(error)
            .children(self.action_warning(cx));
        let title = self.action_text("program", ["program_install", "program_add"]);
        self.stage(Stage::Program, title, None, content, cx)
    }

    pub(super) fn name_stage(&self, cx: &mut Context<Self>) -> Div {
        let field = frame(cx)
            .id("installation-name-field")
            .debug_selector(|| "installation-name-field".into())
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, _, window, cx| {
                    s.game_name.focus_handle(cx).focus(window);
                    if s.installation_artwork.cover.is_none() {
                        s.game_suggestions.update(cx, |games, cx| games.offer(cx));
                    }
                    // The panel around it takes the focus otherwise.
                    window.prevent_default();
                }),
            )
            .child(self.game_name.clone());
        let content = self.suggested_name_field(field, cx);
        self.stage(Stage::Name, "name", None, content, cx)
    }

    pub(super) fn location_stage(&self, cx: &mut Context<Self>) -> Div {
        let content = if self.game_directory.read(cx).content.is_empty() {
            let scale = self.preferences.scale;
            div()
                .flex()
                .gap(px(3.))
                .p(px(3.))
                .border_1()
                .border_color(palette(cx).line)
                .rounded(px(11.))
                .bg(palette(cx).card)
                .child(
                    control(cx, "default-install-directory")
                        .debug_selector(|| "installation-default-folder".into())
                        .flex_1()
                        .text_size(px(12. * scale))
                        .child(self.entry_text("defaultLocation"))
                        .on_click(cx.listener(|s, _, _, cx| s.choose_default_folder(cx))),
                )
                .child(
                    control(cx, "choose-install-directory")
                        .flex_1()
                        .text_size(px(12. * scale))
                        .child(self.entry_text("chooseLocation"))
                        .on_click(cx.listener(|s, _, _, cx| s.pick_install_path(true, cx))),
                )
        } else {
            let focused = self.game_directory.focus_handle(cx);
            frame(cx)
                .child(div().flex_1().min_w_0().child(self.game_directory.clone()))
                .child(
                    control(cx, "pick-prefix")
                        .size(px(18.))
                        .flex_shrink_0()
                        .p_0()
                        .child(
                            icon(cx, "folderSearch")
                                .size(px(18.))
                                .text_color(rgb(palette(cx).muted)),
                        )
                        .on_click(cx.listener(|s, _, _, cx| s.pick_install_path(true, cx))),
                )
                .on_mouse_down(MouseButton::Left, move |_, window, _| {
                    focused.focus(window);
                    window.prevent_default();
                })
        };
        let title = self.action_text("location", ["location_install", "location_add"]);
        self.stage(Stage::Location, title, None, content, cx)
    }

    pub(super) fn shortcuts_stage(&self, cx: &mut Context<Self>) -> Div {
        let scale = self.preferences.scale;
        let places = self.installation_layout.shortcuts;
        let accent = Hsla::from(rgb(palette(cx).accent));
        let place = |id: &'static str, on: bool, change: fn(&mut ShortcutPlaces)| {
            control(cx, id)
                .debug_selector(move || id.into())
                .flex_auto()
                .h(px(38.))
                .rounded(px(10.))
                .border_color(if on { accent.opacity(0.5) } else { palette(cx).line.into() })
                .bg(if on { accent.opacity(0.14) } else { palette(cx).card.into() })
                .text_size(px(12. * scale))
                .child(
                    div()
                        .size(px(16.))
                        .flex_shrink_0()
                        .rounded(px(5.))
                        .border_1()
                        .border_color(if on { accent } else { rgb(palette(cx).muted).into() })
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(on, |mark| {
                            mark.bg(accent).child(icon_colored("check", white()).size(px(11.)))
                        }),
                )
                .child(div().min_w_0().truncate().child(self.step_text(id)))
                .on_click(cx.listener(move |s, _, _, cx| {
                    change(&mut s.installation_layout.shortcuts);
                    cx.notify();
                }))
        };
        let content = div()
            .flex()
            .gap(px(8.))
            .child(place("shortcut_menu", places.menu, |places| places.menu = !places.menu))
            .child(place("shortcut_desktop", places.desktop, |places| {
                places.desktop = !places.desktop
            }));
        let optional = div()
            .flex_shrink_0()
            .text_size(px(12. * scale))
            .text_color(rgb(palette(cx).muted))
            .child(self.step_text("optional"));
        self.stage(Stage::Shortcuts, "shortcuts", Some(optional.into_any_element()), content, cx)
    }
}
