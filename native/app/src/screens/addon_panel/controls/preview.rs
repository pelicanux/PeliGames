use super::*;
use std::sync::{Arc, OnceLock};

impl Panel {
    /// `room` is the width of a column that shows the preview above its list; with enough
    /// of it, the text and buttons go beside the picture and leave more height to the list.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn position_preview(
        &mut self,
        id: String,
        hint: String,
        positions: Vec<ui::Choice>,
        mut frame: ui::PreviewFrame,
        actions: Vec<Control>,
        footer: Vec<Control>,
        status: String,
        room: Option<f32>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let hover_id = id.clone();
        let show = self.preview_hover.as_ref() == Some(&id);
        let enabled = self.action_enabled(&id);
        for pending in self.pending_ranges.values() {
            pending.preview(&mut frame);
        }
        if let Some(drag) = &self.range_drag {
            drag.preview(&mut frame);
        }
        let position = positions
            .iter()
            .find(|choice| choice.value == frame.position)
            .map(|choice| choice.label.clone())
            .unwrap_or_default();
        let mut zones = div().absolute().inset_0().flex().flex_wrap();
        for choice in positions {
            let mut zone = div().w(relative(1. / 3.)).h(relative(1. / 3.)).p(px(3.));
            if !choice.value.is_empty() {
                let action_id = id.clone();
                let selected = choice.value == frame.position;
                zone = zone.child(
                    div()
                        .id(SharedString::from(format!(
                            "native-preview-{id}-{}",
                            choice.value
                        )))
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(7.))
                        .when(enabled, |d| d.cursor_pointer())
                        .when(show, |d| {
                            d.text_size(px(10.))
                                .text_color(white())
                                .bg(if selected {
                                    rgba(0x10131d99)
                                } else {
                                    rgba(0x10131d40)
                                })
                                .hover(|d| d.bg(rgba(0x10131dbb)))
                                .child(choice.label)
                        })
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if enabled {
                                s.load(
                                    Some(Action {
                                        id: action_id.clone(),
                                        value: Some(choice.value.clone()),
                                    }),
                                    cx,
                                );
                            }
                        })),
                );
            }
            zones = zones.child(zone);
        }
        let footer_actions: Vec<_> = actions
            .into_iter()
            .map(|item| self.control(item, cx))
            .collect();
        let footer: Vec<_> = footer
            .into_iter()
            .map(|item| self.control(item, cx))
            .collect();
        let beside = room.filter(|room| *room >= 460.).map(|room| (room * 0.56).min(340.));
        let stage_height = match (beside, room) {
            (Some(width), _) => width * 9. / 16.,
            (None, Some(room)) => (room * 9. / 16.).clamp(120., 190.),
            (None, None) => self.preview_height(),
        };
        let heading = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(8.))
            .gap_y(px(2.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.label("Prévia", "Preview")),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(p.muted))
                    .child(hint),
            );
        let selector = format!("native-preview-stage-{id}");
        let picture = div()
            .id(SharedString::from(format!("native-preview-hover-{id}")))
            .debug_selector(move || selector)
            .relative()
            .when_some(beside.or(room), |d, width| d.w(px(width)).flex_none())
            .on_hover(cx.listener(move |s, over: &bool, _, cx| {
                let was_hovered = s.preview_hover.as_ref() == Some(&hover_id);
                if *over != was_hovered {
                    s.preview_hover = over.then(|| hover_id.clone());
                    cx.notify();
                }
            }))
            .child(stage(&frame, false, stage_height))
            .child(zones);
        let place = div()
            .flex()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.muted))
                    .child(format!("{}: {position}", self.label("Posição", "Position"))),
            )
            .children(footer_actions);
        let has_footer = !footer.is_empty() || !status.is_empty();
        let footer = div()
            .border_t_1()
            .border_color(p.line)
            .pt(px(if beside.is_some() { 6. } else { 9. }))
            .flex()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap(px(7.))
            .children(footer)
            .when(!status.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .px(px(8.))
                        .py(px(4.))
                        .rounded_full()
                        .border_1()
                        .border_color(p.line)
                        .text_color(rgb(p.muted))
                        .text_size(px(11.))
                        .child(div().size(px(6.)).rounded_full().bg(rgb(0x49ca87)))
                        .child(status),
                )
            });
        let card = div().min_w_0().w_full().flex();
        if beside.is_some() {
            let details = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(6.))
                .child(heading)
                .child(place)
                .when(has_footer, |d| d.child(footer));
            card.gap(px(14.)).child(picture).child(details)
        } else {
            card.flex_col()
                .gap(px(9.))
                .child(heading)
                .child(picture)
                .child(place)
                .when(has_footer, |d| d.child(footer))
        }
        .into_any_element()
    }

    /// Height of the picture outside a column that tells its own width.
    fn preview_height(&self) -> f32 {
        let panel_width = f32::from(self.bounds.get().size.width);
        let content_width = panel_width
            - self.navigation_width(panel_width)
            - 2. * self.panel_padding(panel_width <= 640.);
        if panel_width > 720. {
            ((content_width - 16.) * 0.42 - 30.).max(150.) * 9. / 16.
        } else {
            205.
        }
    }

    pub(super) fn preview_grid(
        &mut self,
        id: String,
        styles: Vec<ui::PreviewStyle>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let enabled = self.action_enabled(&id);
        let mut grid = div().w_full().flex().flex_wrap().gap(px(8.));
        for style in styles {
            let action_id = id.clone();
            grid = grid.child(
                div()
                    .id(SharedString::from(format!(
                        "native-preview-style-{id}-{}",
                        style.value
                    )))
                    .flex_grow()
                    .flex_basis(px(83.))
                    .min_w(px(72.))
                    .p(px(7.))
                    .bg(p.card)
                    .rounded(px(14.))
                    .border_1()
                    .border_color(if style.selected {
                        rgb(p.accent)
                    } else {
                        p.line
                    })
                    .when(enabled, |d| d.cursor_pointer().hover(|d| d.bg(p.card2)))
                    .child(stage(&style.frame, true, 62.))
                    .child(
                        div()
                            .mt(px(6.))
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(style.label),
                    )
                    .child(
                        div()
                            .mt(px(2.))
                            .text_size(px(11.))
                            .text_color(rgb(p.muted))
                            .child(style.description),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if enabled {
                            s.load(
                                Some(Action {
                                    id: action_id.clone(),
                                    value: Some(style.value.clone()),
                                }),
                                cx,
                            );
                        }
                    })),
            );
        }
        grid.into_any_element()
    }
}

