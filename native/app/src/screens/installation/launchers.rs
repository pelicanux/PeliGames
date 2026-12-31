//! The launchers that can be installed instead of a file.
use super::*;
use crate::widgets::{button, hint};

/// The room that the panel needs for the names of the launchers beside its title.
const NAMED: f32 = 1040.;

const LAUNCHERS: [(&str, &str); 3] =
    [("ubisoft-connect", "Ubisoft Connect"), ("ea-app", "EA app"), ("battle-net", "Battle.net")];

impl Shell {
    pub(super) fn installation_launchers(&self, room: f32, cx: &mut Context<Self>) -> Div {
        let scale = self.preferences.scale;
        let busy = self.installation_busy;
        let named = room >= NAMED * scale;
        let launchers = LAUNCHERS.map(|(id, name)| {
            let installed = self.installed_launchers.has(id);
            let hint = if installed {
                format!("{name}: {}", self.step_text("store_installed"))
            } else {
                format!("{} {name}", self.i18n.section("installAction", "install"))
            };
            let anchor = self.hints.register(id.into(), hint);
            button(cx, id, icon(cx, id).size(px(16.)).text_color(rgb(palette(cx).muted)))
                .debug_selector(move || format!("launcher-{id}"))
                .h(px(30.))
                .px(px(10.))
                .text_size(px(12. * scale))
                .child(hint::anchor(anchor))
                .when(named, |button| button.child(name))
                .when(installed, |button| {
                    let accent = rgb(palette(cx).accent);
                    button.child(icon(cx, "check").size(px(12.)).text_color(accent))
                })
                .on_hover(cx.listener(move |s, over, _, cx| {
                    if *over {
                        s.begin_hint(id, false, cx);
                    } else {
                        s.hints.leave(id);
                    }
                    cx.notify();
                }))
                .when(busy, |button| button.opacity(0.45).cursor_default())
                .when(!busy, |button| {
                    button.on_click(cx.listener(move |s, _, window, cx| {
                        s.hints.dismiss();
                        if id == "battle-net" {
                            s.battle_net.update(cx, |state, cx| state.choose(cx));
                        } else {
                            s.open_launcher_wizard(id, window, cx)
                        }
                    }))
                })
        });
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(7.))
            .child(
                div()
                    .mr(px(3.))
                    .text_size(px(12. * scale))
                    .text_color(rgb(palette(cx).muted))
                    .child(self.step_text("stores")),
            )
            .children(launchers)
    }
}
