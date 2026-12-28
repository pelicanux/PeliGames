//! Compact headings, notices and status strips used in add-on setup panels.
use super::*;

impl Panel {
    pub(super) fn render_icon_heading(
        &mut self, glyph: String, title: String, subtitle: String,
        actions: Vec<Control>, cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let mut heading = div().w_full().min_w_0().flex().items_center().gap(px(9.))
            .child(crate::widgets::icons::icon_colored(&glyph, accent).size(px(18.)).flex_shrink_0())
            .child(div().min_w_0().flex_1().flex().flex_col().gap(px(3.))
                .child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(title))
                .when(!subtitle.is_empty(), |d| d.child(div().text_size(px(12.)).text_color(rgb(p.muted)).child(subtitle))));
        for control in actions {
            heading = heading.child(self.control(control, cx));
        }
        heading.into_any_element()
    }

    pub(super) fn render_accent_note(&self, glyph: String, text: String, cx: &App) -> AnyElement {
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        div().my(px(4.)).w_full().min_w_0().rounded(px(8.))
            .border_l_2().border_color(accent.opacity(0.7)).bg(accent.opacity(0.08))
            .px(px(10.)).py(px(8.)).flex().items_center().gap(px(8.))
            .when(!glyph.is_empty(), |d| d.child(crate::widgets::icons::icon_colored(&glyph, accent).size(px(15.)).flex_shrink_0()))
            .child(div().flex_1().min_w_0().text_size(px(12.)).line_height(relative(1.45)).child(text))
            .into_any_element()
    }

    pub(super) fn render_status_strip(
        &mut self, badge: String, detail: String, success: bool, color: Option<Hsla>,
        actions: Vec<Control>, cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let success = success.then(|| rgb(if p.light { 0x08795e } else { 0x7bcdb4 }).into());
        let color = success.or(color);
        let line = color.map_or(p.line.into(), |color| color.opacity(0.4));
        let tint = color.unwrap_or(rgb(p.muted).into());
        let mut strip = div().flex().w_full().min_w_0().flex_wrap().items_center().gap(px(8.))
            .child(div().rounded(px(5.)).border_1().border_color(line)
                .px(px(6.)).py(px(3.)).text_size(px(11.)).text_color(tint).child(badge))
            .child(div().flex_1().min_w_0().text_size(px(12.)).text_color(rgb(p.muted)).child(detail));
        for action in actions {
            strip = strip.child(self.control(action, cx));
        }
        strip.into_any_element()
    }
}
