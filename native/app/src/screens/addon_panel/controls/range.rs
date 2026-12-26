use super::*;

#[derive(Clone)]
pub(in crate::screens::addon_panel) struct Range {
    pub id: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub unit: ui::RangeUnit,
    pub preview: Option<ui::RangePreview>,
}

pub(in crate::screens::addon_panel) struct Drag {
    range: Range,
    bounds: Bounds<Pixels>,
    value: f64,
}

impl Drag {
    pub(in crate::screens::addon_panel) fn update(&mut self, point: Pixels) -> bool {
        let width = (f32::from(self.bounds.size.width) - 22.).max(1.);
        let ratio = ((f32::from(point - self.bounds.left()) - 11.) / width).clamp(0., 1.);
        let range = &self.range;
        let raw = f64::from(ratio) * (range.max - range.min);
        let value = (range.min + (raw / range.step).round() * range.step).clamp(range.min, range.max);
        if self.value == value {
            return false;
        }
        self.value = value;
        true
    }

    pub(super) fn preview(&self, frame: &mut ui::PreviewFrame) {
        match self.range.preview {
            Some(ui::RangePreview::Font) if self.range.value > 0. => {
                frame.font_scale *= (self.value / self.range.value) as f32;
            }
            Some(ui::RangePreview::BackgroundOpacity) => {
                frame.background_opacity = self.value as f32
            }
            Some(ui::RangePreview::Corners) => frame.radius = self.value as f32,
            _ => {}
        }
    }
}

pub(super) fn decimal(value: f64) -> String {
    format!("{value:.8}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

impl Panel {
    pub(in crate::screens::addon_panel) fn release_range(
        &mut self,
        position: Pixels,
        cx: &mut Context<Self>,
    ) {
        if let Some(mut drag) = self.range_drag.take() {
            drag.update(position);
            self.commit_range(drag, cx);
        }
    }

    fn commit_range(
        &mut self,
        drag: Drag,
        cx: &mut Context<Self>,
    ) {
        if self.action_enabled(&drag.range.id)
            && (drag.value - drag.range.value).abs() > f64::EPSILON
        {
            let id = drag.range.id.clone();
            let value = decimal(drag.value);
            self.pending_ranges.insert(id.clone(), drag);
            self.load(Some(Action { id, value: Some(value) }), cx);
        }
        cx.notify();
    }

    pub(super) fn render_range(&mut self, range: Range, cx: &mut Context<Self>) -> AnyElement {
        let palette = palette(cx);
        let busy = !self.action_enabled(&range.id);
        let shown = self
            .range_drag
            .as_ref()
            .filter(|drag| drag.range.id == range.id)
            .or_else(|| self.pending_ranges.get(&range.id))
            .map(|drag| drag.value)
            .unwrap_or(range.value);
        let ratio = ((shown - range.min) / (range.max - range.min)).clamp(0., 1.) as f32;
        let display = match range.unit {
            ui::RangeUnit::Number => decimal(shown),
            ui::RangeUnit::Pixels => format!("{}px", decimal(shown)),
            ui::RangeUnit::Percent => format!("{:.0}%", shown * 100.),
        };
        let focus = self
            .control_focus
            .entry(range.id.clone())
            .or_insert_with(|| cx.focus_handle())
            .clone();
        let bounds: Rc<Cell<Bounds<Pixels>>> = Default::default();
        let read_bounds = bounds.clone();
        let click_range = range.clone();
        let selector = format!("native-range-{}", range.id);
        div()
            .flex()
            .items_center()
            .gap(px(16.))
            .child(
                div()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector.clone())
                    .track_focus(&focus)
                    .w(px(210.))
                    .h(px(24.))
                    .relative()
                    .when(!busy, |d| d.cursor_pointer())
                    .child(crate::widgets::selection::anchor_tracker(bounds))
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(px(9.))
                            .h(px(6.))
                            .rounded_full()
                            .bg(rgba(0x8c8ca04d))
                            .child(
                                div()
                                    .w(relative(ratio))
                                    .h_full()
                                    .rounded_full()
                                    .bg(rgb(palette.accent)),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(188. * ratio))
                            .top(px(1.))
                            .size(px(22.))
                            .rounded_full()
                            .bg(white())
                            .shadow_sm(),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |panel, e: &MouseDownEvent, window, cx| {
                            if panel.action_enabled(&click_range.id) {
                                let mut drag = Drag {
                                    range: click_range.clone(),
                                    bounds: read_bounds.get(),
                                    value: click_range.value,
                                };
                                drag.update(e.position.x);
                                panel.range_drag = Some(drag);
                                focus.focus(window);
                                cx.stop_propagation();
                                cx.notify();
                            }
                        }),
                    )
                    .on_key_down(cx.listener(move |panel, event: &KeyDownEvent, _, cx| {
                        let value = match event.keystroke.key.as_str() {
                            "left" | "down" => range.value - range.step,
                            "right" | "up" => range.value + range.step,
                            "home" => range.min,
                            "end" => range.max,
                            _ => return,
                        }
                        .clamp(range.min, range.max);
                        panel.commit_range(
                            Drag {
                                range: range.clone(),
                                bounds: Bounds::default(),
                                value,
                            },
                            cx,
                        );
                        cx.stop_propagation();
                    })),
            )
            .child(
                div()
                    .w(px(46.))
                    .text_right()
                    .text_size(px(13.))
                    .text_color(rgb(palette.muted))
                    .child(display),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_number(
        &self,
        id: String,
        value: Option<f64>,
        min: f64,
        max: f64,
        step: f64,
        field: AnyElement,
        inside_field: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let arrows = [(step, "▴"), (-step, "▾")]
            .into_iter()
            .map(|(delta, glyph)| {
                let id = id.clone();
                let next = (value.unwrap_or(0.) + delta).clamp(min, max);
                let enabled = self.action_enabled(&id)
                    && value.map_or(delta > 0., |value| (next - value).abs() > f64::EPSILON);
                div()
                    .id(SharedString::from(format!("native-step-{id}-{glyph}")))
                    .w(px(if inside_field { 15. } else { 22. }))
                    .h(px(if inside_field { 10. } else { 13. }))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.))
                    .text_color(rgb(if enabled { p.text } else { p.muted }))
                    .when(enabled, |d| d.cursor_pointer().hover(|d| d.bg(p.card2)))
                    .child(glyph)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if enabled {
                            s.load(
                                Some(Action {
                                    id: id.clone(),
                                    value: Some(decimal(next)),
                                }),
                                cx,
                            );
                        }
                    }))
            })
            .collect::<Vec<_>>();
        let arrows = div()
            .rounded(px(4.))
            .border_1()
            .border_color(p.line)
            .flex()
            .flex_col()
            .children(arrows);
        div()
            .relative()
            .w(px(if inside_field { 76. } else { 92. }))
            .flex()
            .items_center()
            .gap(px(4.))
            .child(div().flex_1().min_w_0().child(field))
            .child(arrows.when(inside_field, |d| d.absolute().right(px(5.)).top(px(8.))))
            .into_any_element()
    }
}
