//! Shared borderless category navigation rail with center-outward hover beam and tapered active bar.
use crate::widgets::{icons::icon_colored, theme::Palette};
use gpui::{prelude::*, *};

pub(crate) fn rail_tint(p: Palette) -> Hsla {
    mix_hsla(
        Hsla::from(rgb(p.accent)),
        Hsla::from(rgb(0xffffff)),
        if p.light { 0.28 } else { 0.42 },
    )
}

pub(crate) fn mix_hsla(from: Hsla, to: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0., 1.);
    let a = Rgba::from(from);
    let b = Rgba::from(to);
    Hsla::from(Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    })
}

/// Computes the horizontally centered `(left, span)` segment for an animated underline.
pub(crate) fn hover_span_bounds(left: f32, width: f32, hover_t: f32) -> (f32, f32) {
    let span = width * hover_t.clamp(0., 1.);
    let center = left + width * 0.5;
    (center - span * 0.5, span)
}

fn paint_symmetric_bar(
    window: &mut Window,
    left_x: f32,
    width: f32,
    top_y: f32,
    height: f32,
    color: Hsla,
) {
    if width <= 0.5 || height <= 0.1 || color.a <= 0.001 {
        return;
    }
    // GPUI linear_gradient takes two stops, so split at the snapped center to fade both ends cleanly.
    let cx = (left_x + width * 0.5).round().clamp(left_x, left_x + width);
    let left_w = (cx - left_x).max(0.);
    let right_w = (left_x + width - cx).max(0.);
    if left_w > 0. {
        window.paint_quad(fill(
            Bounds::new(point(px(left_x), px(top_y)), size(px(left_w), px(height))),
            linear_gradient(
                90.,
                linear_color_stop(color.opacity(0.), 0.),
                linear_color_stop(color, 1.),
            ),
        ));
    }
    if right_w > 0. {
        window.paint_quad(fill(
            Bounds::new(point(px(cx), px(top_y)), size(px(right_w), px(height))),
            linear_gradient(
                90.,
                linear_color_stop(color, 0.),
                linear_color_stop(color.opacity(0.), 1.),
            ),
        ));
    }
}

fn paint_spindle_half(
    window: &mut Window,
    cx: f32,
    tip_x: f32,
    center_y: f32,
    half_h: f32,
    color: Hsla,
) {
    let span = tip_x - cx;
    let mut builder = PathBuilder::fill();
    builder.move_to(point(px(tip_x), px(center_y)));
    builder.cubic_bezier_to(
        point(px(cx), px(center_y - half_h)),
        point(px(tip_x - span * 0.45), px(center_y - half_h * 0.10)),
        point(px(cx + span * 0.28), px(center_y - half_h)),
    );
    builder.line_to(point(px(cx), px(center_y + half_h)));
    builder.cubic_bezier_to(
        point(px(tip_x), px(center_y)),
        point(px(cx + span * 0.28), px(center_y + half_h)),
        point(px(tip_x - span * 0.45), px(center_y + half_h * 0.10)),
    );
    builder.close();
    let Ok(path) = builder.build() else {
        return;
    };
    let (from, to) = if span < 0. {
        (color.opacity(0.), color)
    } else {
        (color, color.opacity(0.))
    };
    window.paint_path(
        path,
        linear_gradient(90., linear_color_stop(from, 0.), linear_color_stop(to, 1.)),
    );
}

fn paint_tapered_spindle(
    window: &mut Window,
    left_x: f32,
    width: f32,
    center_y: f32,
    half_h: f32,
    color: Hsla,
) {
    if width <= 2.0 || half_h <= 0.15 || color.a <= 0.001 {
        return;
    }
    let x0 = left_x;
    let x1 = left_x + width;
    let cx = (left_x + width * 0.5).round().clamp(x0 + 1.0, x1 - 1.0);
    paint_spindle_half(window, cx, x0, center_y, half_h, color);
    paint_spindle_half(window, cx, x1, center_y, half_h, color);
}

