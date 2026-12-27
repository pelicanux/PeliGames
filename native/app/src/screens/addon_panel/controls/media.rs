//! Media controls: shortcut tile bar, thumbnail card grid, mod detail hero & pagination.
use super::*;
use crate::widgets::{category_rail::mix_hsla, typography::BODY};

const THUMBNAIL_RADIUS: f32 = 10.;

impl Panel {
    pub(super) fn render_tile_grid(
        &mut self,
        stack: bool,
        tiles: Vec<ui::ActionTile>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut grid = if stack {
            div()
                .w(px(116.))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap(px(10.))
        } else {
            div()
                .flex_1()
                .min_w(px(184.))
                .flex()
                .flex_wrap()
                .gap(px(8.))
        };
        let (slot_w, slot_h) = if stack { (116., 110.) } else { (96., 92.) };
        for tile in tiles {
            let icon_px = if stack {
                if tile.icon == "plusCircle" { 58. } else { 50. }
            } else {
                42.
            };
            grid = grid.child(
                self.render_tile_slot(tile, slot_w, slot_h, icon_px, true, true, cx),
            );
        }
        grid.into_any_element()
    }

    pub(super) fn render_empty_state(
        &mut self,
        title: String,
        subtitle: String,
        actions: Vec<ui::ActionTile>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let has_actions = !actions.is_empty();
        let mut choices = div()
            .mt(px(18.))
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(px(28.));
        for tile in actions {
            let action_id = tile.id.clone();
            let active = tile.enabled && self.action_enabled(&tile.id);
            let is_hovered = active && self.hovered_tile.as_deref() == Some(action_id.as_str());
            let icon_px = if tile.icon == "plusCircle" { 74. } else { 78. };
            let label = tile.label.clone();
            let slot = self.render_tile_slot(tile, 94., 94., icon_px, false, false, cx);
            choices = choices.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .id(SharedString::from(format!("native-empty-label-{action_id}")))
                            .debug_selector({
                                let action_id = action_id.clone();
                                move || format!("native-empty-label-{action_id}")
                            })
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(if is_hovered { p.text } else { p.muted }))
                            .child(label),
                    )
                    .child(slot),
            );
        }

        div()
            .id("native-empty-state")
            .debug_selector(|| "native-empty-state".into())
            .w_full()
            .min_h(px(280.))
            .pt(px(24.))
            .pb(px(28.))
            .px(px(16.))
            .flex()
            .flex_col()
            .items_center()
            .justify_start()
            .when(!title.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.muted))
                        .text_center()
                        .child(title),
                )
            })
            .when(!subtitle.is_empty(), |d| {
                d.child(
                    div()
                        .max_w(px(520.))
                        .mt(px(10.))
                        .text_size(px(14.))
                        .line_height(relative(1.5))
                        .text_color(rgb(p.muted))
                        .text_center()
                        .child(subtitle),
                )
            })
            .when(has_actions, |d| d.child(choices))
            .into_any_element()
    }

    fn render_tile_icon(
        &self,
        tile: &ui::ActionTile,
        icon_px: f32,
        active: bool,
        hovered: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let animate = tile.highlight && active && !self.reduce_motion;
        let glyph_name = if tile.icon == "plusCircle" {
            "plus-circle-outline"
        } else {
            &tile.icon
        };
        let glyph = icon(cx, glyph_name)
            .size(px(icon_px))
            .text_color(rgb(p.accent));
        if tile.highlight && tile.icon == "hub-puzzle" {
            let accent_outline = accent.blend(white().opacity(0.15));
            let art = move |pulse: f32, degrees: f32| {
                use crate::widgets::icons::icon_colored;
                let rotation = Transformation::rotate(radians(degrees.to_radians()));
                div()
                    .relative()
                    .size(px(icon_px))
                    .child(
                        icon_colored("hub-puzzle-fill", accent.opacity(0.20 + 0.25 * pulse))
                            .absolute()
                            .inset_0()
                            .size(px(icon_px))
                            .with_transformation(rotation),
                    )
                    .child(
                        icon_colored("hub-puzzle-outline", accent_outline)
                            .absolute()
                            .inset_0()
                            .size(px(icon_px))
                            .with_transformation(rotation),
                    )
            };
            let frame = div()
                .size(px(icon_px + 4.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center();
            if !animate {
                return frame.child(art(0., 0.)).into_any_element();
            }
            let epoch = self.nav_epoch;
            return frame
                .with_animation(
                    SharedString::from(format!("native-tile-piece-{}", tile.id)),
                    Animation::new(std::time::Duration::from_millis(2200)).repeat(),
                    move |frame, t| {
                        let pulse = 0.5 - 0.5 * (t * std::f32::consts::TAU).cos();
                        let nudge = tile_nudge_degrees((epoch.elapsed().as_secs_f32() / 7.).fract());
                        frame
                            .shadow(vec![BoxShadow {
                                color: accent.opacity(0.12 + 0.26 * pulse),
                                offset: point(px(0.), px(0.)),
                                blur_radius: px(6. + 6. * pulse),
                                spread_radius: px(-10.),
                            }])
                            .child(art(pulse, nudge))
                    },
                )
                .into_any_element();
        }
        if animate {
            let action_id = tile.id.clone();
            let glyph_inner = glyph
                .with_animation(
                    SharedString::from(format!("native-tile-nudge-{action_id}")),
                    Animation::new(std::time::Duration::from_secs(7)).repeat(),
                    |svg, t| {
                        svg.with_transformation(Transformation::rotate(radians(
                            tile_nudge_degrees(t).to_radians(),
                        )))
                    },
                )
                .into_any_element();
            return div()
                .id(SharedString::from(format!("native-tile-pulse-{action_id}")))
                .w(px(icon_px + 4.))
                .h(px(icon_px + 4.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .child(glyph_inner)
                .with_animation(
                    SharedString::from(format!("native-tile-pulse-ring-{action_id}")),
                    Animation::new(std::time::Duration::from_millis(2200)).repeat(),
                    move |d, t| {
                        let pulse = 0.5 - 0.5 * (t * std::f32::consts::TAU).cos();
                        d.opacity(0.55 + 0.45 * pulse).shadow(vec![BoxShadow {
                            color: accent.opacity(0.16 + 0.36 * pulse),
                            offset: point(px(0.), px(0.)),
                            blur_radius: px(8. + 8. * pulse),
                            spread_radius: px(-8.),
                        }])
                    },
                )
                .into_any_element();
        }
        if tile.icon == "plusCircle" {
            return div()
                .id(SharedString::from(format!("native-tile-local-glow-{}", tile.id)))
                .relative()
                .w(px(icon_px + 4.))
                .h(px(icon_px + 4.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .shadow(vec![BoxShadow {
                    color: accent.opacity(if hovered && active { 0.45 } else { 0.28 }),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(if hovered && active { 5.5 } else { 4. }),
                    spread_radius: px(-6.),
                }])
                .child(
                    div()
                        .absolute()
                        .size(px(icon_px * 0.74))
                        .rounded_full()
                        .bg(accent.opacity(if hovered && active { 0.22 } else { 0.16 })),
                )
                .child(glyph)
                .into_any_element();
        }
        div()
            .w(px(icon_px + 4.))
            .h(px(icon_px + 4.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .child(glyph)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_tile_slot(
        &self,
        tile: ui::ActionTile,
        slot_w: f32,
        slot_h: f32,
        icon_px: f32,
        show_label_inside: bool,
        rest_accent_border: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let active = tile.enabled && self.action_enabled(&tile.id);
        let action_id = tile.id.clone();
        let hover_id = action_id.clone();
        let is_hovered = active && self.hovered_tile.as_deref() == Some(action_id.as_str());
        let smooth_hover = tile.highlight && tile.icon == "hub-puzzle";
        let hover_amount = if smooth_hover {
            self.nav_motion.borrow_mut().sample_color(
                &format!("tile-hover:{action_id}"),
                is_hovered,
                self.nav_now(),
                self.reduce_motion,
                0.30,
            )
        } else if is_hovered {
            1.
        } else {
            0.
        };
        let (rest_border, rest_background) = if rest_accent_border && tile.highlight {
            (accent.opacity(0.45), accent.opacity(0.08))
        } else {
            (Hsla::from(p.line), Hsla::from(p.card2))
        };
        let pick_files = !tile.extensions.is_empty();
        let picker_label = tile.label.clone();
        let icon_el = self.render_tile_icon(&tile, icon_px, active, is_hovered, cx);

        let mut card = div()
            .id(SharedString::from(format!("native-tile-{action_id}")))
            .debug_selector({
                let action_id = action_id.clone();
                move || format!("native-tile-{action_id}")
            })
            .relative()
            .top(px(if self.reduce_motion { 0. } else { -3. * hover_amount }))
            .w(px(slot_w))
            .when(show_label_inside, |d| d.min_h(px(slot_h)))
            .when(!show_label_inside, |d| d.h(px(slot_h)))
            .rounded(px(16.))
            .border_1()
            .border_color(mix_hsla(rest_border, accent.opacity(0.70), hover_amount))
            .bg(mix_hsla(rest_background, accent.opacity(0.14), hover_amount))
            .when(hover_amount > 0., |d| {
                d.shadow(vec![BoxShadow {
                    color: accent.opacity(0.24 * hover_amount),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(11.),
                    spread_radius: px(0.),
                }])
            })
            .when(!active, |d| d.opacity(0.45))
            .when(active, |d| d.cursor_pointer());

        if show_label_inside {
            card = card
                .p(px(10.))
                .flex()
                .flex_col()
                .items_center()
                .justify_start()
                .gap(px(4.))
                .child(
                    div()
                        .min_h(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_center()
                        .line_height(relative(1.2))
                        .child(tile.label),
                )
                .child(
                    div()
                        .flex_1()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .pb(px(4.))
                        .child(icon_el),
                );
        } else {
            card = card.flex().items_center().justify_center().child(icon_el);
        }

        let tile_extensions = tile.extensions.clone();
        let click_id = action_id.clone();
        let card = card.on_click(cx.listener(move |s, _, _, cx| {
            if active {
                if pick_files {
                    s.choose_control_path(
                        click_id.clone(),
                        picker_label.clone(),
                        false, tile_extensions.clone(),
                        cx,
                    );
                } else {
                    s.load(
                        Some(Action {
                            id: click_id.clone(),
                            value: None,
                        }),
                        cx,
                    );
                }
            }
        }));

        // Keep hover on the stationary wrapper as the card lifts.
        div()
            .id(SharedString::from(format!("native-tile-slot-{action_id}")))
            .w(px(slot_w))
            .min_h(px(slot_h))
            .when(active, |d| {
                d.on_hover(cx.listener(move |s, hovered: &bool, _, cx| {
                    if *hovered {
                        if s.hovered_tile.as_deref() != Some(hover_id.as_str()) {
                            s.hovered_tile = Some(hover_id.clone());
                            cx.notify();
                        }
                    } else if s.hovered_tile.as_deref() == Some(hover_id.as_str()) {
                        s.hovered_tile = None;
                        cx.notify();
                    }
                }))
            })
            .child(card)
            .into_any_element()
    }

    pub(super) fn render_media_grid(
        &mut self,
        items: Vec<ui::MediaCard>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let panel_width = f32::from(self.bounds.get().size.width);
        let gap = 14.;
        let content_width = (panel_width - if panel_width <= 640. { 32. } else { 56. }).max(200.);
        let columns = ((content_width + gap) / (220. + gap)).floor().clamp(1., 4.);
        let card_width = ((content_width - (columns - 1.) * gap) / columns).floor();
        let image_width = card_width - 24.;
        let text_width = px(image_width);
        let mut grid = div()
            .w_full()
            .min_w_0()
            .py(px(6.))
            .flex()
            .flex_wrap()
            .gap(px(gap));
        for card in items {
            let loading = card.loading || self.action_pending(&card.id);
            let active = card.enabled && !self.busy && !loading;
            let action_id = card.id.clone();
            let thumb = self.render_thumbnail(
                card.image_url.as_deref(), image_width, image_width * 0.625, cx,
            );
            let content = div().w(text_width).max_w_full().min_w_0().flex().flex_col().gap(px(7.))
                .when(loading, |d| d.opacity(0.3))
                .child(thumb)
                .when_some(card.badge, |d, b| {
                    d.child(
                        div()
                            .px(px(8.))
                            .py(px(2.))
                            .rounded_full()
                            .bg(accent.opacity(0.16))
                            .text_size(px(10.5))
                            .text_color(rgb(p.accent))
                            .child(b),
                    )
                })
                .child(media_preview_text(card.title, text_width, px(14.), FontWeight::SEMIBOLD, 2, cx))
                .when(!card.subtitle.is_empty() || !card.meta.is_empty(), |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .text_color(rgb(p.muted))
                            .children(
                                [card.subtitle, card.meta]
                                    .into_iter()
                                    .filter(|text| !text.is_empty())
                                    .map(|text| {
                                        media_preview_text(text, text_width, px(11.5), FontWeight::NORMAL, 1, cx)
                                    }),
                            ),
                    )
                })
                .when(!card.summary.is_empty(), |d| {
                    d.child(
                        media_preview_text(card.summary, text_width, px(11.5), FontWeight::NORMAL, 2, cx)
                            .text_color(rgb(p.muted)),
                    )
                });
            grid = grid.child(
                div()
                    .id(SharedString::from(format!("native-media-{action_id}")))
                    .debug_selector({
                        let action_id = action_id.clone();
                        move || format!("native-media-{action_id}")
                    })
                    .relative()
                    .w(px(card_width))
                    .max_w_full()
                    .min_w_0()
                    .flex_shrink_0()
                    .p(px(11.))
                    .rounded(px(14.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(p.line)
                    .bg(p.card)
                    .when(!card.enabled && !loading, |d| d.opacity(0.55))
                    .when(active, |d| {
                        d.cursor_pointer()
                            .hover(|h| h.border_color(accent.opacity(0.6)).bg(accent.opacity(0.06)))
                    })
                    .child(content)
                    .when(loading, |d| d.child(self.media_loading_overlay(&action_id, cx)))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if active && !s.busy {
                            s.load(
                                Some(Action {
                                    id: action_id.clone(),
                                    value: None,
                                }),
                                cx,
                            );
                        }
                    })),
            );
        }
        grid.into_any_element()
    }

    pub(super) fn render_media_hero(
        &mut self,
        title: String,
        subtitle: String,
        hint: String,
        image_url: Option<String>,
        actions: Vec<Control>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let thumb = self.render_thumbnail(image_url.as_deref(), 280., 158., cx);
        let mut right = div()
            .flex_1()
            .min_w(px(220.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .debug_selector(|| "native-media-hero-title".into())
                    .text_size(px(26.))
                    .line_height(relative(1.2))
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .when(!subtitle.is_empty(), |d| {
                d.child(div().text_size(px(15.)).text_color(rgb(p.muted)).child(subtitle))
            });
        if !actions.is_empty() {
            let mut row = div().flex().flex_wrap().items_center().gap(px(8.));
            for a in actions {
                row = row.child(self.control(a, cx));
            }
            right = right.child(row);
        }
        if !hint.is_empty() {
            right = right.child(div().text_size(px(11.)).text_color(rgb(p.muted)).child(hint));
        }

        div()
            .w_full()
            .min_w_0()
            .py(px(8.))
            .flex()
            .flex_wrap()
            .items_start()
            .gap(px(16.))
            .child(thumb)
            .child(right)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_pagination(
        &mut self,
        page: u32,
        total_pages: u32,
        prev_id: String,
        next_id: String,
        page_size_id: Option<String>,
        page_size: Option<String>,
        page_sizes: Vec<ui::Choice>,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let active = enabled && !self.busy;
        let can_prev = active && self.action_enabled(&prev_id) && page > 1;
        let can_next = active && self.action_enabled(&next_id) && page < total_pages.max(1);
        let mut left = div().flex().items_center().gap(px(8.));
        if let Some(ps_id) = page_size_id {
            if !page_sizes.is_empty() {
                left = left.child(self.render_select(
                    ps_id,
                    String::new(),
                    page_size.unwrap_or_default(),
                    page_sizes,
                    enabled,
                    SelectWidth::Content,
                    cx,
                ));
            }
        }

        let right = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                button_frame(cx, SharedString::from(format!("native-pg-prev-{prev_id}")))
                    .when(!can_prev, |d| d.opacity(0.4))
                    .child(self.label("Anterior", "Previous"))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if can_prev {
                            s.load(Some(Action { id: prev_id.clone(), value: None }), cx);
                        }
                    })),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.muted))
                    .child(format!("{page} / {}", total_pages.max(1))),
            )
            .child(
                button_frame(cx, SharedString::from(format!("native-pg-next-{next_id}")))
                    .when(!can_next, |d| d.opacity(0.4))
                    .child(self.label("Próxima", "Next"))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if can_next {
                            s.load(Some(Action { id: next_id.clone(), value: None }), cx);
                        }
                    })),
            );

        div()
            .w_full()
            .pt(px(12.))
            .mt(px(4.))
            .border_t_1()
            .border_color(p.line)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(left)
            .child(right)
            .into_any_element()
    }

    fn render_thumbnail(
        &mut self,
        url: Option<&str>,
        w: f32,
        h: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let ready = url.and_then(|u| self.media.get_or_fetch(u, &self.host, cx));
        div()
            .w(px(w))
            .max_w_full()
            .h(px(h))
            .rounded(px(THUMBNAIL_RADIUS))
            .overflow_hidden()
            .border_1()
            .border_color(p.line)
            .bg(p.card2)
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .child(if let Some(image) = ready {
                canvas(
                    |_, _, _| (),
                    move |viewport, (), window, _| {
                        let bounds = ObjectFit::Cover.get_bounds(viewport, image.size(0));
                        let _ = window.paint_image_in_rounded_viewport(
                            bounds,
                            viewport,
                            Corners::all(px(THUMBNAIL_RADIUS - 1.)),
                            image.clone(),
                            0,
                            false,
                        );
                    },
                )
                .size_full()
                .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.))
                    .text_color(rgb(p.muted))
                    .child(icon(cx, "interface-image").size(px(22.)).text_color(rgb(p.muted)))
                    .into_any_element()
            })
            .into_any_element()
    }
}

