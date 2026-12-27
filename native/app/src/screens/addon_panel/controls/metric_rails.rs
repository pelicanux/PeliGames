//! Reorderable metric groups in the MangoHud editor.
use super::*;
use crate::widgets::selection::anchor_tracker;
use std::{cell::Cell, rc::Rc};

pub(super) enum EditorItem {
    Control(Control),
    Metrics(Vec<MetricGroup>),
}

pub(super) struct MetricGroup {
    order: ui::ReorderItem,
    header: Control,
    pills: Vec<Control>,
}

// The installed service sends each heading followed by its pills. Lay out the
// consecutive pairs together so groups and pills each have their own rail.
pub(super) fn editor_items(items: Vec<Control>) -> Vec<EditorItem> {
    let mut items = items.into_iter().peekable();
    let mut rows = Vec::new();
    let mut groups = Vec::new();
    while let Some(mut item) = items.next() {
        if let Control::SettingRow { reorder, .. } = &mut item
            && reorder
                .as_ref()
                .is_some_and(|order| order.action == "profile.move-group")
            && matches!(items.peek(), Some(Control::Inline { controls }) if controls.iter().all(|control| matches!(control, Control::TogglePill { .. })))
        {
            let order = reorder.take().unwrap();
            let Some(Control::Inline { controls: pills }) = items.next() else {
                unreachable!();
            };
            groups.push(MetricGroup {
                order,
                header: item,
                pills,
            });
            continue;
        }
        if !groups.is_empty() {
            rows.push(EditorItem::Metrics(std::mem::take(&mut groups)));
        }
        rows.push(EditorItem::Control(item));
    }
    if !groups.is_empty() {
        rows.push(EditorItem::Metrics(groups));
    }
    rows
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    Vertical,
    Wrapped,
}

type Anchor = Rc<Cell<Bounds<Pixels>>>;

struct Geometry {
    rail: Anchor,
    slots: Vec<Anchor>,
    targets: Vec<Option<String>>,
}

#[derive(Clone)]
struct Payload {
    owner: EntityId,
    order: ui::ReorderItem,
    source: usize,
    geometry: Rc<Geometry>,
    start: Rc<Cell<(Bounds<Pixels>, Point<Pixels>)>>,
}

impl Render for Payload {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The rail paints the original control inside its own clipping bounds.
        div().size(px(0.))
    }
}

pub(in crate::screens::addon_panel) struct Active {
    order: ui::ReorderItem,
    source: usize,
    target: usize,
    target_value: Option<String>,
    position: Point<Pixels>,
    size: Size<Pixels>,
}

impl Active {
    pub(in crate::screens::addon_panel) fn action_id(&self) -> &str {
        &self.order.action
    }

    fn action(&self) -> Option<Action> {
        self.target_value.as_ref().map(|value| Action {
            id: self.order.action.clone(),
            value: Some(format!("{}:{value}", self.order.value)),
        })
    }
}

struct Item {
    order: Option<ui::ReorderItem>,
    element: AnyElement,
    header: Option<AnyElement>,
}

impl Panel {
    pub(super) fn render_metric_groups(
        &mut self,
        groups: &[MetricGroup],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut blocks = Vec::with_capacity(groups.len());
        for group in groups {
            let header = self.control(group.header.clone(), cx);
            let pills = group
                .pills
                .iter()
                .filter_map(|pill| {
                    let Control::TogglePill {
                        id,
                        label,
                        selected,
                        reorder,
                    } = pill
                    else {
                        return None;
                    };
                    Some(Item {
                        order: reorder.clone(),
                        header: None,
                        element: self
                            .metric_pill(
                                id.clone(),
                                label.clone(),
                                *selected,
                                reorder.is_some(),
                                cx,
                            )
                            .into_any_element(),
                    })
                })
                .collect();
            let pills = self.metric_rail(group.order.value.clone(), Axis::Wrapped, pills, cx);
            blocks.push(Item {
                order: Some(group.order.clone()),
                header: Some(header),
                element: pills,
            });
        }
        self.metric_rail("groups".into(), Axis::Vertical, blocks, cx)
    }

