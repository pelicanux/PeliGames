//! Layout containers: rows, inline strips, responsive split panes, and pill filter bars.
use super::*;

/// Room a list keeps on its right for the scrollbar.
const SCROLLBAR_GUTTER: f32 = 12.;

impl Panel {
    pub(super) fn settings_heading(
        &self,
        title: String,
        hint: String,
        badge: String,
        accent: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let highlight = Hsla::from(rgb(p.accent));
        div()
            .pt(px(if accent { 12. } else { 8. }))
            .pb(px(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when(!badge.is_empty(), |d| {
                        d.child(
                            div()
                                .flex()
                                .size(px(22.))
                                .items_center()
                                .justify_center()
                                .rounded(px(7.))
                                .bg(highlight.opacity(0.15))
                                .text_size(px(12.))
                                .text_color(highlight)
                                .child(badge),
                        )
                    })
                    .text_size(px(if accent { 12. } else { 16. }))
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(accent, |d| d.text_color(highlight))
                    .child(title),
            )
            .when(!hint.is_empty(), |d| {
                d.child(
                    div()
                        .mt(px(4.))
                        .text_size(px(12.))
                        .line_height(relative(1.4))
                        .text_color(rgb(p.muted))
                        .child(hint),
                )
            })
            .into_any_element()
    }

    pub(super) fn render_row(
        &mut self,
        label: String,
        text: String,
        controls: Vec<Control>,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let confirming = controls.iter().any(
            |c| matches!(c, Control::Button { id, .. } | Control::LabeledButton { id, .. } if self.confirmation.as_ref() == Some(id)),
        );
        let all_links =
            !controls.is_empty() && controls.iter().all(|c| matches!(c, Control::Link { .. }));
        // A control that would squeeze the name of its row goes to the line below.
        let wraps = compact && !label.is_empty() && !controls.is_empty();
        let mut actions = if all_links {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_end()
                .when(compact, |d| d.flex_shrink_0())
                .gap(px(10.))
        } else {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_end()
                .gap(px(6.))
                .flex_shrink_0()
                .when(wraps, |d| d.max_w_full())
        };
        for control in controls {
            if confirming && matches!(control, Control::Path { .. }) {
                continue;
            }
            actions = actions.child(self.control(control, cx));
        }
        let mut row = div()
            .when(!compact, |d| {
                d.py(px(11.)).border_b_1().border_color(p.line).flex_wrap()
            })
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .when(wraps, |d| d.flex_wrap().gap_y(px(6.)))
            .child(
                div()
                    .flex_1()
                    .min_w(px(if wraps { 110. } else if compact { 0. } else { 180. }))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .when(!label.is_empty(), |d| d.child(label))
                    .when(!text.is_empty(), |d| {
                        d.child(
                            div()
                                .mt(px(4.))
                                .text_size(px(12.))
                                .font_weight(FontWeight::NORMAL)
                                .line_height(relative(1.5))
                                .text_color(rgb(p.muted))
                                .child(text),
                        )
                    }),
            )
            .child(actions);
        if all_links && !compact {
            row = row.border_b_0().pt(px(14.)).pb(px(4.));
        }
        row.into_any_element()
    }

    pub(super) fn render_inline(
        &mut self,
        controls: Vec<Control>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // A question takes the whole width, which a wrapping row does not measure well: it goes
        // below the other controls.
        let asked = |control: &Control| match control {
            Control::Button { id, .. } | Control::LabeledButton { id, .. } => {
                self.confirmation.as_ref() == Some(id)
            }
            _ => false,
        };
        let (question, controls): (Vec<_>, Vec<_>) = controls.into_iter().partition(asked);
        let has_tiles = controls
            .iter()
            .any(|c| matches!(c, Control::TileGrid { .. }));
        let mut row = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_wrap()
            .when(has_tiles, |d| d.items_start())
            .when(!has_tiles && !self.in_expandable_item, |d| d.items_center())
            .when(self.in_expandable_item, |d| d.items_start().content_start())
            .gap(px(if has_tiles { 10. } else { 8. }));
        let aligns_with_fields = self.in_expandable_item
            && controls.iter().any(|control| matches!(control, Control::Select { label, .. } if !label.is_empty()));
        for control in controls {
            let align_button = aligns_with_fields && matches!(control, Control::Button { .. });
            if let Control::Text { label, .. } = &control
                && label.is_empty()
                && !self.in_expandable_item
            {
                // Give inline copy a usable width before GPUI measures wrapped text.
                // If the row is too narrow, the copy takes its own line.
                row = row.child(
                    div()
                        .flex_1()
                        .flex_basis(px(240.))
                        .min_w_0()
                        .child(self.control(control, cx)),
                );
                continue;
            }
            let control = self.control(control, cx);
            row = if self.in_expandable_item {
                row.child(div().max_w_full().flex_none().when(align_button, |d| d.pt(px(24.))).child(control))
            } else {
                row.child(control)
            };
        }
        if question.is_empty() {
            return row.into_any_element();
        }
        let question: Vec<_> = question.into_iter().map(|own| self.control(own, cx)).collect();
        div().w_full().min_w_0().flex().flex_col().child(row).children(question).into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_item(
        &mut self,
        badge: Option<String>,
        leading: Vec<Control>,
        title: String,
        subtitle: String,
        accent: Option<bool>,
        actions: Vec<Control>,
        reorder: Option<ui::ReorderItem>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let drag_label = title.clone();
        let accent_hsla = Hsla::from(rgb(p.accent));
        let inactive = accent == Some(false);
        let (border, bg) = match accent {
            Some(true) => (accent_hsla.opacity(0.26), accent_hsla.opacity(0.09)),
            Some(false) => (
                Hsla::from(p.line).opacity(0.75),
                Hsla::from(p.card).opacity(0.65),
            ),
            None => (Hsla::from(p.line), Hsla::from(p.card)),
        };

        let mut row = div()
            .w_full()
            .min_w_0()
            // The height of a row with a button, so that every row of a list is equal.
            .min_h(px(50.))
            .px(px(12.))
            .py(px(3.))
            .rounded(px(14.))
            .when(!self.in_expandable_item, |d| d.border_1().border_color(border).bg(bg))
            .flex()
            .items_center()
            .gap(px(10.));

        for lead in leading {
            row = row.child(self.control(lead, cx));
        }
        if let Some(num) = badge {
            row = row.child(
                tabular(div())
                    .debug_selector({
                        let num = num.clone();
                        move || format!("native-item-badge-{num}")
                    })
                    .w(px(24.))
                    .h(px(26.))
                    .flex_shrink_0()
                    .rounded(px(8.))
                    .bg(p.card2)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.5))
                    .text_color(rgb(p.muted))
                    .child(num),
            );
        }
        row = row.child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(relative(1.25))
                        .when(inactive, |d| d.text_color(rgb(p.muted)))
                        .truncate()
                        .child(title),
                )
                .when(!subtitle.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(11.5))
                            .line_height(relative(1.25))
                            .text_color(rgb(p.muted))
                            .truncate()
                            .child(subtitle),
                    )
                }),
        );
        if !actions.is_empty() {
            let mut right = div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(8.))
                // Holding a button must not start dragging the row.
                .when(reorder.is_some(), |d| {
                    d.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                });
            if self.id == "nexus" {
                if let Some(toggle_id) = actions.iter().find_map(|action| match action {
                    Control::Switch { id, .. } if id.starts_with("mods.toggle.") => Some(id.as_str()),
                    _ => None,
                }) {
                    let count = self.progress.as_ref().and_then(|progress| {
                        let (done, total) = (progress.report().done, progress.report().total?);
                        (self.nexus_toggling() == Some(toggle_id)).then(|| format!("{done}/{total}"))
                    });
                    right = right.child(
                        div()
                            .w(px(76.))
                            .flex_shrink_0()
                            .text_right()
                            .text_size(px(11.))
                            .text_color(rgb(p.muted))
                            .whitespace_nowrap()
                            .children(count),
                    );
                }
            }
            for act in actions {
                right = right.child(self.control(act, cx));
            }
            row = row.child(right);
        }
        match reorder {
            Some(target) => self.sortable_row(row, target, drag_label, cx).into_any_element(),
            None => row.into_any_element(),
        }
    }

    pub(super) fn render_toolbar(
        &mut self,
        text: String,
        controls: Vec<Control>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let mut right = div()
            .flex_shrink_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.));
        for c in controls {
            right = right.child(self.control(c, cx));
        }
        div()
            .w_full()
            .min_w_0()
            .px(px(12.))
            .py(px(3.))
            .rounded(px(12.))
            .border_1()
            .border_color(p.line)
            .bg(p.card)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(88.))
                    .text_size(px(11.5))
                    .line_height(relative(1.35))
                    .text_color(rgb(p.muted))
                    .child(text),
            )
            .child(right)
            .into_any_element()
    }

    /// The controls of a column. Beside a list they keep the room of its scrollbar, so
    /// everything in the column ends at the same edge.
    fn column(&mut self, controls: Vec<Control>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let is_list = |control: &Control| matches!(control, Control::ScrollList { .. });
        let has_list = controls.iter().any(is_list);
        controls
            .into_iter()
            .map(|control| {
                let beside_list = has_list && !is_list(&control);
                let element = self.control(control, cx);
                if !beside_list {
                    return element;
                }
                div()
                    .w_full()
                    .min_w_0()
                    .pr(px(SCROLLBAR_GUTTER))
                    .child(element)
                    .into_any_element()
            })
            .collect()
    }

    pub(super) fn render_split(
        &mut self,
        left: Vec<Control>,
        right: Vec<Control>,
        left_percent: u8,
        form_columns: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let width = f32::from(self.bounds.get().size.width);
        let stack = width > 0. && width <= 720.;
        let p = palette(cx);
        let bare_tiles = right.len() == 1
            && matches!(right.first(), Some(Control::TileGrid { stack: true, .. }));
        let bare_inputs =
            !right.is_empty() && right.iter().all(|c| matches!(c, Control::Input { .. }));
        let bare_actions = left.iter().all(|control| matches!(control, Control::LabeledButton { stretch: true, .. }))
            && right.iter().all(|control| matches!(control, Control::FilePicker { .. }));
        let mut left_col = div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .when(!stack && bare_tiles, |d| d.flex_1())
            .when(!stack && !bare_tiles, |d| {
                d.flex_grow()
                    .flex_basis(relative(left_percent as f32 / 100.))
            });
        left_col = left_col.children(self.column(left, cx));

        let mut right_col = div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .when(!stack && bare_tiles, |d| d.flex_shrink_0().pt(px(2.)))
            .when(!stack && !bare_tiles, |d| {
                let d = d
                    .flex_grow()
                    .flex_basis(relative((100 - left_percent) as f32 / 100.));
                if form_columns {
                    d.pl(px(16.)).border_l_1().border_color(p.line)
                } else if bare_inputs || bare_actions {
                    d
                } else {
                    d.p(px(14.))
                        .rounded(px(14.))
                        .border_1()
                        .border_color(p.line)
                        .bg(p.card)
                }
            });
        right_col = right_col.children(self.column(right, cx));

        div()
            .w_full()
            .min_w_0()
            .py(px(6.))
            .flex()
            .when(stack, |d| d.flex_col())
            .when(!form_columns, |d| d.items_start())
            .gap(px(16.))
            .child(left_col)
            .child(right_col)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_pill_tabs(
        &mut self,
        id: String,
        value: String,
        choices: Vec<ui::Choice>,
        enabled: bool,
        segmented: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let choices = choices.into_iter().map(|choice| ui::RadioChoice {
            value: choice.value, label: choice.label, detail: String::new(), enabled: true,
        }).collect();
        self.render_segmented_options(id, value, choices, enabled, segmented, cx)
    }

    pub(super) fn render_segmented_options(
        &mut self, id: String, value: String, choices: Vec<ui::RadioChoice>,
        enabled: bool, segmented: bool, cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let active_ctrl = enabled && self.action_enabled(&id);
        let mut bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(if segmented { 2. } else { 8. }))
            .when(segmented, |d| {
                d.p(px(2.))
                    .rounded(px(9.))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.card2)
            })
            .when(!segmented, |d| d.py(px(4.)));
        for choice in choices {
            let active_ctrl = active_ctrl && choice.enabled;
            let selected = choice.value == value;
            let action_id = id.clone();
            let val = choice.value.clone();
            bar = bar.child(
                div()
                    .id(SharedString::from(format!("native-pill-{action_id}-{val}")))
                    .px(px(13.))
                    .py(px(6.))
                    .when(segmented, |d| d.rounded(px(7.)))
                    .when(!segmented, |d| d.rounded_full())
                    .border_1()
                    .border_color(if selected {
                        accent.opacity(0.65)
                    } else if segmented {
                        Hsla::transparent_black()
                    } else {
                        Hsla::from(p.line)
                    })
                    .bg(if selected {
                        accent.opacity(0.16)
                    } else if segmented {
                        Hsla::transparent_black()
                    } else {
                        Hsla::from(p.card2)
                    })
                    .text_size(px(12.))
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(rgb(if selected { p.accent } else { p.text }))
                    .when(!active_ctrl, |d| d.opacity(0.45))
                    .when(active_ctrl, |d| {
                        d.cursor_pointer()
                            .hover(|h| h.border_color(accent.opacity(0.5)))
                    })
                    .when(!choice.detail.is_empty(), |d| d.tooltip(move |_, cx| {
                        cx.new(|_| crate::screens::hub::Tip(choice.detail.clone())).into()
                    }))
                    .child(choice.label)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if active_ctrl && !selected {
                            s.load(
                                Some(Action {
                                    id: action_id.clone(),
                                    value: Some(val.clone()),
                                }),
                                cx,
                            );
                        }
                    })),
            );
        }
        if segmented {
            div().flex().items_start().child(bar).into_any_element()
        } else {
            bar.into_any_element()
        }
    }

    /// Without a height of its own, the list fills what is left of the column around it.
    pub(super) fn render_scroll_list(
        &mut self,
        id: String,
        max_height: Option<u16>,
        items: Vec<Control>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        use super::metric_rails::{EditorItem, editor_items};

        let state = self
            .scrolls
            .entry(id.clone())
            .or_insert_with(|| {
                // A list that fills a column has many rows of different heights. MangoHud up to
                // 0.1.10 has the same rows in a list with a height.
                if max_height.is_none()
                    || self.id == "mangohud" && matches!(id.as_str(), "editor-basic" | "editor-advanced")
                {
                    let list = ListState::new(items.len(), ListAlignment::Top, px(120.)).measure_all();
                    crate::widgets::scrollbar::ScrollbarState::for_list(list)
                } else {
                    Default::default()
                }
            })
            .clone();
        let panel_top = f32::from(self.bounds.get().origin.y).max(0.);
        let viewport_limit = (f32::from(self.viewport_height) - panel_top - 180.).max(120.);
        // The editor scrollport stays the same size while its outer page moves.
        let viewport_limit = if state.list().is_some() {
            (f32::from(self.viewport_height) - 310.).max(120.)
        } else {
            viewport_limit
        };
        let height = max_height.map(|height| px(f32::from(height).min(viewport_limit)));
        let scroll_box = div()
            .id(SharedString::from(format!("native-scroll-{id}")))
            .debug_selector({
                let id = id.clone();
                move || format!("native-scroll-{id}")
            })
            .w_full()
            .min_w_0()
            .when(height.is_none(), |d| d.h_full());
        let scroll_box = if let Some(list_state) = state.list() {
            let items = editor_items(items);
            let count = items.len();
            if list_state.item_count() != count {
                list_state.reset(count);
            }
            let panel = cx.entity().downgrade();
            scroll_box.child(
                list(list_state.clone(), move |index, _, cx| {
                    let item = panel
                        .update(cx, |panel, cx| match &items[index] {
                            EditorItem::Control(item) => panel.control(item.clone(), cx),
                            EditorItem::Metrics(groups) => panel.render_metric_groups(groups, cx),
                        })
                        .ok();
                    div()
                        .w_full()
                        .pr(px(SCROLLBAR_GUTTER))
                        .when(index == 0, |row| row.pt(px(2.)))
                        .pb(px(if index + 1 == count { 2. } else { 8. }))
                        .children(item)
                        .into_any_element()
                })
                .with_nested_scroll()
                .w_full()
                .map(|list| match height {
                    Some(height) => list.h(height),
                    None => list.h_full(),
                }),
            )
        } else {
            Self::autoscroll_rows(scroll_box, &items, &state.scroll, cx)
                .when_some(height, |d, height| d.max_h(height))
                .overflow_y_scroll()
                .track_scroll(&state.scroll)
                .pr(px(SCROLLBAR_GUTTER))
                .py(px(2.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .children(items.into_iter().map(|item| self.control(item, cx)))
        };
        let scrollbar = crate::widgets::scrollbar::vertical_scrollbar(
            SharedString::from(format!("native-scrollbar-{id}")),
            &state,
            2.,
            {
                let id = id.clone();
                move |s: &mut Self, hover, _| {
                    if let Some(entry) = s.scrolls.get_mut(&id) {
                        entry.hover = hover;
                    }
                }
            },
            {
                let id = id.clone();
                move |s: &mut Self, y, _| {
                    if let Some(entry) = s.scrolls.get_mut(&id) {
                        entry.start_thumb_drag(y);
                    }
                }
            },
            self.reduce_motion,
            cx,
        );
        div()
            .relative()
            .w_full()
            .min_w_0()
            .when(height.is_none(), |d| d.flex_1().min_h_0())
            .child(scroll_box)
            .children(scrollbar)
            .into_any_element()
    }

    pub(super) fn render_callout(
        &mut self,
        icon_name: String,
        title: String,
        subtitle: String,
        _items: Vec<ui::CalloutItem>,
        actions: Vec<Control>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let mut card = div()
            .debug_selector(|| "native-callout".into())
            .w_full()
            .max_w(px(620.))
            .px(px(24.))
            .py(px(24.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(14.));

        if !icon_name.is_empty() {
            card = card.child(
                div()
                    .size(px(56.))
                    .rounded(px(16.))
                    .border_1()
                    .border_color(accent.opacity(0.38))
                    .bg(accent.opacity(0.14))
                    .shadow(vec![BoxShadow {
                        color: accent.opacity(if p.light { 0.16 } else { 0.26 }),
                        offset: point(px(0.), px(2.)),
                        blur_radius: px(12.),
                        spread_radius: px(-2.),
                    }])
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        crate::widgets::icons::icon_colored(&icon_name, rgb(p.accent))
                            .size(px(28.)),
                    ),
            );
        }
        if !title.is_empty() {
            card = card.child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.text))
                    .text_center()
                    .child(title),
            );
        }
        if !subtitle.is_empty() {
            card = card.child(
                div()
                    .max_w(px(520.))
                    .text_size(px(13.5))
                    .line_height(relative(1.55))
                    .text_color(rgb(p.muted))
                    .text_center()
                    .child(subtitle),
            );
        }
        if !actions.is_empty() {
            let mut row = div()
                .mt(px(4.))
                .flex()
                .flex_wrap()
                .items_center()
                .justify_center()
                .gap(px(10.));
            for action in actions {
                row = row.child(self.control(action, cx));
            }
            card = card.child(row);
        }

        div()
            .w_full()
            .py(px(16.))
            .px(px(8.))
            .flex()
            .justify_center()
            .child(card)
            .into_any_element()
    }
}
