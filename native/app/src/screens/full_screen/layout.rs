//! Where everything in the library goes. Covers outside the view are not drawn, so their places
//! are calculated here instead of measured.
use super::{
    carousel::{self, Strip},
    metrics::{CAPTION, MARGIN, Metrics, SECTION},
};
use gpui::{Bounds, Pixels, point, px, size};

const GAP: f32 = 20.;
const COVER: f32 = 180.;
/// Space of a section title, including what separates it from its content.
const HEADING: f32 = 44.;
const SECTION_GAP: f32 = 32.;
/// The row with the search, over everything else.
pub(super) const TOOLS: f32 = 64.;

#[derive(Debug, PartialEq)]
pub(super) struct Layout {
    /// The games played last, unless there are none.
    pub strip: Option<Strip>,
    pub covers: Vec<Bounds<Pixels>>,
    /// Top of the title over the covers, which they only need under the recent games.
    pub games_title: Option<f32>,
    /// Height of a name under its cover.
    pub name_height: f32,
    /// Distance between the tops of two rows of covers.
    pub row: f32,
    pub height: f32,
}

impl Layout {
    pub fn new(metrics: &Metrics, recents: usize, covers: usize) -> Self {
        let (left, gap) = (metrics.of(MARGIN), metrics.of(GAP));
        let width = metrics.content_width();
        let heading = metrics.of(HEADING);
        let tools = metrics.of(TOOLS);
        let strip = (recents > 0).then(|| Strip::new(metrics, recents, tools + heading));
        let games_title =
            strip.map(|_| tools + heading + metrics.of(carousel::HEIGHT + SECTION_GAP));
        let columns = columns(metrics);
        let cell = (width - (columns - 1) as f32 * gap) / columns as f32;
        let cover_height = cell * 1.5;
        let name_height = metrics.of(CAPTION * 1.5 + 8.);
        let row = cover_height + name_height + gap;
        let first = games_title.map_or(tools, |title| title + heading);
        Self {
            strip,
            covers: (0..covers)
                .map(|index| {
                    let origin = point(
                        px(left + (index % columns) as f32 * (cell + gap)),
                        px(first + (index / columns) as f32 * row),
                    );
                    Bounds::new(origin, size(px(cell), px(cover_height)))
                })
                .collect(),
            games_title,
            name_height,
            row,
            height: first + covers.div_ceil(columns) as f32 * row + metrics.of(SECTION),
        }
    }

    /// Whether something at `area` is drawn while the content is scrolled by `scroll`. One row
    /// before and after is ready before it is seen.
    pub fn shows(&self, area: Bounds<Pixels>, scroll: f32, view: f32) -> bool {
        f32::from(area.bottom()) > scroll - self.row
            && f32::from(area.top()) < scroll + view + self.row
    }

    /// The scroll that shows `area` with half a row around it, moving as little as possible.
    pub fn reveal(&self, area: Bounds<Pixels>, scroll: f32, view: f32) -> f32 {
        let (top, bottom) = (f32::from(area.top()), f32::from(area.bottom()));
        let margin = (self.row / 2.).min((view - (bottom - top)) / 2.).max(0.);
        let highest = bottom + margin - view;
        let lowest = top - margin;
        scroll
            .max(highest)
            .min(lowest)
            .clamp(0., (self.height - view).max(0.))
    }
}

fn columns(metrics: &Metrics) -> usize {
    let gap = metrics.of(GAP);
    let columns = (metrics.content_width() + gap) / (metrics.of(COVER) + gap);
    // The rounding of the scale must not cost a column.
    ((columns + 0.001).floor() as usize).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metrics(width: f32, height: f32) -> Metrics {
        Metrics::new(size(px(width), px(height)))
    }

    #[test]
    fn covers_keep_six_columns_on_common_screens_and_never_leave_the_margins() {
        for (width, height, expected) in [
            (1280., 800., 6),
            (1920., 1080., 6),
            (3840., 2160., 6),
            (960., 640., 5),
        ] {
            let metrics = metrics(width, height);
            assert_eq!(columns(&metrics), expected, "{width}x{height}");
            let layout = Layout::new(&metrics, 4, 20);
            for area in &layout.covers {
                assert!(f32::from(area.left()) >= metrics.of(MARGIN) - 0.1);
                assert!(f32::from(area.right()) <= width - metrics.of(MARGIN) + 0.1);
                assert!(f32::from(area.bottom()) <= layout.height);
            }
        }
        let alone = Layout::new(&metrics(1280., 800.), 0, 1);
        assert_eq!(alone.games_title, None, "without recent games the covers go up");
        assert_eq!(f32::from(alone.covers[0].top()), TOOLS);
        let cover = alone.covers[0].size;
        assert_eq!((f32::from(cover.width).round(), f32::from(cover.height).round()), (183., 275.));
    }

    #[test]
    fn the_scroll_follows_the_focus_with_half_a_row_and_stops_at_the_ends() {
        let metrics = metrics(1280., 800.);
        let layout = Layout::new(&metrics, 4, 60);
        let view = metrics.body_height();
        assert_eq!(layout.reveal(layout.strip.unwrap().area(0, 0., 0.), 900., view), 0.);
        let half = layout.row / 2.;
        let area = layout.covers[30];
        let down = layout.reveal(area, 0., view);
        assert!((down + view - f32::from(area.bottom()) - half).abs() < 0.1);
        assert_eq!(layout.reveal(area, down, view), down, "what is in view does not move");
        let up = layout.reveal(area, 5000., view);
        assert!((f32::from(area.top()) - up - half).abs() < 0.1);
        assert_eq!(layout.reveal(layout.covers[59], 0., view), layout.height - view);
    }

    #[test]
    fn only_the_rows_around_the_view_are_drawn() {
        let metrics = metrics(1280., 800.);
        let layout = Layout::new(&metrics, 4, 600);
        let drawn = |scroll| {
            let view = metrics.body_height();
            layout.covers.iter().filter(|area| layout.shows(**area, scroll, view)).count()
        };
        assert!(drawn(0.) <= 24);
        assert!((18..=30).contains(&drawn(10_000.)));
    }
}