fn stage(frame: &ui::PreviewFrame, small: bool, height: f32) -> Div {
    let (v, h) = frame.position.split_once('-').unwrap_or(("top", "left"));
    let font = (if small { 6.3 } else { 9. }) * frame.font_scale;
    let mut hud = div()
        .relative()
        .left(px(frame.offset_x * if small { 0.08 } else { 0.18 }))
        .top(px(frame.offset_y * if small { 0.08 } else { 0.18 }))
        .max_w_full()
        .px(px(font * 0.55))
        .py(px(font * 0.4))
        .bg(Hsla::from(rgb(frame.background_color)).opacity(frame.background_opacity))
        .rounded(px(frame.radius * if small { 0.24 } else { 0.5 }))
        .opacity(frame.opacity)
        .text_size(px(font))
        .line_height(px(font * 1.15))
        .font_weight(FontWeight::SEMIBOLD)
        .flex()
        .gap(px(if frame.horizontal { font * 0.55 } else { font * 0.16 }))
        .when(frame.horizontal, |d| d.flex_wrap())
        .when(!frame.horizontal, |d| d.flex_col());
    for line in &frame.lines {
        hud = hud.child(
            div()
                .flex()
                .gap(px(font * 0.75))
                .child(div().text_color(rgb(line.color)).child(line.label.clone()))
                .child(div().text_color(rgb(0xffffff)).child(line.value.clone())),
        );
    }
    if let Some(color) = frame.graph_color {
        hud = hud.child(frame_graph(color, small));
    }
    div()
        .relative()
        .w_full()
        .h(px(height))
        .rounded(px(if small { 8. } else { 13. }))
        .overflow_hidden()
        .child(crate::widgets::background::rounded_layer(
            scene(),
            if small { 8. } else { 13. },
        ))
        .child(
            div()
                .absolute()
                .inset_0()
                .p(px(if small { 3. } else { 5. }))
                .flex()
                .when(v == "bottom", |d| d.items_end())
                .when(v == "middle", |d| d.items_center())
                .when(v == "top", |d| d.items_start())
                .when(h == "center", |d| d.justify_center())
                .when(h == "right", |d| d.justify_end())
                .child(hud),
        )
}