fn media_preview_text(
    text: String,
    width: Pixels,
    font_size: Pixels,
    weight: FontWeight,
    max_lines: usize,
    cx: &App,
) -> Div {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut font = font(BODY);
    font.weight = weight;
    let mut wrapper = cx.text_system().line_wrapper(font, font_size);
    let fragments = [LineFragment::text(&text)];
    let first_break = (max_lines > 1)
        .then(|| wrapper.wrap_line(&fragments, width).next())
        .flatten();
    let mut preview = div()
        .w(width)
        .max_w_full()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .flex()
        .flex_col()
        .font_family(BODY)
        .font_weight(weight)
        .text_size(font_size)
        .line_height(relative(1.35));

    let last_line = if let Some(boundary) = first_break {
        let (first, rest) = text.split_at(boundary.ix);
        preview = preview.child(div().child(first.trim_end().to_owned()));
        rest.trim_start()
    } else {
        &text
    };
    // Truncate using the card width once, before GPUI's intrinsic sizing pass.
    let last_line = wrapper.truncate_line(last_line.to_owned().into(), width, "…", &mut Vec::new());
    preview.child(div().child(last_line))
}

pub(in crate::screens::addon_panel) fn tile_nudge_degrees(t: f32) -> f32 {
    if t < 0.80 || t >= 0.94 {
        0.0
    } else {
        let local = (t - 0.80) / 0.14;
        let damp = 1.0 - local;
        (local * std::f32::consts::TAU * 2.5).sin() * 6.5 * damp
    }
}
