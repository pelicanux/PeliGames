//! Determinate transfer progress and an animated track for work with no known total.
use super::*;
use crate::screens::addon_panel::transfer::{self, Report, Transfer};
use crate::widgets::{icons::loading_ring, progress_ring::progress_ring};

/// Of the ring beside a button, which is as tall as the button.
const RING: f32 = 30.;
/// In a page narrower than this, the progress goes below the button.
const BESIDE: f32 = 420.;

impl Panel {
    /// Progress beside the button that started the running job, or the place in the queue of one
    /// that waits for it.
    pub(super) fn render_button_progress(&mut self, id: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
        let request = self.request.as_ref().filter(|request| request.job)?;
        let p = palette(cx);
        if request.id.as_deref() != Some(id) {
            let waiting = self.queued_actions.iter().any(|queued| queued.action.id == id);
            return waiting.then(|| {
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.muted))
                    .child(self.label("Na fila", "Waiting"))
                    .into_any_element()
            });
        }
        if self.has_own_progress() {
            return None;
        }
        self.progress_beside_button = true;
        let percent = self.progress.as_ref().and_then(Transfer::percent);
        let speed = self.progress.as_ref().and_then(Transfer::speed);
        let ring = match percent {
            Some(percent) => progress_ring(percent, RING, rgb(p.accent)),
            None => loading_ring(cx, px(RING), self.reduce_motion || p.performance),
        };
        let numbers = percent.map(|percent| format!("{percent}%"));
        let speed = speed.map(|speed| format!("{}/s", format_transfer_bytes(speed as f64)));
        let numbers: Vec<_> = numbers.into_iter().chain(speed).collect();
        let selector = format!("native-progress-{id}");
        Some(
            div()
                .debug_selector(move || selector)
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(9.))
                .child(ring)
                .child(
                    div()
                        .flex_shrink_0()
                        .max_w(px(340.))
                        .flex()
                        .flex_col()
                        .text_size(px(11.5))
                        .line_height(relative(1.3))
                        .when(!numbers.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.accent))
                                    .child(numbers.join(" · ")),
                            )
                        })
                        .child(div().truncate().text_color(rgb(p.muted)).child(self.progress_text())),
                )
                .children(self.render_cancel_download(cx))
                .into_any_element(),
        )
    }

    pub(super) fn progress_fits_beside(&self) -> bool {
        self.content_width() >= BESIDE
    }

    /// The phase, with how much has arrived.
    fn progress_text(&self) -> String {
        let portuguese = self.context.language.starts_with("pt");
        let empty = Report::default();
        let report = self.progress.as_ref().map_or(&empty, Transfer::report);
        let phase = transfer::phase(&report.phase, portuguese);
        let size = |bytes: u64| format_transfer_bytes(bytes as f64);
        match report.total {
            Some(total) => format!("{phase} · {} / {}", size(report.done), size(total)),
            None if report.done > 0 => format!("{phase} · {}", size(report.done)),
            None => phase.into(),
        }
    }

    /// At the end of the page, for a job whose button is not on it.
    pub(in crate::screens::addon_panel) fn render_page_progress(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let report = self.progress.as_ref().map(Transfer::report);
        let fraction = report.and_then(|report| {
            Some((report.done as f32 / report.total?.max(1) as f32).clamp(0., 1.))
        });
        div()
            .debug_selector(|| "native-page-progress".into())
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(div().text_size(px(12.)).text_color(rgb(p.muted)).child(self.progress_text()))
            .children(self.render_cancel_download(cx))
            .children(fraction.map(|fraction| {
                div().h(px(4.)).rounded(px(2.)).bg(p.line).child(
                    div().h_full().w(relative(fraction)).rounded(px(2.)).bg(rgb(p.accent)),
                )
            }))
            .into_any_element()
    }

    fn render_cancel_download(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.cancel_mangohud_download.then(|| {
            button_frame(cx, "native-cancel-mangohud-download")
                .child(self.label("Cancelar download", "Cancel download"))
                .on_click(cx.listener(|s, _, _, cx| {
                    if s.cancel_mangohud_download {
                        s.cancel_mangohud_download = false;
                        let _ = s.host.monitoring_cancel();
                        cx.notify();
                    }
                }))
                .into_any_element()
        })
    }

    pub(in crate::screens::addon_panel) fn render_nexus_install_progress(&self, cx: &App) -> AnyElement {
        let Some(Report { phase, done, total }) = self.progress.as_ref().map(Transfer::report) else {
            return self.render_progress(self.label("Preparando instalação…", "Preparing installation…"), String::new(), 0, 0, cx);
        };
        let label = match phase.as_str() {
            "extract" => self.label("Extraindo arquivos", "Extracting files"),
            "copy" => self.label("Aplicando arquivos", "Applying files"),
            "link" => self.label("Atualizando arquivos do jogo", "Updating game files"),
            _ => self.label("Instalando…", "Installing…"),
        };
        let detail = total.map(|total| format!("{done}/{total} {}", self.label("arquivos", "files"))).unwrap_or_default();
        self.render_progress(label, detail, *done, total.unwrap_or(0), cx)
    }

    pub(in crate::screens::addon_panel) fn render_progress(
        &self,
        label: String,
        detail: String,
        current: u64,
        total: u64,
        cx: &App,
    ) -> AnyElement {
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let animate = !self.reduce_motion && !p.performance;
        let epoch = self.nav_epoch;
        let mut track = div()
            .h(px(6.))
            .w_full()
            .rounded(px(3.))
            .overflow_hidden()
            .bg(p.line);
        if total > 0 {
            let fraction = (current as f64 / total as f64).clamp(0., 1.) as f32;
            track = track.child(
                div().h_full().w(relative(fraction)).rounded(px(3.)).bg(accent),
            );
        } else {
            track = track.child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        if !window.content_mask().bounds.intersects(&bounds) {
                            return;
                        }
                        let phase = if animate {
                            window.request_animation_frame();
                            let cycle = (epoch.elapsed().as_secs_f32() / 1.4).fract();
                            (1. - (cycle * std::f32::consts::TAU).cos()) * 0.5
                        } else {
                            0.5
                        };
                        let width = bounds.size.width * 0.28;
                        let offset = (bounds.size.width - width) * phase;
                        let segment = Bounds::new(
                            bounds.origin + point(offset, px(0.)),
                            size(width, bounds.size.height),
                        );
                        window.paint_quad(quad(
                            segment,
                            px(3.),
                            accent.opacity(0.75),
                            px(0.),
                            transparent_black(),
                            BorderStyle::Solid,
                        ));
                    },
                )
                .size_full(),
            );
        }
        div()
            .py(px(4.))
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.))
            .when(!label.is_empty(), |d| {
                d.child(div().text_size(px(12.)).font_weight(FontWeight::MEDIUM).child(label))
            })
            .child(track)
            .when(!detail.is_empty(), |d| {
                d.child(div().text_size(px(12.)).text_color(rgb(p.muted)).child(detail))
            })
            .into_any_element()
    }
}
