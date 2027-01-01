//! PeliRunProfile: exports the game's profile and shows its command in the popup or in an add-on
//! panel. Another launcher's configuration is never written.
mod instructions;
#[cfg(all(test, feature = "ui-tests"))]
mod tests;

use super::*;
use crate::{
    screens::addon_panel::{HostSlot, Panel},
    widgets::{dialog::form, typography},
};
use instructions::{Instructions, RefreshFailed, Request};
use peligames_desktop::details_settings::PeliRunExport;

const TEXTS: &str = "ui-peli-run-profile";

#[derive(Default)]
pub(crate) struct State {
    /// Export started by the options card. A replaced state discards its result.
    preparing: Option<Arc<()>>,
    popup: Option<Popup>,
}

struct Popup {
    view: Entity<Instructions>,
    focus: FocusHandle,
    material: dialog::Material,
}

impl Shell {
    pub(super) fn pelirun_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = palette(cx);
        let preparing = self.details_runtime.pelirun.preparing.is_some();
        let disabled = preparing || self.details_runtime.settings.busy;
        let label = self.i18n.section(
            TEXTS,
            if preparing { "preparing" } else { "use_in_another_launcher" },
        );
        div()
            .w_full()
            .min_w_0()
            .py(px(16.))
            .border_t_1()
            .border_color(colors.line)
            .font_family(typography::BODY)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(14.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.))
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(
                        div()
                            .text_size(px(14. * colors.text_scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("PeliRun"),
                    )
                    .child(
                        div()
                            .text_size(px(12. * colors.text_scale))
                            .line_height(relative(1.5))
                            .text_color(rgb(colors.muted))
                            .child(self.i18n.section(
                                TEXTS,
                                "use_this_profile_in_another_launcher_settings_saved_here_apply_on_the_next_game_launch",
                            )),
                    ),
            )
            .child(
                settings_state::details_mini_btn(cx, "opts-pelirun-btn", label, false, disabled)
                    .debug_selector(|| "opts-pelirun-btn".into())
                    .track_focus(&self.detail_control("opts-pelirun-btn", cx))
                    .tab_index(0)
                    .when(!disabled, |button| {
                        button.on_click(
                            cx.listener(|shell, _, _, cx| shell.open_pelirun_popup(cx)),
                        )
                    }),
            )
            .into_any_element()
    }

    fn pelirun_request(&self) -> Option<Request> {
        Some(Request {
            host: self.services.clone(),
            sources: self.library_sources.clone(),
            game: self.details_runtime.selected.clone()?,
        })
    }

    /// The instructions of an exported profile. Refresh failures become notifications.
    fn pelirun_instructions(
        &self,
        request: Request,
        export: PeliRunExport,
        inline: bool,
        cx: &mut Context<Self>,
    ) -> Entity<Instructions> {
        let texts = self.i18n.section_texts(TEXTS);
        let view = cx.new(|cx| Instructions::new(request, export, texts, inline, cx));
        cx.subscribe(&view, |shell, _, RefreshFailed(error), cx| {
            shell.pelirun_failed(error.clone(), cx);
        })
        .detach();
        view
    }

    fn pelirun_failed(&mut self, error: String, cx: &mut Context<Self>) {
        self.push_notice("error", Some("PeliRun"), error, None, cx);
    }

    /// The popup only opens over a ready profile; until then the card reports the progress.
    pub(super) fn open_pelirun_popup(&mut self, cx: &mut Context<Self>) {
        if self.details_runtime.pelirun.preparing.is_some() || self.details_runtime.settings.busy {
            return;
        }
        let Some(request) = self.pelirun_request() else {
            return;
        };
        let token = Arc::new(());
        self.details_runtime.pelirun.preparing = Some(token.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let export = request.clone();
            let result = cx
                .background_executor()
                .spawn(async move { export.export() })
                .await;
            let _ = this.update(cx, |shell, cx| {
                let state = &mut shell.details_runtime.pelirun;
                let current = state
                    .preparing
                    .as_ref()
                    .is_some_and(|preparing| Arc::ptr_eq(preparing, &token));
                if current {
                    state.preparing = None;
                }
                match result {
                    Ok(export) if current => {
                        let popup = Popup {
                            view: shell.pelirun_instructions(request, export, false, cx),
                            focus: cx.focus_handle(),
                            material: Default::default(),
                        };
                        shell.details_runtime.pelirun.popup = Some(popup);
                    }
                    Ok(_) => {}
                    Err(error) => shell.pelirun_failed(error, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// An add-on panel shows the instructions where its button was.
    pub(super) fn show_pelirun_in_panel(
        &mut self,
        panel: &Entity<Panel>,
        control: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(request) = self.pelirun_request() else {
            return;
        };
        let control = control.to_owned();
        let preparing = HostSlot::Pending(self.i18n.section(TEXTS, "preparing"));
        panel.update(cx, |panel, cx| {
            panel.set_host_slot(&control, Some(preparing), cx);
        });
        let panel = panel.downgrade();
        cx.spawn(async move |this, cx| {
            let export = request.clone();
            let result = cx
                .background_executor()
                .spawn(async move { export.export() })
                .await;
            let _ = this.update(cx, |shell, cx| {
                let slot = match result {
                    Ok(export) => {
                        let view = shell.pelirun_instructions(request, export, true, cx);
                        Some(HostSlot::Content(view.into()))
                    }
                    Err(error) => {
                        shell.pelirun_failed(error, cx);
                        None
                    }
                };
                let _ = panel.update(cx, |panel, cx| panel.set_host_slot(&control, slot, cx));
            });
        })
        .detach();
    }

    pub(super) fn close_pelirun_popup(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.details_runtime.pelirun.popup.take().is_none() {
            return false;
        }
        if let Some(focus) = self.details_runtime.controls.borrow().get("opts-pelirun-btn") {
            window.focus(focus);
        }
        cx.notify();
        true
    }

    pub(super) fn pelirun_popup_layer(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let popup = self.details_runtime.pelirun.popup.as_ref()?;
        if !popup.focus.contains_focused(window, cx) {
            window.focus(&popup.focus);
        }
        let title = format!("PeliRun · {}", popup.view.read(cx).export.id);
        let top = px(crate::screens::titlebar::height(cx));
        Some(form::modal_with_width(
            cx,
            form::Frame {
                id: "details-pelirun-modal",
                close_id: "pelirun-close",
                icon: "hub-puzzle",
                top,
                title,
                focus: &popup.focus,
                material: &popup.material,
                busy: false,
                scroll_body: true,
            },
            div().child(popup.view.clone()),
            None,
            |shell, window, cx| {
                shell.close_pelirun_popup(window, cx);
            },
            px(800.),
        ))
    }
}
