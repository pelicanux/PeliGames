//! The folder of a game that left the library: use its files or start over.
use super::{
    super::{Assistant, look::Look},
    Dialog,
};
use crate::widgets::{
    dialog::form::{Frame, action, modal_with_width},
    icons, palette,
};
use gpui::{prelude::*, *};
use peligames_desktop::pelinstall::RemovedDestination;
use std::path::Path;

pub(in crate::pelinstall) struct Reuse {
    removed: RemovedDestination,
    acknowledged: bool,
    busy: bool,
    error: Option<String>,
}

impl Assistant {
    pub(in crate::pelinstall) fn ask_reuse(
        &mut self,
        removed: RemovedDestination,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let reuse = Reuse {
            removed,
            acknowledged: false,
            busy: false,
            error: None,
        };
        self.show_dialog(Dialog::Reuse(reuse), window, cx);
    }

    fn cancel_reuse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(&self.dialogs.open, Some(Dialog::Reuse(reuse)) if !reuse.busy) {
            self.busy = false;
            self.dismiss(window, cx);
        }
    }

    fn accept_reuse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss(window, cx);
        self.start(window, cx);
    }

    fn recreate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::Reuse(reuse)) = self.dialogs.open.as_mut() else {
            return;
        };
        if reuse.busy || !reuse.acknowledged {
            return;
        }
        reuse.busy = true;
        reuse.error = None;
        let removed = reuse.removed.clone();
        let file = self.file.clone();
        self.run(
            window,
            cx,
            move |services, home| {
                services
                    .recreate_destination(home, &removed, Path::new(&file))
                    .map(|()| removed.directory)
            },
            |assistant, recreated, window, cx| match recreated {
                Ok(directory) => {
                    assistant.location.track(directory);
                    assistant.accept_reuse(window, cx);
                }
                Err(error) => {
                    if let Some(Dialog::Reuse(reuse)) = assistant.dialogs.open.as_mut() {
                        reuse.busy = false;
                        reuse.error = Some(error);
                    }
                }
            },
        );
        cx.notify();
    }

    pub(super) fn reuse_layer(
        &self,
        reuse: &Reuse,
        look: Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text = |key| self.i18n.section("removed-prefix-notice", key);
        let colors = palette(cx);
        let removed = &reuse.removed;
        let file = Path::new(&self.file);
        let refusal = removed.reset_refusal.clone().or_else(|| {
            (file.starts_with(&removed.directory) || file.starts_with(&removed.prefix))
                .then(|| text("executable_inside"))
        });
        let locked = reuse.busy || refusal.is_some();
        let small = move |content: SharedString| {
            div()
                .text_size(look.rem(0.75))
                .line_height(relative(1.5))
                .text_color(rgb(colors.muted))
                .child(content)
        };
        let path = |path: &Path| small(path.to_string_lossy().into_owned().into());
        let checkbox = div()
            .mt(px(2.))
            .size(px(15.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(if reuse.acknowledged {
                colors.accent
            } else {
                colors.muted
            }))
            .when(reuse.acknowledged, |checkbox| {
                checkbox
                    .bg(rgb(colors.accent))
                    .child(icons::icon_colored("check", rgb(0x08101c)).size(px(11.)))
            });
        let acknowledge = look
            .control(div().id("installer-acknowledge"), locked, 0.5)
            .debug_selector(|| "installer-acknowledge".into())
            .flex()
            .items_start()
            .gap(px(8.))
            .text_size(look.rem(0.75))
            .line_height(relative(1.5))
            .font_weight(FontWeight::MEDIUM)
            .child(checkbox)
            .child(div().flex_1().min_w_0().child(text("acknowledge")))
            .when(!locked, |label| {
                label.on_click(cx.listener(|assistant, _, _, cx| {
                    if let Some(Dialog::Reuse(reuse)) = assistant.dialogs.open.as_mut() {
                        reuse.acknowledged ^= true;
                        cx.notify();
                    }
                }))
            });
        let body = div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(small(
                text("removed").replace("{name}", &removed.name).into(),
            ))
            .child(
                div()
                    .text_size(look.rem(0.8125))
                    .child(text("prefix"))
                    .child(path(&removed.prefix).mt(px(5.))),
            )
            .child(
                div()
                    .p(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(rgba(0xa0b1cc29))
                    .bg(rgba(0xa0b1cc0a))
                    .child(small(text("explanation").into()))
                    .child(path(&removed.directory))
                    .child(acknowledge),
            )
            .children(refusal.map(|refusal| small(refusal.into())))
            .children(reuse.error.clone().map(|error| {
                div()
                    .text_size(look.rem(0.8125))
                    .text_color(rgb(look.error))
                    .child(error)
            }));
        let busy = reuse.busy;
        let unready = locked || !reuse.acknowledged;
        let actions = div()
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(px(8.))
            .child(
                action(
                    cx,
                    "installer-reuse-cancel",
                    "",
                    text("cancel"),
                    false,
                    busy,
                )
                .on_click(
                    cx.listener(|assistant, _, window, cx| assistant.cancel_reuse(window, cx)),
                ),
            )
            .child(
                action(cx, "installer-reuse", "", text("reuse"), false, busy).when(
                    !busy,
                    |button| {
                        button.on_click(cx.listener(|assistant, _, window, cx| {
                            assistant.accept_reuse(window, cx)
                        }))
                    },
                ),
            )
            .child(
                action(
                    cx,
                    "installer-recreate",
                    "",
                    text(if busy { "recreating" } else { "recreate" }),
                    false,
                    unready,
                )
                .border_color(rgba(0xf8717166))
                .bg(rgba(0xf871711f))
                .text_color(rgb(0xf87171))
                .when(!unready, |button| {
                    button.on_click(
                        cx.listener(|assistant, _, window, cx| assistant.recreate(window, cx)),
                    )
                }),
            );
        let frame = Frame {
            id: "installer-reuse-dialog",
            close_id: "installer-reuse-close",
            icon: "folder",
            top: px(0.),
            title: text("title"),
            focus: &self.dialogs.frame,
            material: &self.dialogs.material,
            busy,
            scroll_body: true,
        };
        modal_with_width(cx, frame, body, actions, Self::cancel_reuse, px(600.))
    }
}
