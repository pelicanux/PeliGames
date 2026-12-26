//! Drag and keyboard ordering shared by sortable settings, pills and item rows.
use super::*;

const AUTOSCROLL_EDGE: f32 = 36.;
const AUTOSCROLL_STEP: f32 = 16.;

#[derive(Clone)]
pub(super) struct SortDrag {
    source: ui::ReorderItem,
    label: String,
}

impl Render for SortDrag {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        div()
            .px(px(10.))
            .py(px(6.))
            .rounded_full()
            .bg(p.card)
            .border_1()
            .border_color(p.line)
            .child(self.label.clone())
    }
}

/// Item row under the pointer during a drag, and which half of it.
#[derive(Clone, PartialEq)]
pub(in crate::screens::addon_panel) struct RowDrop {
    action: String,
    value: String,
    after: bool,
}

fn same_list(a: &ui::ReorderItem, b: &ui::ReorderItem) -> bool {
    a.action == b.action && a.group == b.group
}

impl Panel {
    pub(super) fn sortable(
        &self,
        item: Stateful<Div>,
        order: Option<ui::ReorderItem>,
        label: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let Some(target) = order.filter(|_| !self.busy) else {
            return item;
        };
        let drag = SortDrag {
            source: target.clone(),
            label,
        };
        item.on_drag(drag, |drag, _, _, cx| cx.new(|_| drag.clone()))
            .on_drop(cx.listener(move |panel, drag: &SortDrag, _, cx| {
                if same_list(&drag.source, &target) && drag.source.value != target.value {
                    panel.load(
                        Some(Action {
                            id: target.action.clone(),
                            value: Some(format!("{}:{}", drag.source.value, target.value)),
                        }),
                        cx,
                    );
                }
            }))
    }

    fn can_reorder(&self, target: &ui::ReorderItem) -> bool {
        !self.busy() && !self.action_pending(&target.action)
    }

    /// An item row that is dropped before or after another one, or moved one
    /// position at a time with Alt+arrow while focused.
    pub(super) fn sortable_row(
        &mut self,
        row: Div,
        target: ui::ReorderItem,
        label: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let accent = Hsla::from(rgb(palette(cx).accent));
        let key = format!("{}:{}", target.action, target.value);
        let focus = self
            .control_focus
            .entry(key.clone())
            .or_insert_with(|| cx.focus_handle())
            .clone();
        let selector = format!("native-row-{key}");
        let marker = self
            .row_drop
            .as_ref()
            .filter(|drop| cx.has_active_drag() && drop.action == target.action && drop.value == target.value)
            .map(|drop| drop.after);
        let row = row
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector.clone())
            .relative()
            .track_focus(&focus)
            .tab_index(0)
            .focus(move |d| d.border_color(accent));
        if !self.can_reorder(&target) {
            return row;
        }
        let drag = SortDrag { source: target.clone(), label };
        let (over, keys) = (target.clone(), target.clone());
        row.cursor_grab()
            .on_drag(drag, |drag, _, _, cx| cx.new(|_| drag.clone()))
            .on_drag_move(cx.listener(move |panel, event: &DragMoveEvent<SortDrag>, _, cx| {
                if !same_list(&event.drag(cx).source, &over) {
                    return;
                }
                let mouse = event.event.position;
                let next = event.bounds.contains(&mouse).then(|| RowDrop {
                    action: over.action.clone(),
                    value: over.value.clone(),
                    after: mouse.y > event.bounds.center().y,
                });
                let mine = panel
                    .row_drop
                    .as_ref()
                    .is_some_and(|drop| drop.action == over.action && drop.value == over.value);
                if (next.is_some() || mine) && panel.row_drop != next {
                    panel.row_drop = next;
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(move |panel, drag: &SortDrag, _, cx| {
                let drop = panel.row_drop.take();
                cx.notify();
                let Some(drop) = drop.filter(|drop| {
                    same_list(&drag.source, &target)
                        && drop.action == target.action
                        && drop.value == target.value
                        && drag.source.value != target.value
                }) else {
                    return;
                };
                if panel.can_reorder(&target) {
                    let side = if drop.after { "after" } else { "before" };
                    panel.load(
                        Some(Action {
                            id: target.action.clone(),
                            value: Some(format!("{}:{}:{side}", drag.source.value, target.value)),
                        }),
                        cx,
                    );
                }
            }))
            .on_key_down(cx.listener(move |panel, event: &KeyDownEvent, window, cx| {
                let direction = match event.keystroke.key.as_str() {
                    "up" | "down" if event.keystroke.modifiers.alt && focus.is_focused(window) => {
                        event.keystroke.key.clone()
                    }
                    _ => return,
                };
                cx.stop_propagation();
                if panel.can_reorder(&keys) {
                    panel.load(
                        Some(Action {
                            id: keys.action.clone(),
                            value: Some(format!("{}:{direction}", keys.value)),
                        }),
                        cx,
                    );
                }
            }))
            .when_some(marker, |d, after| {
                d.child(
                    div()
                        .debug_selector(|| "native-row-drop-marker".into())
                        .absolute()
                        .left_0()
                        .right_0()
                        .h(px(2.))
                        .rounded(px(2.))
                        .bg(accent)
                        .shadow(vec![BoxShadow {
                            color: accent.opacity(0.6),
                            offset: point(px(0.), px(0.)),
                            blur_radius: px(8.),
                            spread_radius: px(0.),
                        }])
                        .map(|d| if after { d.bottom(px(-5.)) } else { d.top(px(-5.)) }),
                )
            })
    }

    /// Keep a long list moving while a row is held near its top or bottom edge.
    pub(super) fn autoscroll_rows(
        list: Stateful<Div>,
        items: &[Control],
        scroll: &ScrollHandle,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let Some(rows) = items.iter().find_map(|item| match item {
            Control::Item { reorder, .. } => reorder.clone(),
            _ => None,
        }) else {
            return list;
        };
        let scroll = scroll.clone();
        list.on_drag_move(cx.listener(move |_, event: &DragMoveEvent<SortDrag>, _, cx| {
            if !same_list(&event.drag(cx).source, &rows) {
                return;
            }
            let (mouse, view) = (event.event.position.y, event.bounds);
            let step = if mouse < view.top() + px(AUTOSCROLL_EDGE) {
                AUTOSCROLL_STEP
            } else if mouse > view.bottom() - px(AUTOSCROLL_EDGE) {
                -AUTOSCROLL_STEP
            } else {
                return;
            };
            let offset = scroll.offset();
            let y = (offset.y + px(step)).clamp(-scroll.max_offset().height, px(0.));
            if y != offset.y {
                scroll.set_offset(point(offset.x, y));
                cx.notify();
            }
        }))
    }
}
