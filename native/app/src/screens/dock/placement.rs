//! Drop targets for moving the entire dock.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct MoveDock;

impl Render for MoveDock {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .p(px(8.))
            .rounded(px(12.))
            .bg(rgb(palette(cx).surface))
            .child(crate::widgets::brand::logo(28.))
    }
}

impl Shell {
    pub(crate) fn dock_placement_zones(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !cx.has_active_drag() {
            self.dock.moving = false;
        }
        if !self.dock.moving || !self.can_drag_dock() {
            return None;
        }
        let accent = Hsla::from(rgb(palette(cx).accent));
        let zones = [
            (Position::Left, self.dock_text("Esquerda", "Left")),
            (Position::Right, self.dock_text("Direita", "Right")),
            (Position::Bottom, self.dock_text("Embaixo", "Bottom")),
        ];
        Some(
            div()
                .absolute()
                .inset_0()
                .children(zones.into_iter().map(|(position, label)| {
                    div()
                        .id(SharedString::from(format!("dock-place-{position:?}")))
                        .absolute()
                        .occlude()
                        .when(position != Position::Bottom, |zone| {
                            zone.top(px(super::super::titlebar::HEIGHT + 8.))
                                .bottom(px(86.))
                                .w(px(90.))
                        })
                        .when(position == Position::Left, |zone| zone.left(px(8.)))
                        .when(position == Position::Right, |zone| zone.right(px(8.)))
                        .when(position == Position::Bottom, |zone| {
                            zone.left(px(106.))
                                .right(px(106.))
                                .bottom(px(8.))
                                .h(px(70.))
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(12.))
                        .border_1()
                        .border_color(accent.opacity(0.58))
                        .bg(rgb(palette(cx).surface))
                        .drag_over::<MoveDock>(move |zone, _, _, _| zone.bg(accent.opacity(0.38)))
                        .child(label)
                        .on_drop(cx.listener(move |s, _: &MoveDock, _, cx| {
                            s.dock.moving = false;
                            s.update_dock(cx, |dock| dock.position = position);
                            s.close_dock_layer();
                            cx.stop_propagation();
                        }))
                }))
                .into_any_element(),
        )
    }
}
