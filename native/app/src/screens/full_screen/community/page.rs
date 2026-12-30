//! The content of a part of the community, put together before it is drawn: the focus has to know
//! where everything is.
use super::{
    super::metrics::{CONTROL, SECTION},
    *,
};
use crate::{screens::full_screen::layout::TOOLS, widgets::focus_nav::Target};

struct Piece {
    target: Target,
    radius: f32,
    face: AnyElement,
}

pub(super) struct Page {
    pieces: Vec<Piece>,
    /// What cannot be in focus.
    still: Vec<AnyElement>,
    /// What the mouse can press inside a piece, which the focus does not go to.
    spots: Vec<(SharedString, Bounds<Pixels>, AnyElement)>,
    pub height: f32,
}

const GAP: f32 = 16.;
const COLUMN_GAP: f32 = 24.;

impl Page {
    pub fn new(metrics: &Metrics) -> Self {
        Self { pieces: vec![], still: vec![], spots: vec![], height: metrics.of(TOOLS) }
    }

    pub fn put(
        &mut self,
        id: impl Into<SharedString>,
        group: &'static str,
        area: Bounds<Pixels>,
        radius: f32,
        face: impl IntoElement,
    ) {
        let target = Target { id: id.into(), group, area };
        self.pieces.push(Piece { target, radius, face: face.into_any_element() });
    }

    pub fn spot(&mut self, id: String, area: Bounds<Pixels>, face: impl IntoElement) {
        self.spots.push((id.into(), area, face.into_any_element()));
    }

    /// Something that is only seen, already in its place.
    pub fn still(&mut self, element: impl IntoElement) {
        self.still.push(element.into_any_element());
    }

    /// Whether there is something besides the tools.
    pub fn has_content(&self) -> bool {
        self.pieces.iter().any(|piece| piece.target.group != "tools")
    }

    pub fn targets(&self) -> Vec<Target> {
        self.pieces.iter().map(|piece| piece.target.clone()).collect()
    }

    /// The places of `count` things in rows of `columns`, under what is already there. `height`
    /// goes from the width of each one to its height.
    pub fn grid(
        &mut self,
        count: usize,
        columns: usize,
        height: impl Fn(f32) -> f32,
        metrics: &Metrics,
    ) -> Vec<Bounds<Pixels>> {
        let gap = metrics.of(GAP);
        let width = (metrics.content_width() - (columns - 1) as f32 * gap) / columns as f32;
        let height = height(width);
        let top = self.height;
        self.height += count.div_ceil(columns) as f32 * (height + gap);
        let place = |index: usize| {
            let left = metrics.of(MARGIN) + (index % columns) as f32 * (width + gap);
            let top = top + (index / columns) as f32 * (height + gap);
            Bounds::new(point(px(left), px(top)), size(px(width), px(height)))
        };
        (0..count).map(place).collect()
    }

    /// The place of something in the column in the middle, under what is already there.
    pub fn column(&mut self, width: f32, height: f32, metrics: &Metrics) -> Bounds<Pixels> {
        let width = metrics.of(width).min(metrics.content_width());
        let place = Bounds::new(
            point(px((metrics.width - width) / 2.), px(self.height)),
            size(px(width), metrics.px(height)),
        );
        self.height += metrics.of(height + COLUMN_GAP);
        place
    }

    pub fn heading(&mut self, label: String, metrics: &Metrics) {
        let heading = div()
            .absolute()
            .left(metrics.px(MARGIN))
            .top(px(self.height) + metrics.px(4.))
            .text_size(metrics.px(SECTION))
            .font_weight(FontWeight::BOLD)
            .child(label);
        self.still(heading);
        self.height += metrics.of(44.);
    }

    /// A line of explanation under a heading.
    pub fn text(&mut self, text: String, metrics: &Metrics, cx: &App) {
        let line = div()
            .absolute()
            .left(metrics.px(MARGIN))
            .top(px(self.height) - metrics.px(6.))
            .w(px(metrics.content_width()))
            .child(note(text, metrics, cx));
        self.still(line);
        self.height += metrics.of(28.);
    }

    /// Says why there is nothing, with what can be done about it.
    pub fn message(
        &mut self,
        text: &'static str,
        button: Option<(&'static str, &'static str, String)>,
        screen: &FullScreen,
        metrics: &Metrics,
        cx: &App,
    ) {
        let colors = palette(cx);
        let top = self.height + metrics.of(110.);
        let message = div()
            .debug_selector(move || format!("full-screen-community-{text}"))
            .absolute()
            .top(px(top))
            .left_0()
            .w_full()
            .flex()
            .justify_center()
            .text_center()
            .text_color(rgb(colors.muted))
            .child(div().max_w(metrics.px(620.)).child(screen.text(text, cx)));
        self.still(message);
        if let Some((id, icon, label)) = button {
            let width = metrics.of(300.);
            let area = Bounds::new(
                point(px((metrics.width - width) / 2.), px(top) + metrics.px(72.)),
                size(px(width), metrics.px(CONTROL)),
            );
            let face = plate(false, metrics, cx)
                .justify_center()
                .child(icon_colored(icon, rgb(colors.text)).size(metrics.px(22.)))
                .child(label);
            self.put(id, "message", area, RADIUS, face);
        }
    }

    pub fn draw(
        self,
        screen: &FullScreen,
        metrics: &Metrics,
        cx: &mut Context<FullScreen>,
    ) -> Vec<AnyElement> {
        let accent = Hsla::from(rgb(palette(cx).accent));
        let pieces = self.pieces.into_iter().map(|Piece { target, radius, face }| {
            let lit = !screen.covered() && screen.library.nav.is(&target.id);
            let piece = screen.target(target.id, target.area, lit, radius, face, metrics, cx);
            piece.into_any_element()
        });
        let mut drawn: Vec<_> = self.still.into_iter().chain(pieces).collect();
        drawn.extend(self.spots.into_iter().map(|(id, area, face)| {
            let (pressed, selector) = (id.clone(), id.to_string());
            div()
                .id(id)
                .debug_selector(move || selector)
                .occlude()
                .absolute()
                .left(area.left())
                .top(area.top())
                .w(area.size.width)
                .h(area.size.height)
                .rounded(metrics.px(8.))
                .cursor_pointer()
                .hover(|d| d.bg(accent.opacity(0.14)))
                .active(|d| d.bg(accent.opacity(0.26)))
                .child(face)
                .on_click(cx.listener(move |s, _, _, cx| s.press_spot(&pressed, cx)))
                .into_any_element()
        }));
        drawn
    }
}
