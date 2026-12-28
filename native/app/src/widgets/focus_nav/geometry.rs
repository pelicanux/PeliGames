//! Which target is next in a direction. Knows only rectangles.
use gpui::{Bounds, Pixels, px};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// Rectangles that touch by rounding still count as separate.
const TOLERANCE: Pixels = px(1.);

/// The closest candidate in `direction`: the nearest row first and then the most aligned one.
/// Sideways, only what shares the row counts, so the focus never changes rows by itself.
pub(crate) fn nearest(
    from: Bounds<Pixels>,
    direction: Direction,
    candidates: impl IntoIterator<Item = (usize, Bounds<Pixels>)>,
) -> Option<usize> {
    candidates
        .into_iter()
        .filter_map(|(index, to)| {
            let gap = match direction {
                Direction::Up => from.top() - to.bottom(),
                Direction::Down => to.top() - from.bottom(),
                Direction::Left => from.left() - to.right(),
                Direction::Right => to.left() - from.right(),
            };
            let sideways = matches!(direction, Direction::Left | Direction::Right);
            let same_row = to.top() < from.bottom() && from.top() < to.bottom();
            if gap < -TOLERANCE || (sideways && !same_row) {
                return None;
            }
            let (from, to) = (from.center(), to.center());
            let shift = if sideways { to.y - from.y } else { to.x - from.x };
            Some((index, gap, shift.abs()))
        })
        .min_by(|a, b| a.1.cmp(&b.1).then(a.2.cmp(&b.2)))
        .map(|(index, ..)| index)
}

/// The candidate whose center is closest to the center of `from`.
pub(crate) fn closest(
    from: Bounds<Pixels>,
    candidates: impl IntoIterator<Item = (usize, Bounds<Pixels>)>,
) -> Option<usize> {
    candidates
        .into_iter()
        .map(|(index, to)| (index, (to.center() - from.center()).magnitude()))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::{Direction::*, *};
    use gpui::{point, size};

    /// `count` cells in rows of `columns`.
    fn grid(columns: usize, count: usize) -> Vec<(usize, Bounds<Pixels>)> {
        (0..count)
            .map(|index| {
                let (row, column) = (index / columns, index % columns);
                let origin = point(px(column as f32 * 120.), px(row as f32 * 200.));
                (index, Bounds::new(origin, size(px(100.), px(150.))))
            })
            .collect()
    }

    fn step(cells: &[(usize, Bounds<Pixels>)], from: usize, direction: Direction) -> Option<usize> {
        nearest(cells[from].1, direction, cells.iter().copied())
    }

    #[test]
    fn a_grid_moves_by_one_cell_and_stops_at_the_edges() {
        let cells = grid(4, 12);
        assert_eq!(
            [Up, Down, Left, Right].map(|direction| step(&cells, 5, direction)),
            [Some(1), Some(9), Some(4), Some(6)]
        );
        assert_eq!(step(&cells, 0, Up), None);
        assert_eq!(step(&cells, 0, Left), None);
        assert_eq!(step(&cells, 3, Right), None, "a row does not continue in the next one");
        assert_eq!(step(&cells, 11, Down), None);
    }

    #[test]
    fn an_incomplete_last_row_is_reached_from_every_column() {
        let cells = grid(4, 10);
        assert_eq!(step(&cells, 5, Down), Some(9));
        assert_eq!(step(&cells, 7, Down), Some(9), "the last cell is the closest one");
    }

    #[test]
    fn a_nearer_row_wins_over_a_better_aligned_one() {
        let from = Bounds::new(point(px(0.), px(0.)), size(px(100.), px(50.)));
        let near = Bounds::new(point(px(300.), px(60.)), size(px(100.), px(50.)));
        let aligned = Bounds::new(point(px(0.), px(300.)), size(px(100.), px(50.)));
        assert_eq!(nearest(from, Down, [(0, aligned), (1, near)]), Some(1));
        assert_eq!(closest(from, [(0, aligned), (1, near)]), Some(0));
    }
}
