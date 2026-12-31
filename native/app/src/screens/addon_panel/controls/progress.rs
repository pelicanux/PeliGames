//! Determinate transfer progress and an animated track for work with no known total.
use super::*;
use crate::screens::addon_panel::{
    job::Stop,
    transfer::{self, Report, Transfer},
};

impl Panel {
    /// The phase, with how much has arrived.
    fn progress_text(&self) -> String {
        let portuguese = self.context.language.starts_with("pt");
        let empty = Report::default();
        let report = self.progress.as_ref().map_or(&empty, Transfer::report);
        let phase = transfer::phase(&report.phase, portuguese);
        let size = |amount: u64| if report.counts_files() { amount.to_string() } else { transfer::size(amount, portuguese) };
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
            .children(self.render_stop_button(cx))
            .children(fraction.map(|fraction| {
                div().h(px(4.)).rounded(px(2.)).bg(p.line).child(
                    div().h_full().w(relative(fraction)).rounded(px(2.)).bg(rgb(p.accent)),
                )
            }))
            .into_any_element()
    }

    fn render_stop_button(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        matches!(self.stop, Stop::Possible(_)).then(|| {
            button_frame(cx, "native-stop-job")
                .child(self.label("Cancelar", "Cancel"))
                .on_click(cx.listener(|s, _, _, cx| s.stop_job(cx)))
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
                    move |bounds, (), window, cx| {
                        if !window.content_mask().bounds.intersects(&bounds) {
                            return;
                        }
                        let phase = if animate {
                            window.request_slow_frame(bounds, cx);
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