/// Paints the subtle luminous right divider shared by frameless sidebar rails.
pub(crate) fn render_right_divider(p: Palette) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let y0 = f32::from(bounds.origin.y);
            let h = f32::from(bounds.size.height);
            if h <= 4. {
                return;
            }
            let x = (f32::from(bounds.origin.x) + f32::from(bounds.size.width) - 1.5).round();
            let y1 = (y0 + h * 0.45).round();
            let y2 = (y0 + h * 0.65).round();
            let y3 = y0 + h;
            let cool = rail_tint(p);
            let accent = Hsla::from(rgb(p.accent));
            let strength = if p.light { 0.55 } else { 1.0 };
            let cool_mid = cool.opacity(0.55 * strength);
            let accent_hot = accent.opacity(0.75 * strength);
            let segments = [
                (y0, (y1 - y0).max(0.), cool.opacity(0.), cool_mid),
                (y1, (y2 - y1).max(0.), cool_mid, accent_hot),
                (y2, (y3 - y2).max(0.), accent_hot, accent.opacity(0.)),
            ];
            for (line_w, alpha_mul) in [(3.5, 0.24), (1.25, 1.0)] {
                let left = x - line_w * 0.5;
                for (seg_y, seg_h, top_c, bot_c) in segments {
                    if seg_h <= 0.5 {
                        continue;
                    }
                    window.paint_quad(fill(
                        Bounds::new(point(px(left), px(seg_y)), size(px(line_w), px(seg_h))),
                        linear_gradient(
                            180.,
                            linear_color_stop(top_c.opacity(top_c.a * alpha_mul), 0.),
                            linear_color_stop(bot_c.opacity(bot_c.a * alpha_mul), 1.),
                        ),
                    ));
                }
            }
        },
    )
    .absolute()
    .top_0()
    .bottom_0()
    .right_0()
    .w(px(6.))
    .into_any_element()
}