    fn metric_rail(
        &self,
        group: String,
        axis: Axis,
        items: Vec<Item>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let slots: Vec<Anchor> = (0..items.len()).map(|_| Rc::default()).collect();
        let geometry = Rc::new(Geometry {
            rail: Rc::default(),
            slots,
            targets: items
                .iter()
                .map(|item| item.order.as_ref().map(|order| order.value.clone()))
                .collect(),
        });
        let owner = cx.entity_id();
        let active = self
            .metric_drag
            .as_ref()
            .filter(|drag| drag.order.group == group);
        let order = active.or_else(|| {
            self.metric_drop
                .as_ref()
                .filter(|drop| drop.order.group == group)
        });
        let mut items: Vec<_> = items.into_iter().enumerate().collect();
        if let Some(order) = order
            && order.source < items.len()
            && order.target < items.len()
        {
            let item = items.remove(order.source);
            items.insert(order.target, item);
        }

        let mut rail = div()
            .id(SharedString::from(format!("native-metric-rail-{group}")))
            .relative()
            .w_full()
            .overflow_hidden()
            .flex()
            .when(axis == Axis::Vertical, |d| d.flex_col())
            .when(axis == Axis::Wrapped, |d| d.flex_wrap().gap(px(8.)))
            .child(anchor_tracker(geometry.rail.clone()))
            .on_drag_move(
                cx.listener(move |panel, event: &DragMoveEvent<Payload>, _, cx| {
                    let payload = event.drag(cx);
                    if payload.owner != owner || payload.order.group != group {
                        return;
                    }
                    let (initial, grab) = payload.start.get();
                    if initial.size.width <= px(0.) || initial.size.height <= px(0.) {
                        return;
                    }
                    let bounds = event.bounds;
                    let mut position = event.event.position - bounds.origin - grab;
                    position.x = if axis == Axis::Vertical {
                        initial.left()
                    } else {
                        position
                            .x
                            .clamp(px(0.), (bounds.size.width - initial.size.width).max(px(0.)))
                    };
                    position.y = position.y.clamp(
                        px(0.),
                        (bounds.size.height - initial.size.height).max(px(0.)),
                    );
                    let desired_center = event.event.position - bounds.origin - grab
                        + point(initial.size.width / 2., initial.size.height / 2.);
                    let center = point(
                        desired_center.x.clamp(px(0.), bounds.size.width),
                        desired_center.y.clamp(px(0.), bounds.size.height),
                    );
                    let slots = &payload.geometry.slots;
                    let rail_origin = payload.geometry.rail.get().origin;
                    let target = slots
                        .iter()
                        .enumerate()
                        .filter(|(index, _)| payload.geometry.targets[*index].is_some())
                        .min_by(|(_, a), (_, b)| {
                            let score = |slot: &Anchor| {
                                let rect = slot.get();
                                let center_y = rect.center().y - rail_origin.y;
                                let vertical = f32::from((center_y - center.y).abs());
                                let horizontal = if axis == Axis::Wrapped {
                                    f32::from((rect.center().x - rail_origin.x - center.x).abs())
                                } else {
                                    0.
                                };
                                (vertical, horizontal)
                            };
                            let a = score(a);
                            let b = score(b);
                            a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
                        })
                        .map(|(index, _)| index)
                        .unwrap_or(payload.source);
                    if panel
                        .metric_drag
                        .as_ref()
                        .is_some_and(|drag| drag.target == target && drag.position == position)
                    {
                        return;
                    }
                    panel.metric_drag = Some(Active {
                        order: payload.order.clone(),
                        source: payload.source,
                        target,
                        target_value: payload.geometry.targets[target]
                            .clone()
                            .filter(|_| target != payload.source),
                        position,
                        size: initial.size,
                    });
                    cx.notify();
                }),
            );
        let mut overlay = None;
        for (index, item) in items {
            let Item {
                order,
                element,
                header,
            } = item;
            let drag = active.filter(|drag| drag.source == index);
            let payload = order
                .filter(|order| drag.is_none() && self.action_enabled(&order.action))
                .map(|order| Payload {
                    owner,
                    order,
                    source: index,
                    geometry: geometry.clone(),
                    start: Rc::default(),
                });
            let anchor = geometry.slots[index].clone();
            let slot_id = SharedString::from(format!("native-metric-slot-{index}"));
            let item = if let Some(header) = header {
                let grip = drag_handle(
                    div()
                        .id("grip")
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(px(20.))
                        .h(px(25.))
                        .child(super::pills::grip(palette(cx))),
                    payload,
                );
                div()
                    .id(slot_id)
                    .relative()
                    .w_full()
                    .flex_shrink_0()
                    // The row above the first group already ends in a line.
                    .when(index > 0, |d| d.border_t_1().border_color(palette(cx).line))
                    .py(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(anchor_tracker(anchor))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(grip)
                            .child(div().flex_1().min_w_0().child(header)),
                    )
                    .child(element)
            } else {
                drag_handle(
                    div()
                        .id(slot_id)
                        .relative()
                        .flex_shrink_0()
                        .child(anchor_tracker(anchor))
                        .child(element),
                    payload,
                )
            };
            if let Some(drag) = drag {
                rail = rail.child(div().flex_shrink_0().w(drag.size.width).h(drag.size.height));
                let colors = palette(cx);
                let panel = crate::screens::details::material::panel_background(colors);
                overlay = Some(
                    div()
                        .absolute()
                        .left(drag.position.x)
                        .top(drag.position.y)
                        .w(drag.size.width)
                        .h(drag.size.height)
                        .bg(rgb(colors.background).blend(panel))
                        .when(axis == Axis::Wrapped, |d| d.rounded_full())
                        .child(item),
                );
            } else {
                rail = rail.child(item);
            }
        }
        rail.children(overlay).into_any_element()
    }

    pub(in crate::screens::addon_panel) fn finish_metric_drag(&mut self, cx: &mut Context<Self>) {
        if let Some(drag) = self.metric_drag.take() {
            if !self.busy
                && let Some(action) = drag.action()
            {
                self.metric_drop = Some(drag);
                self.load(Some(action), cx);
            }
            cx.notify();
        }
    }
}

fn drag_handle(handle: Stateful<Div>, payload: Option<Payload>) -> Stateful<Div> {
    handle.when_some(payload, |handle, payload| {
        handle
            .cursor_grab()
            .on_drag(payload, |payload, _, window, cx| {
                let rail = payload.geometry.rail.get();
                let mut initial = payload.geometry.slots[payload.source].get();
                let grab = window.mouse_position() - initial.origin;
                initial.origin -= rail.origin;
                payload.start.set((initial, grab));
                cx.new(|_| payload.clone())
            })
    })
}
