//! Source-owned installation fields remain read-only; external game directory can be corrected.
use super::{
    settings_state::{details_input_bar, details_path_picker_btn, details_row, sync_tracked_input},
    *,
};
use gpui::{prelude::*, *};
impl Shell {
    pub(super) fn external_game_fields(
        &self,
        game: &LibraryGame,
        shortcut_blocked: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let busy = self.details_runtime.settings.busy;
        let directory = self
            .details_runtime
            .settings
            .external_directory_input
            .clone();
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(14. * scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.i18n.section("installedSettings", "title")),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_start()
                    .gap(px(14.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(12. * scale))
                                    .text_color(rgb(colors.muted))
                                    .child(self.i18n.section("gameModes", "gameName")),
                            )
                            .child(
                                div()
                                    .debug_selector(|| "opts-external-name".into())
                                    .h(px(38.))
                                    .px(px(12.))
                                    .rounded(px(9.))
                                    .border_1()
                                    .border_color(colors.line)
                                    .bg(colors.card)
                                    .flex()
                                    .items_center()
                                    .text_size(px(13. * scale))
                                    .opacity(0.7)
                                    .child(game.info.name.clone()),
                            ),
                    )
                    .child(self.desktop_shortcut_field(shortcut_blocked, cx)),
            )
            .child(
                div()
                    .text_size(px(12. * scale))
                    .text_color(rgb(colors.muted))
                    .child(self.i18n.section("gameInfo", "gameDirectory")),
            )
            .children(directory.map(|input| {
                let picker = details_path_picker_btn(cx, "opts-external-directory-pick", busy)
                    .when(!busy, |b| {
                        b.on_click(cx.listener(|s, _, _, cx| {
                            cx.stop_propagation();
                            s.pick_external_directory(cx);
                        }))
                    })
                    .into_any_element();
                div()
                    .w_full()
                    .min_w_0()
                    .on_key_down(cx.listener(|s, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.key == "enter" && !s.details_runtime.settings.busy {
                            s.save_external_directory(None, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .child(details_input_bar(
                        cx,
                        "opts-external-directory-bar",
                        input,
                        false,
                        false,
                        Some(picker),
                    ))
            }))
            .children(
                [
                    ("prefixDirectory", game.prefix.clone()),
                    ("executable", game.executable.clone()),
                ]
                .into_iter()
                .filter_map(|(label, value)| {
                    value.map(|value| {
                        details_row(cx, true)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(12. * scale))
                                    .text_color(rgb(colors.muted))
                                    .child(self.i18n.section(
                                        if label == "executable" {
                                            "gameModes"
                                        } else {
                                            "gameInfo"
                                        },
                                        label,
                                    )),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(12. * scale))
                                    .text_color(rgb(colors.muted))
                                    .child(value),
                            )
                    })
                }),
            )
            .into_any_element()
    }
    fn save_external_directory(&mut self, value: Option<String>, cx: &mut Context<Self>) {
        let Some(game) = self
            .details_runtime
            .selected
            .clone()
            .filter(|g| g.external_id.is_some())
        else {
            return;
        };
        let value = value.or_else(|| {
            self.details_runtime
                .settings
                .external_directory_input
                .as_ref()
                .map(|input| input.read(cx).content.trim().to_owned())
        });
        let Some(value) = value.filter(|v| !v.is_empty()) else {
            return;
        };
        let settings = &mut self.details_runtime.settings;
        settings.error = None;
        settings.draft_external_directory = Some(value.clone());
        settings.syncing_inputs = true;
        sync_tracked_input(
            &settings.external_directory_input,
            &mut settings.last_external_directory_input_raw,
            &value,
            true,
            cx,
        );
        settings.syncing_inputs = false;
        let meta = self.details_runtime.metadata.as_ref();
        self.commit_details_patch(
            game.info.name,
            meta.and_then(|m| m.proton.clone()).unwrap_or_default(),
            meta.and_then(|m| m.executable.clone()).unwrap_or_default(),
            self.details_runtime.settings.draft.clone(),
            Some("Diretório atualizado."),
            Some(value),
            cx,
        );
    }
    fn pick_external_directory(&mut self, cx: &mut Context<Self>) {
        let prompt = self.i18n.section("gameInfo", "gameDirectory");
        self.prompt_details_path(
            true,
            prompt,
            |s, value, cx| s.save_external_directory(Some(value), cx),
            cx,
        );
    }
}