/// Renders the animated underline beam and tapered active spindle for a sidebar category row.
pub(crate) fn render_underline(
    selector_id: String,
    p: Palette,
    enabled: bool,
    hover_t: f32,
    select_t: f32,
) -> AnyElement {
    div()
        .w_full()
        .h(px(6.))
        .debug_selector(move || selector_id.clone())
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let x0 = f32::from(bounds.origin.x);
                    let w = f32::from(bounds.size.width);
                    if w <= 2. {
                        return;
                    }
                    let cy =
                        (f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5).round();
                    let rail = rail_tint(p);
                    let glow_a = if enabled {
                        if p.light { 0.05 } else { 0.09 }
                    } else {
                        0.03
                    };
                    let core_a = if enabled {
                        if p.light { 0.32 } else { 0.28 }
                    } else {
                        0.11
                    };
                    let idle_dim = 1.0 - 0.65 * select_t;
                    paint_symmetric_bar(
                        window,
                        x0,
                        w,
                        cy - 1.5,
                        3.0,
                        rail.opacity(glow_a * idle_dim),
                    );
                    paint_symmetric_bar(
                        window,
                        x0,
                        w,
                        cy - 0.5,
                        1.0,
                        rail.opacity(core_a * idle_dim),
                    );

                    let accent = Hsla::from(rgb(p.accent));
                    if hover_t > 0.005 && select_t < 0.995 {
                        let (hx, hw) = hover_span_bounds(x0, w, hover_t);
                        let fade = (hover_t * 2.5).min(1.0) * (1.0 - select_t * 0.75);
                        let accent_hot = mix_hsla(
                            accent,
                            Hsla::from(rgb(0xffffff)),
                            if p.light { 0.15 } else { 0.35 },
                        );
                        paint_symmetric_bar(
                            window,
                            hx,
                            hw,
                            cy - 2.0,
                            4.0,
                            accent.opacity(0.24 * fade),
                        );
                        paint_symmetric_bar(
                            window,
                            hx,
                            hw,
                            cy - 0.75,
                            1.5,
                            accent.opacity(0.92 * fade),
                        );
                        paint_symmetric_bar(
                            window,
                            hx + hw * 0.22,
                            hw * 0.56,
                            cy - 0.5,
                            1.0,
                            accent_hot.opacity(0.65 * fade),
                        );
                    }

                    if select_t > 0.005 {
                        let accent_hot = mix_hsla(
                            accent,
                            Hsla::from(rgb(0xffffff)),
                            if p.light { 0.20 } else { 0.48 },
                        );
                        let span_t = (0.25 + 0.75 * select_t).max(hover_t).clamp(0., 1.);
                        let (sx, sw) = hover_span_bounds(x0, w, span_t);
                        let cap_w = (sw * 0.64).max(4.);
                        let cap_x = sx + (sw - cap_w) * 0.5;
                        window.paint_shadows(
                            Bounds::new(point(px(cap_x), px(cy - 1.0)), size(px(cap_w), px(2.0))),
                            Corners::all(px(1.0)),
                            &[
                                BoxShadow {
                                    color: accent.opacity(
                                        (if p.light { 0.32 } else { 0.56 }) * select_t,
                                    ),
                                    offset: point(px(0.), px(1.5)),
                                    blur_radius: px(5.5),
                                    spread_radius: px(0.),
                                },
                                BoxShadow {
                                    color: accent.opacity(
                                        (if p.light { 0.12 } else { 0.24 }) * select_t,
                                    ),
                                    offset: point(px(0.), px(2.0)),
                                    blur_radius: px(10.),
                                    spread_radius: px(0.),
                                },
                            ],
                        );
                        paint_tapered_spindle(
                            window,
                            sx,
                            sw,
                            cy,
                            1.85 * select_t,
                            accent.opacity(0.98 * select_t),
                        );
                        let core_w = sw * 0.68;
                        let core_x = sx + (sw - core_w) * 0.5;
                        paint_tapered_spindle(
                            window,
                            core_x,
                            core_w,
                            cy,
                            0.85 * select_t,
                            accent_hot.opacity(0.85 * select_t),
                        );
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// Builds the outer left rail container with standard spacing and right luminous divider.
pub(crate) fn render_category_rail_container(
    navigation_width: f32,
    narrow: bool,
    p: Palette,
) -> Div {
    div()
        .relative()
        .w(px(navigation_width))
        .flex_shrink_0()
        .pl(px(if narrow { 6. } else { 14. }))
        .pr(px(if narrow { 8. } else { 16. }))
        .py(px(if narrow { 10. } else { 14. }))
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(render_right_divider(p))
}

/// Renders the icon and label row inside a category item, matching add-on and options sidebars.
pub(crate) fn render_category_row_content(
    icon: &str,
    label: impl Into<SharedString>,
    p: Palette,
    enabled: bool,
    active: bool,
    narrow: bool,
    hover_t: f32,
    select_t: f32,
) -> AnyElement {
    let active_ink = Hsla::from(rgb(p.accent));
    let idle_ink = Hsla::from(rgb(p.text)).opacity(if p.light { 0.84 } else { 0.88 });
    let hover_ink = mix_hsla(Hsla::from(rgb(p.text)), active_ink, 0.22);
    let ink = if !enabled {
        Hsla::from(rgb(p.muted)).opacity(0.45)
    } else {
        let base = mix_hsla(idle_ink, hover_ink, hover_t);
        mix_hsla(base, active_ink, select_t)
    };

    let icon_wrap = div()
        .w(px(22.))
        .h(px(22.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .when(select_t > 0.05 && enabled, |d| {
            d.rounded_full().shadow(vec![BoxShadow {
                color: active_ink.opacity((if p.light { 0.18 } else { 0.34 }) * select_t),
                offset: point(px(0.), px(0.)),
                blur_radius: px(6.),
                spread_radius: px(-3.),
            }])
        })
        .child(icon_colored(icon, ink).size(px(if narrow { 16. } else { 18. })));

    div()
        .w_full()
        .px(px(if narrow { 4. } else { 8. }))
        .pt(px(9.))
        .pb(px(8.))
        .flex()
        .items_center()
        .gap(px(if narrow { 9. } else { 13. }))
        .text_size(px(if narrow { 12. } else { 13.5 }))
        .line_height(relative(1.25))
        .font_weight(if active {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .text_color(ink)
        .child(icon_wrap)
        .child(div().flex_1().min_w_0().child(label.into()))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::rail_tint;
    use crate::widgets::theme::Palette;
    use gpui::{Hsla, Rgba, rgb};
    use peligames_desktop::interface::{Accent, Appearance, Preferences};

    #[core::prelude::v1::test]
    fn rail_tint_follows_accent_and_is_lighter_tone() {
        let palette_for = |accent, appearance| {
            Palette::from_preferences(
                &Preferences {
                    accent,
                    appearance,
                    ..Default::default()
                },
                None,
            )
        };

        let red_dark = palette_for(Accent::Red, Appearance::Dark);
        let blue_dark = palette_for(Accent::Blue, Appearance::Dark);
        assert_ne!(Rgba::from(rail_tint(red_dark)), Rgba::from(rail_tint(blue_dark)));

        for palette in [
            red_dark,
            blue_dark,
            palette_for(Accent::Red, Appearance::Light),
            palette_for(Accent::Blue, Appearance::Light),
        ] {
            let base_hsla = Hsla::from(rgb(palette.accent));
            let base = Rgba::from(base_hsla);
            let tint_hsla = rail_tint(palette);
            let tint = Rgba::from(tint_hsla);
            assert!(tint.r >= base.r && tint.g >= base.g && tint.b >= base.b);
            assert!(tint_hsla.l > base_hsla.l);
        }

        let red_rgba = Rgba::from(rail_tint(red_dark));
        let blue_rgba = Rgba::from(rail_tint(blue_dark));
        assert!(red_rgba.r > red_rgba.b);
        assert!(blue_rgba.b > blue_rgba.r);
    }
}
