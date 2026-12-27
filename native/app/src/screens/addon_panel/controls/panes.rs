//! Two columns that scroll on their own, each under a part that stays in view.
use super::*;

/// Narrower content puts everything in one column.
const STACK_WIDTH: f32 = 640.;
const GAP: f32 = 12.;
const PADDING: f32 = 12.;
/// What a page usually shows above and below the columns.
const PAGE_CHROME: f32 = 250.;

/// A column that ends in its only list.
pub(super) struct Pane {
    pinned: Vec<Control>,
    list: String,
    max_height: u16,
    items: Vec<Control>,
}

/// Splits both columns, or gives them back when one does not end in its only list.
pub(super) fn panes(
    left: Vec<Control>,
    right: Vec<Control>,
) -> Result<(Pane, Pane), (Vec<Control>, Vec<Control>)> {
    let ends_in_list = |column: &[Control]| {
        let lists = column
            .iter()
            .filter(|c| matches!(c, Control::ScrollList { .. }));
        lists.count() == 1 && matches!(column.last(), Some(Control::ScrollList { .. }))
    };
    if !ends_in_list(&left) || !ends_in_list(&right) {
        return Err((left, right));
    }
    let pane = |mut column: Vec<Control>| match column.pop() {
        Some(Control::ScrollList {
            id,
            max_height,
            items,
        }) => Pane {
            pinned: column,
            list: id,
            max_height,
            items,
        },
        _ => unreachable!("the column ends in a list"),
    };
    Ok((pane(left), pane(right)))
}

impl Panel {
    pub(super) fn render_panes(
        &mut self,
        left: Pane,
        right: Pane,
        left_percent: u8,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let panel_width = f32::from(self.bounds.get().size.width);
        let content = panel_width
            - self.navigation_width(panel_width)
            - 2. * self.panel_padding(panel_width <= 640.);
        let available = f32::from(self.viewport_height) - PAGE_CHROME;
        let max_height = f32::from(left.max_height.max(right.max_height));
        let row = div().w_full().min_w_0().py(px(6.)).flex().gap(px(GAP));
        if panel_width > 0. && content <= STACK_WIDTH {
            let mut column = left;
            column.pinned.extend(right.pinned);
            column.items.extend(right.items);
            // Both fixed parts are above the list here.
            let height = available.clamp(680., max_height.max(680.));
            return row
                .child(self.render_pane(column, 1., content, height, cx))
                .into_any_element();
        }
        let height = available.clamp(540., max_height.max(540.));
        let share = f32::from(left_percent) / 100.;
        let left = self.render_pane(left, share, (content - GAP) * share, height, cx);
        let share = 1. - share;
        let right = self.render_pane(right, share, (content - GAP) * share, height, cx);
        row.child(left).child(right).into_any_element()
    }

    fn render_pane(
        &mut self,
        pane: Pane,
        share: f32,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = palette(cx);
        let selector = format!("native-pane-{}", pane.list);
        let was_compact = std::mem::replace(&mut self.compact_fields, true);
        let pinned: Vec<_> = pane
            .pinned
            .into_iter()
            .map(|control| {
                let control = match control {
                    Control::PositionPreview {
                        id,
                        hint,
                        positions,
                        frame,
                        actions,
                        footer,
                        status,
                    } => {
                        let room = width - 2. * PADDING - 2.;
                        self.position_preview(
                            id,
                            hint,
                            positions,
                            frame,
                            actions,
                            footer,
                            status,
                            Some(room),
                            cx,
                        )
                    }
                    control => self.control(control, cx),
                };
                div().flex_none().min_w_0().child(control)
            })
            .collect();
        self.compact_fields = was_compact;
        div()
            .debug_selector(move || selector)
            .flex_basis(relative(share))
            .flex_grow()
            .min_w_0()
            .h(px(height))
            .p(px(PADDING))
            .rounded(px(14.))
            .border_1()
            .border_color(p.line)
            .bg(p.card)
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(pinned)
            .child(div().flex_none().h(px(1.)).bg(p.line))
            .child(self.render_scroll_list(pane.list, None, pane.items, cx))
    }
}
