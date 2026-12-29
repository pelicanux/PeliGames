//! Generic GPUI control renderer split by family: forms, layout containers, media & logs.
mod buttons;
mod comparison;
mod disclosure_grid;
pub(super) mod expandable;
mod forms;
mod file_row;
mod form_card;
mod layout;
pub(super) mod log_viewer;
mod media;
mod media_loading;
pub(super) mod metric_rails;
mod panes;
mod pills;
mod preview;
mod progress;
pub(super) mod range;
pub(super) mod reorder;
mod status_card;
mod panel_details;
mod working_button;
#[cfg(all(test, feature = "ui-tests"))]
pub(super) use media::tile_nudge_degrees;
pub(super) use working_button::{JOB_FOCUS, Pointer};

use super::*;

/// Digits of one width, so that numbers neither move nor misalign.
fn tabular(mut text: Div) -> Div {
    let digits = FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]));
    text.text_style().get_or_insert_with(Default::default).font_features = Some(digits);
    text
}

impl Panel {
    pub(super) fn control(&mut self, control: Control, cx: &mut Context<Self>) -> AnyElement {
        match control {
            Control::IconHeading { icon, title, subtitle, actions } => self.render_icon_heading(icon, title, subtitle, actions, cx),
            Control::AccentNote { icon, text } => self.render_accent_note(icon, text, cx),
            Control::StatusStrip { badge, detail, success, actions } => self.render_status_strip(badge, detail, success, None, actions, cx),
            Control::Info { id, text } => {
                let accent = Hsla::from(rgb(palette(cx).accent));
                div()
                    .id(SharedString::from(format!("native-info-{id}")))
                    .size(px(23.))
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.))
                    .text_color(accent)
                    .hover(move |d| d.bg(accent.opacity(0.12)))
                    .child(icon(cx, "library-info").size(px(16.)).text_color(accent))
                    .tooltip(move |_, cx| {
                        cx.new(|_| crate::screens::hub::Tip(text.clone())).into()
                    })
                    .into_any_element()
            }
            Control::Inventory { label, hint, items } => self.inventory(label, hint, items, cx),
            Control::Row {
                label,
                text,
                controls,
            } => self.render_row(label, text, controls, false, cx),
            Control::Heading { text } => div().pt(px(10.)).pb(px(8.))
                .text_size(px(22.)).font_weight(FontWeight::SEMIBOLD).child(text).into_any_element(),
            Control::SettingsHeading { title, hint, badge, accent } => {
                self.settings_heading(title, hint, badge, accent, cx)
            }
            Control::FormCard { heading, badge, body } => {
                self.render_form_card(*heading, badge, body, cx)
            }
            Control::CheckRow { id, label, detail, description, metadata, checked, enabled } => {
                self.render_check_row(id, label, detail, description, metadata, checked, enabled, cx)
            }
            Control::FileRow { id, selected, title, metadata, description, actions } => {
                self.render_file_row(id, selected, title, metadata, description, actions, cx)
            }
            Control::DisclosureGrid { id, label, cards } => {
                self.render_disclosure_grid(id, label, cards, cx)
            }
            Control::StatusCard { icon, tone, title, subtitle, body, actions } => {
                self.render_status_card(icon, tone, title, subtitle, body, actions, cx)
            }
            Control::Inline { controls } => self.render_inline(controls, cx),
            Control::Comparison(comparison) => self.render_comparison(comparison, cx),
            Control::Split {
                left,
                right,
                left_percent,
            } => match panes::panes(left, right) {
                Ok((left, right)) => self.render_panes(left, right, left_percent, cx),
                Err((left, right)) => self.render_split(left, right, left_percent, false, cx),
            },
            Control::SettingRow { label, hint, reorder, marker, icon: glyph, controls } => {
                let drag_label = label.clone();
                let p = palette(cx);
                let was_compact = std::mem::replace(&mut self.compact_fields, true);
                let row = self.render_row(label, hint, controls, true, cx);
                self.compact_fields = was_compact;
                let accent = Hsla::from(rgb(p.accent));
                let featured = !glyph.is_empty();
                let base = div().id(SharedString::from(format!("native-setting-{drag_label}")))
                    .flex().items_center().gap(px(10.))
                    .py(px(if marker.is_some() { 2. } else { 6. }))
                    .when(!featured && marker.is_none(), |d| d.border_b_1().border_color(p.line))
                    .when(featured, |d| d.p(px(12.)).rounded(px(12.)).border_1()
                        .border_color(accent.opacity(0.30)).bg(accent.opacity(0.09))
                        .child(div().flex().size(px(32.)).justify_center().items_center()
                            .rounded(px(9.)).bg(rgb(p.accent)).text_color(white())
                            .child(icon(cx, &glyph).size(px(17.)).text_color(white()))))
                    .when_some(marker, |d, color| d.child(div().size(px(7.)).rounded_full().bg(rgb(color))))
                    .child(div().min_w_0().flex_1().child(row));
                self.sortable(base, reorder, drag_label, cx).into_any_element()
            }
            Control::PositionPreview { id, hint, positions, frame, actions, footer, status } => {
                self.position_preview(id, hint, positions, frame, actions, footer, status, None, cx)
            }
            Control::PaletteChoices { id, choices } => self.color_palettes(id, choices, cx),
            Control::PreviewGrid { id, styles } => self.preview_grid(id, styles, cx),
            Control::TogglePill { id, label, selected, reorder } => self.toggle_pill(id, label, selected, reorder, cx),
            Control::PillTabs {
                id,
                value,
                choices,
                enabled,
            } => self.render_pill_tabs(id, value, choices, enabled, false, cx),
            Control::Segmented { id, value, choices } => self.render_pill_tabs(id, value, choices, true, true, cx),
            Control::SegmentedOptions { id, value, choices, enabled } => {
                self.render_segmented_options(id, value, choices, enabled, true, cx)
            }
            Control::TileGrid { stack, tiles } => self.render_tile_grid(stack, tiles, cx),
            Control::EmptyState {
                title,
                subtitle,
                actions,
            } => self.render_empty_state(title, subtitle, actions, cx),
            Control::Callout {
                icon,
                title,
                subtitle,
                items,
                actions,
            } => self.render_callout(icon, title, subtitle, items, actions, cx),
            Control::ExpandableItem { id, header, body } => self.render_expandable_item(id, *header, body, cx),
            Control::Item {
                badge,
                leading,
                title,
                subtitle,
                accent,
                actions,
                reorder,
            } => self.render_item(badge, leading, title, subtitle, accent, actions, reorder, cx),
            Control::Toolbar { text, controls } => self.render_toolbar(text, controls, cx),
            Control::MediaGrid { items } => self.render_media_grid(items, cx),
            Control::MediaHero {
                title,
                subtitle,
                hint,
                image_url,
                actions,
            } => self.render_media_hero(title, subtitle, hint, image_url, actions, cx),
            Control::Pagination {
                page,
                total_pages,
                prev_id,
                next_id,
                page_size_id,
                page_size,
                page_sizes,
                enabled,
            } => self.render_pagination(
                page,
                total_pages,
                prev_id,
                next_id,
                page_size_id,
                page_size,
                page_sizes,
                enabled,
                cx,
            ),
            Control::LogViewer {
                text,
                copy_label,
                more_id,
                more_label,
                empty_text,
                actions,
            } => self.render_log_viewer(text, copy_label, more_id, more_label, empty_text, actions, cx),
            Control::ScrollList {
                id,
                max_height,
                items,
            } => self.render_scroll_list(id, Some(max_height), items, cx),
            other => self.render_form_control(other, cx),
        }
    }

    pub(super) fn dropdown(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (id, current_value, choices, anchor, width) = self.menu.clone()?;
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let estimated_height = (choices.len() as f32 * 34. + 12.).clamp(48., 220.);
        let longest_chars = choices
            .iter()
            .map(|c| c.label.chars().count())
            .max()
            .unwrap_or(16);
        let fits_content = width == SelectWidth::Content;
        let min_menu_w = (longest_chars as f32 * 7.4 + 54.)
            .clamp(if fits_content { 0. } else { 240. }, 380.);
        let layout = selection::bounded_dropdown_layout(
            anchor.get(),
            window.viewport_size(),
            estimated_height,
            min_menu_w,
        );
        let root = self.bounds.get();
        let top = if layout.opens_below {
            layout.top - f32::from(root.top())
        } else {
            f32::from(anchor.get().top() - root.top()) - layout.max_height - 6.
        };
        let text_w = (layout.width - 52.).max(if fits_content { 0. } else { 120. });
        let mut menu = selection::compact_surface(cx, "native-dropdown".into(), layout.width)
            .debug_selector(|| "native-dropdown".into())
            .absolute()
            .left(px(layout.left - f32::from(root.left())))
            .top(px(top))
            .max_h(px(layout.max_height))
            .overflow_y_scroll();
        for choice in choices {
            let key = choice.value.clone();
            let selected = key == current_value;
            let action_id = id.clone();
            menu = menu.child(
                button_frame(cx, SharedString::from(format!("native-choice-{key}")))
                    .w_full()
                    .h(px(32.))
                    .px(px(10.))
                    .justify_between()
                    .border_0()
                    .rounded(px(8.))
                    .bg(if selected {
                        accent.opacity(0.16)
                    } else {
                        transparent_black()
                    })
                    .text_color(rgb(if selected { p.accent } else { p.text }))
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .hover(|d| d.bg(p.line))
                    .child(
                        div()
                            .w(px(text_w))
                            .min_w_0()
                            .text_left()
                            .truncate()
                            .child(choice.label),
                    )
                    .when(selected, |d| {
                        d.child(
                            icon(cx, "connection-check")
                                .size(px(13.))
                                .text_color(rgb(p.accent)),
                        )
                    })
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.load(
                            Some(Action {
                                id: action_id.clone(),
                                value: Some(key.clone()),
                            }),
                            cx,
                        );
                    })),
            );
        }
        let trigger_anchor = anchor.clone();
        Some(
            menu.on_mouse_down_out(cx.listener(move |s, event: &MouseDownEvent, _, cx| {
                if trigger_anchor.get().contains(&event.position) {
                    return;
                }
                s.menu = None;
                cx.notify();
            }))
            .into_any_element(),
        )
    }
}