fn frame_graph(color: u32, small: bool) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let mut path = PathBuilder::stroke(px(if small { 1. } else { 1.6 }));
            for (i, point_y) in [
                8., 7., 10., 6., 8., 6., 12., 9., 10., 5., 9., 8., 13., 11., 7., 10., 6., 7.,
            ]
            .into_iter()
            .enumerate()
            {
                let p = point(
                    bounds.left() + bounds.size.width * (i as f32 / 17.),
                    bounds.top() + bounds.size.height * (point_y / 15.),
                );
                if i == 0 {
                    path.move_to(p);
                } else {
                    path.line_to(p);
                }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(color));
            }
        },
    )
    .w_full()
    .min_w(px(if small { 30. } else { 77. }))
    .h(px(if small { 6. } else { 9. }))
}

fn lerp(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0., 1.))
}
fn scene() -> Arc<RenderImage> {
    static SCENE: OnceLock<Arc<RenderImage>> = OnceLock::new();
    SCENE.get_or_init(build_scene).clone()
}

fn build_scene() -> Arc<RenderImage> {
    let mut pixels = image::RgbaImage::new(512, 288);
    for (x, y, pixel) in pixels.enumerate_pixels_mut() {
        let x = x as f32 / 511.;
        let y = y as f32 / 287.;
        let sky = if y < 0.38 {
            lerp([255., 154., 107.], [201., 86., 122.], y / 0.38)
        } else if y < 0.62 {
            lerp([201., 86., 122.], [75., 47., 107.], (y - 0.38) / 0.24)
        } else {
            lerp([75., 47., 107.], [24., 20., 43.], (y - 0.62) / 0.38)
        };
        // CSS angles project onto the actual 16:9 box, including its aspect ratio.
        let projection = |angle: f32| {
            let a = angle.to_radians();
            0.5 + ((x - 0.5) * 512. * a.sin() - (y - 0.5) * 288. * a.cos())
                / (512. * a.sin().abs() + 288. * a.cos().abs())
        };
        let mut c = sky;
        let g = projection(195.);
        if g > 0.58 {
            c = lerp([39., 58., 79.], [20., 33., 49.], (g - 0.582) / 0.418);
        }
        let g = projection(170.);
        if g > 0.52 {
            c = lerp([29., 42., 58.], [13., 22., 34.], (g - 0.522) / 0.478);
        }
        let distance = (((x - 0.70) / 0.60).powi(2) + ((y - 0.28) / 0.40).powi(2)).sqrt();
        let alpha = 0.75 * (1. - distance / 0.60).clamp(0., 1.);
        c = lerp(c, [255., 210., 140.], alpha);
        *pixel = image::Rgba([
            c[2].round() as u8,
            c[1].round() as u8,
            c[0].round() as u8,
            255,
        ]);
    }
    Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
        pixels
    )]))
}
