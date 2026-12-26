use super::*;
use gpui::{Bounds, PathBuilder, SvgSize, canvas, fill, point, size};
use peligames_addon_kit::native_ui::{Comparison, ComparisonMetric, StatusTone};
use std::{fmt::Write, sync::Arc};

const SERIES: [u32; 2] = [0x64b5f6, 0xfb923c];

impl Panel {
    pub(super) fn render_comparison(
        &mut self,
        comparison: Comparison,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let comparison = Arc::new(comparison);
        let p = palette(cx);
        let mode = self.control((*comparison.mode).clone(), cx);
        let export_label = self.label("Salvar comparação", "Save comparison");
        let report = comparison.clone();
        let enabled = comparison.export;
        let export = button_frame(cx, "benchmark-save-png")
            .when(!enabled, |d| d.opacity(0.45))
            .when(enabled, |d| d.hover(|d| d.bg(p.card)))
            .child(icon(cx, "download").size(px(14.)))
            .child(export_label)
            .on_click(cx.listener(move |this, _, _, cx| {
                if enabled {
                    this.save_comparison(report.clone(), cx);
                }
            }));
        let mut actions = div().flex().flex_wrap().items_center().gap(px(8.));
        for action in &comparison.actions {
            actions = actions.child(self.control(action.clone(), cx));
        }
        let width = f32::from(self.bounds.get().size.width);
        let stack = width > 0. && width - self.navigation_width(width) < 700.;
        let mut pickers = div().flex().gap(px(14.)).when(stack, |d| d.flex_col());
        for picker in &comparison.pickers {
            let mut column = div().flex_1().min_w_0().flex().flex_col().gap(px(4.));
            for control in picker {
                column = column.child(self.control(control.clone(), cx));
            }
            pickers = pickers.child(column);
        }
        let contents = if comparison.metrics.is_empty() {
            None
        } else if comparison.detailed {
            Some(self.detailed_comparison(&comparison, cx))
        } else {
            let columns = [
                self.label("Métrica", "Metric"),
                format!("A · {}", comparison.labels[0]),
                format!("B · {}", comparison.labels[1]),
                self.label("Diferença em B", "Difference in B"),
            ];
            Some(
                div()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(p.line)
                    .overflow_hidden()
                    .child(
                        comparison_row(
                            columns,
                            [
                                rgb(p.muted).into(),
                                rgb(series_color(0, p.light)).into(),
                                rgb(series_color(1, p.light)).into(),
                                rgb(p.muted).into(),
                            ],
                        )
                        .font_weight(FontWeight::SEMIBOLD)
                        .bg(p.card),
                    )
                    .children(comparison.metrics.iter().map(|metric| {
                        comparison_row(
                            [
                                metric.label.clone(),
                                value(metric, 0),
                                value(metric, 1),
                                metric.difference.clone(),
                            ],
                            [
                                rgb(p.text).into(),
                                rgb(series_color(0, p.light)).into(),
                                rgb(series_color(1, p.light)).into(),
                                tone(metric, rgb(p.muted).into()),
                            ],
                        )
                        .border_t_1()
                        .border_color(p.line)
                    }))
                    .into_any_element(),
            )
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(comparison.title.clone()),
                    )
                    .child(mode),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.muted))
                    .child(comparison.hint.clone()),
            )
            .child(actions.child(export))
            .when(!comparison.notice.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(p.muted))
                        .child(comparison.notice.clone()),
                )
            })
            .child(pickers)
            .when_some(contents, |d, content| d.child(content))
            .into_any_element()
    }

    fn detailed_comparison(
        &mut self,
        comparison: &Comparison,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let mut previous_group = "";
        let rows = comparison.metrics.iter().map(|metric| {
            let new_group = metric.group != previous_group;
            previous_group = &metric.group;
            let max = metric.values.iter().flatten().copied().fold(0.0, f64::max);
            let bar = |index: usize| {
                let amount = metric.values[index]
                    .filter(|_| max > 0.)
                    .map_or(0., |v| (v / max) as f32);
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .when(index == 0, |d| d.text_right())
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(series_color(index, p.light)))
                            .child(value(metric, index)),
                    )
                    .child(
                        div()
                            .h(px(7.))
                            .flex()
                            .rounded_full()
                            .bg(p.card)
                            .when(index == 0, |d| d.justify_end())
                            .child(
                                div()
                                    .w(relative(amount))
                                    .h_full()
                                    .rounded_full()
                                    .bg(rgb(SERIES[index])),
                            ),
                    )
            };
            div()
                .when(new_group, |d| {
                    d.child(
                        div()
                            .text_color(rgb(p.muted))
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .pt(px(12.))
                            .pb(px(6.))
                            .child(metric.group.clone()),
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .py(px(8.))
                        .border_t_1()
                        .border_color(p.line)
                        .child(bar(0))
                        .child(
                            div()
                                .w(relative(0.34))
                                .text_center()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(metric.label.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(rgb(p.muted))
                                        .child(metric.description.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(tone(metric, rgb(p.muted).into()))
                                        .child(metric.difference.clone()),
                                ),
                        )
                        .child(bar(1)),
                )
        });
        let cards = comparison
            .metrics
            .iter()
            .filter(|m| m.summary)
            .map(|metric| {
                div()
                    .flex_1()
                    .min_w_0()
                    .p(px(12.))
                    .rounded(px(10.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.line)
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(p.muted))
                            .child(metric.label.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_color(rgb(series_color(0, p.light)))
                                    .child(value(metric, 0)),
                            )
                            .child(div().text_color(rgb(p.muted)).child("→"))
                            .child(
                                div()
                                    .text_color(rgb(series_color(1, p.light)))
                                    .child(value(metric, 1)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(tone(metric, rgb(p.muted).into()))
                            .child(metric.difference.clone()),
                    )
            });
        let chart_title = self.label("Estabilidade dos quadros", "Frame consistency");
        let chart_hint = self.label("Progresso da gravação", "Recording progress");
        let readout = self.comparison_hover.map(|position| {
            let samples = |index: usize| {
                let series = &comparison.samples[index];
                let index = (position * series.len().saturating_sub(1) + 50) / 100;
                series
                    .get(index)
                    .map_or_else(|| "—".into(), |value| format!("{value:.1} ms"))
            };
            format!("{position}%  ·  A: {}  ·  B: {}", samples(0), samples(1))
        });
        let legend = div()
            .flex()
            .gap(px(14.))
            .children(comparison.labels.iter().enumerate().map(|(index, label)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().size(px(8.)).rounded_full().bg(rgb(SERIES[index])))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(series_color(index, p.light)))
                            .child(format!("{} · {label}", ['A', 'B'][index])),
                    )
            }));
        let has_chart = comparison.samples.iter().any(|series| series.len() >= 2);
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(div().flex().gap(px(10.)).children(cards))
            .child(
                div()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(p.line)
                    .p(px(12.))
                    .child(legend)
                    .children(rows),
            )
            .when(has_chart, |d| {
                d.child(
                    div()
                        .rounded(px(12.))
                        .border_1()
                        .border_color(p.line)
                        .p(px(12.))
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .child(chart_title)
                                .child(div().text_color(rgb(p.muted)).child("ms")),
                        )
                        .child(chart(
                            comparison.samples.clone(),
                            p.line.into(),
                            rgb(p.muted).into(),
                            self.comparison_hover,
                            cx,
                        ))
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .text_size(px(11.))
                                .text_color(rgb(p.muted))
                                .child("0%")
                                .child(chart_hint)
                                .child("100%"),
                        )
                        .when_some(readout, |d, text| {
                            d.child(div().text_center().text_size(px(12.)).child(text))
                        }),
                )
            })
            .into_any_element()
    }

    fn save_comparison(&mut self, report: Arc<Comparison>, cx: &mut Context<Self>) {
        let directory = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_default();
        let destination = cx.prompt_for_new_path(&directory, Some("comparacao-benchmarks.png"));
        let renderer = cx.svg_renderer().clone();
        let heading = [
            self.label("Métrica", "Metric"),
            self.label("Diferença", "Difference"),
        ];
        let failed = self.label("Falha ao salvar a comparação", "Could not save comparison");
        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let result = match destination.await {
                Ok(Ok(Some(path))) => {
                    executor
                        .spawn(async move {
                            let svg = report_svg(&report, heading);
                            let pixmap = renderer
                                .render_pixmap(svg.as_bytes(), SvgSize::ScaleFactor(2.))
                                .map_err(|error| error.to_string())?;
                            let png = pixmap.encode_png().map_err(|error| error.to_string())?;
                            std::fs::write(path, png).map_err(|error| error.to_string())
                        })
                        .await
                }
                Ok(Ok(None)) => return,
                Ok(Err(error)) => Err(error.to_string()),
                Err(_) => return,
            };
            if let Err(error) = result {
                let _ = this.update(cx, |panel, cx| {
                    panel.error = Some(format!("{failed}: {error}"));
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

fn comparison_row(columns: [String; 4], colors: [Hsla; 4]) -> Div {
    div()
        .flex()
        .items_center()
        .px(px(12.))
        .py(px(9.))
        .gap(px(6.))
        .text_size(px(12.))
        .children(
            columns
                .into_iter()
                .zip(colors)
                .enumerate()
                .map(|(index, (text, color))| {
                    div()
                        .w(relative([0.31, 0.18, 0.18, 0.31][index]))
                        .min_w_0()
                        .text_color(color)
                        .child(text)
                }),
        )
}

fn value(metric: &ComparisonMetric, index: usize) -> String {
    match metric.values[index] {
        Some(value) if metric.unit.is_empty() => format!("{value:.0}"),
        Some(value) => format!("{value:.1} {}", metric.unit),
        None => "—".into(),
    }
}

fn tone(metric: &ComparisonMetric, fallback: Hsla) -> Hsla {
    match metric.tone {
        StatusTone::Success => rgb(0x45cf8a).into(),
        StatusTone::Danger => rgb(0xf17777).into(),
        _ => fallback,
    }
}

fn chart_max(samples: &[Vec<f64>; 2]) -> f64 {
    let maximum = samples.iter().flatten().copied().fold(0., f64::max);
    ((maximum / 5.).ceil() * 5.).max(5.)
}

fn series_color(index: usize, light: bool) -> u32 {
    if light {
        [0x1267ad, 0x9a450e][index]
    } else {
        SERIES[index]
    }
}

fn chart(
    samples: [Vec<f64>; 2],
    grid_color: Hsla,
    tick_color: Hsla,
    hover: Option<usize>,
    cx: &mut Context<Panel>,
) -> impl IntoElement {
    let max = chart_max(&samples);
    let ticks = div()
        .w(px(34.))
        .h_full()
        .flex()
        .flex_col()
        .justify_between()
        .text_color(tick_color)
        .text_size(px(10.))
        .children(
            (0..=4)
                .rev()
                .map(|tick| div().child(format!("{:.0}", tick as f64 / 4. * max))),
        );
    let plot = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let top = bounds.top() + px(4.);
            let height = bounds.size.height - px(8.);
            for step in 0..=4 {
                let y = top + height * (step as f32 / 4.);
                window.paint_quad(fill(
                    Bounds::new(point(bounds.left(), y), size(bounds.size.width, px(1.))),
                    grid_color,
                ));
            }
            if let Some(position) = hover {
                let x = bounds.left() + bounds.size.width * (position as f32 / 100.);
                window.paint_quad(fill(
                    Bounds::new(point(x, top), size(px(1.), height)),
                    tick_color,
                ));
            }
            for (series, color) in samples.iter().zip(SERIES) {
                if series.len() < 2 {
                    continue;
                }
                let mut path = PathBuilder::stroke(px(1.6));
                for (i, sample) in series.iter().enumerate() {
                    let x =
                        bounds.left() + bounds.size.width * (i as f32 / (series.len() - 1) as f32);
                    let y = top + height * (1. - (sample / max) as f32);
                    if i == 0 {
                        path.move_to(point(x, y));
                    } else {
                        path.line_to(point(x, y));
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(color));
                }
            }
        },
    )
    .w_full()
    .h_full();
    let bounds: Rc<Cell<Bounds<Pixels>>> = Default::default();
    let anchor = crate::widgets::selection::anchor_tracker(bounds.clone());
    let hitbox = div()
        .id("benchmark-chart")
        .relative()
        .flex_1()
        .min_w_0()
        .child(plot)
        .child(anchor)
        .on_mouse_move(cx.listener(move |panel, event: &MouseMoveEvent, _, cx| {
            let area = bounds.get();
            if area.size.width > px(0.) && area.contains(&event.position) {
                let position =
                    f32::from(event.position.x - area.left()) / f32::from(area.size.width);
                let next = Some((position * 100.).round() as usize);
                if panel.comparison_hover != next {
                    panel.comparison_hover = next;
                    cx.notify();
                }
            }
        }))
        .on_hover(cx.listener(|panel, hovered: &bool, _, cx| {
            if !hovered && panel.comparison_hover.take().is_some() {
                cx.notify();
            }
        }));
    div().flex().h(px(180.)).child(ticks).child(hitbox)
}

fn report_svg(report: &Comparison, headings: [String; 2]) -> String {
    let chart_y = 158 + report.metrics.len() * 28;
    let height = chart_y + 186;
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="{height}" viewBox="0 0 1024 {height}"><rect width="1024" height="{height}" fill="#13151c"/><g font-family="DejaVu Sans" fill="#eef0f5">"##
    );
    svg_text(&mut svg, 28, 38, 22, "#eef0f5", &report.title);
    for (index, x) in [350, 565].into_iter().enumerate() {
        let color = format!("#{:06x}", SERIES[index]);
        svg_text(&mut svg, x, 76, 14, &color, &report.labels[index]);
        svg_text(
            &mut svg,
            x,
            94,
            10,
            "#a9adbc",
            &truncate(&report.recordings[index], 31),
        );
    }
    svg_text(&mut svg, 28, 76, 14, "#a9adbc", &headings[0]);
    svg_text(&mut svg, 780, 76, 14, "#a9adbc", &headings[1]);
    for (index, metric) in report.metrics.iter().enumerate() {
        let y = 126 + index * 28;
        if index % 2 == 0 {
            let _ = write!(
                svg,
                r##"<rect x="20" y="{}" width="984" height="28" rx="4" fill="#1c1f29"/>"##,
                y - 18
            );
        }
        svg_text(&mut svg, 28, y, 12, "#eef0f5", &metric.label);
        svg_text(&mut svg, 350, y, 12, "#eef0f5", &value(metric, 0));
        svg_text(&mut svg, 565, y, 12, "#eef0f5", &value(metric, 1));
        svg_text(&mut svg, 780, y, 12, "#a9adbc", &metric.difference);
    }
    let max = chart_max(&report.samples);
    for i in 0..=4 {
        let y = chart_y + i * 36;
        let _ = write!(svg, r##"<path d="M 62 {y} H 996" stroke="#2a2d37"/>"##);
        svg_text(
            &mut svg,
            26,
            y + 4,
            10,
            "#a9adbc",
            &format!("{:.0}", (4 - i) as f64 * max / 4.),
        );
    }
    for (series, color) in report.samples.iter().zip(SERIES) {
        if series.len() < 2 {
            continue;
        }
        let _ = write!(svg, r#"<polyline fill="none" stroke="#);
        let _ = write!(svg, "\"#{color:06x}\" stroke-width=\"2\" points=\"");
        for (i, sample) in series.iter().enumerate() {
            let x = 62. + 934. * i as f64 / (series.len() - 1) as f64;
            let y = chart_y as f64 + 144. * (1. - sample / max);
            let _ = write!(svg, "{x:.2},{y:.2} ");
        }
        svg.push_str("\"/>");
    }
    svg.push_str("</g></svg>");
    svg
}

fn svg_text(svg: &mut String, x: usize, y: usize, size: usize, color: &str, text: &str) {
    let escaped = text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let _ = write!(
        svg,
        r#"<text x="{x}" y="{y}" font-size="{size}" fill="{color}">{escaped}</text>"#
    );
}

fn truncate(value: &str, length: usize) -> String {
    let mut chars = value.chars();
    let mut clipped: String = chars.by_ref().take(length).collect();
    if chars.next().is_some() {
        clipped.push('…');
    }
    clipped
}
