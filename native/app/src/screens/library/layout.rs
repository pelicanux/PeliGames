//! Geometry from modern.css: auto-fill/minmax, rem scale and container query.
pub(super) fn grid_columns(width: f32, scale: f32, cover_scale: f32) -> usize {
    let minimum = (150. * scale * cover_scale).min(width);
    let gap = 16. * scale;
    ((width + gap) / (minimum + gap)).floor().max(1.) as usize
}
#[cfg(test)]
pub(super) fn cover_width(width: f32, scale: f32, cover_scale: f32) -> f32 {
    let columns = grid_columns(width, scale, cover_scale) as f32;
    let gap = 16. * scale;
    (width - (columns - 1.) * gap) / columns
}
pub(super) fn recent_columns(width: f32, main_width: f32, scale: f32) -> usize {
    let content = (width - 4.).max(1.);
    let columns = if main_width > 950. { 4. } else { 2. };
    let gap = 14. * scale;
    let pitch = (((content + gap) / columns) * scale - gap).clamp(1., content);
    ((content + gap) / (pitch + gap)).floor().max(1.) as usize
}
#[cfg(test)]
pub(super) fn recent_width(width: f32, main_width: f32, scale: f32) -> f32 {
    // @container library-workspace is on modern-main, before scroll padding;
    // the grid's percentage widths exclude its own 2px horizontal padding.
    let content = (width - 4.).max(1.);
    let count = recent_columns(width, main_width, scale) as f32;
    let gap = 14. * scale;
    (content - (count - 1.) * gap) / count
}
/// Floor row item width safely for Taffy's pixel rounding (`enable_rounding`) so
/// fractional cover sizes can never push the last column onto the next row.
pub(super) fn fit_row_item_width(available: f32, columns: usize, gap: f32) -> f32 {
    if columns <= 1 {
        return available.floor().max(1.);
    }
    let c = columns as f32;
    let rounded_gap = gap.round();
    let usable = (available.floor() - 1.).max(c);
    ((usable - (c - 1.) * rounded_gap) / c).floor().max(1.)
}
#[cfg(test)]
mod tests {
    #[test]
    fn cover_sizes_follow_original_rem_grid_and_user_percentage() {
        for (width, scale, cover_scale, expected) in [
            (1000., 1., 1., 153.33333),
            (1000., 0.8, 1., 131.88571),
            (1000., 1., 1.5, 238.),
            (100., 1.5, 1.5, 100.),
        ] {
            assert!((super::cover_width(width, scale, cover_scale) - expected).abs() < 0.001);
        }
    }
    #[test]
    fn recents_use_main_container_breakpoint_before_scroll_padding() {
        assert_eq!(super::recent_width(920., 968., 1.), 218.5);
        assert_eq!(super::recent_width(902., 950., 1.), 442.);
        assert_eq!(super::recent_width(1000., 1048., 1.), 238.5);
    }
    #[test]
    fn fitted_row_widths_never_wrap_under_taffy_rounding() {
        for grid_width in [858.0f32, 900., 1014., 1042., 1280., 1440.] {
            for scale in [0.8f32, 1.0, 1.25] {
                for cover_scale in [0.8f32, 1.0, 1.3] {
                    let cols = super::grid_columns(grid_width, scale, cover_scale);
                    let gap = 16. * scale;
                    let w = super::fit_row_item_width(grid_width, cols, gap);
                    let total = w.round() * cols as f32 + gap.round() * (cols as f32 - 1.);
                    assert!(
                        total <= grid_width.floor(),
                        "wrapped at w={grid_width} cols={cols} item={w} gap={gap}: {total} > {}",
                        grid_width.floor()
                    );
                }
            }
        }
    }
}
