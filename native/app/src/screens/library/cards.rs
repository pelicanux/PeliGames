use super::artwork::{artwork, artwork_styled, available, generic_cover, generic_source};
use super::*;
use crate::cover_label::LabelText;
use crate::widgets::{cover_frame::CoverFrame, icons::icon_colored, neon, typography};
use std::path::Path;

pub(crate) fn launcher(_cx: &App, name: &str, size: f32) -> Option<AnyElement> {
    if name == "PeliGames" {
        return Some(crate::widgets::brand::logo(size).into_any_element());
    }

    let asset = match name {
        "Steam" => "library-steam",
        "Heroic" => "library-heroic",
        "Lutris" => "library-lutris",
        "Faugus" => "library-faugus",
        "Bottles" => "library-bottles",
        "Epic Games" => "library-epic",
        "Battle.net" => "battle-net",
        _ => return None,
    };
    if matches!(name, "Lutris" | "Faugus") {
        return Some(
            crate::widgets::artwork::artwork(&format!("{asset}.svg"))
                .size(px(size))
                .into_any_element(),
        );
    }
    Some(
        icon_colored(asset, rgb(0xffffff))
            .size(px(size))
            .into_any_element(),
    )
}
pub(crate) fn library_launcher(cx: &App, name: &str, size: f32) -> Option<AnyElement> {
    if name == "PeliGames" {
        Some(crate::widgets::brand::solid_logo(size).into_any_element())
    } else {
        launcher(cx, name, size)
    }
}

pub(crate) fn platform(
    game: &LibraryGame,
    offset: f32,
    scale: f32,
    list: bool,
    cx: &App,
) -> Option<AnyElement> {
    platform_badge(game, scale, list).map(|badge| {
        let badge = if neon::active(cx) { neon::badge(badge) } else { badge };
        badge.right(px(offset)).bottom(px(offset)).into_any_element()
    })
}

fn platform_badge(game: &LibraryGame, scale: f32, list: bool) -> Option<Div> {
    use peligames_scene::CoverPlatform;
    let drawing = match CoverPlatform::from_kind(game.platform.as_deref()) {
        CoverPlatform::Windows => "library-windows",
        CoverPlatform::Linux => "library-linux",
        CoverPlatform::None => return None,
    };
    Some(
        div()
            .absolute()
            .size(px(if list { 21. } else { 24. } * scale))
            .rounded(px(4. * scale))
            .border_1()
            .border_color(rgba(0xb4b9c240))
            .bg(rgba(0x0a0c12b3))
            .flex()
            .items_center()
            .justify_center()
            .child(
                icon_colored(drawing, rgb(0xa4a9b2))
                    .size(px(if drawing == "library-linux" {
                        if list { 17. * scale } else { 19. * scale }
                    } else {
                        if list { 15. * scale } else { 16. * scale }
                    }))
                    .opacity(0.8),
            ),
    )
}

/// How much of the collection a game takes: its cover with the texts under it or, in the list, its
/// line, which is never smaller than the picture and its border.
pub(super) fn card_height(width: f32, list: bool, scale: f32) -> f32 {
    if list { (76. * scale).max(72. * scale + 2.) } else { width * 1.5 + 47.25 * scale + 2. }
}

impl Shell {
    /// The picture of a game that was played recently. The cover, or else a drawing of the
    /// launcher, only takes the place of a banner that will not come.
    pub(crate) fn recent_banner<'a>(&self, game: &'a LibraryGame) -> Option<&'a str> {
        let waiting = game.info.launcher == "Steam"
            && !self.library_runtime.banner_done.contains(game.id());
        available(&game.banner_url).or_else(|| {
            let cover = || available(&game.info.cover_url);
            (!waiting).then(|| cover().unwrap_or_else(|| generic_source(&game.info.name)))
        })
    }
    pub(super) fn library_card(
        &self,
        index: usize,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let game = self.games[index].clone();
        let scale = self.preferences.scale;
        let list = self.preferences.library_list;
        let launchable = game.is_launchable();
        let active = self.library_execution.is_active(game.id());
        let focus = &self.library_runtime.focus[&(model::identity(&game), false)].handle;
        let pointer_over = self.library_runtime.hovered == Some(index);
        let keyboard_focus = self.keyboard_navigation && focus.contains_focused(window, cx);
        let hovered = pointer_over || keyboard_focus;
        let (wave, frame) = (neon::active(cx), CoverFrame::of(cx));
        let status = self.game_status(game.id());
        let caption = if let Some(caption) = self.status_caption(game.id()) {
            caption
        } else {
            let caption = self.library_played(&game);
            if caption.is_empty() {
                if game.info.launcher == "PeliGames" {
                    game.executable
                        .as_deref()
                        .and_then(|s| Path::new(s).file_name())
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| game.info.launcher.clone())
                } else {
                    game.info.launcher.clone()
                }
            } else {
                caption
            }
        };
        let is_away = self.is_cover_away(&game) || self.is_cover_launched_away(&game);
        // In the grid the cover goes into the console, and nothing else is over it.
        let console = if is_away || list { None } else { self.console(game.id()) };
        let held_there = console.is_some();
        let active_hold = self.active_hold_for(&game);
        let (hold_scale, hold_dx, hold_dy) = self.card_hold_transform(&game);
        let hold_scale = match &console {
            Some(console) => hold_scale * console.zoom(),
            None => hold_scale,
        };
        let hold_dim = match active_hold {
            Some((peligames_desktop::interface::LaunchEffect::Particles, p))
                if !self.preferences.reduce_motion =>
            {
                (1.0 - p * 0.95).clamp(0.05, 1.0)
            }
            _ => 1.0,
        };
        let identity = model::identity(&game);
        let portrait_bounds = self.library_runtime.portrait_bounds.clone();
        // modern.css: 1rem outer radius, inset by the one-pixel border.
        let inner_radius = (16. * scale - 1.).max(0.);
        let art_corners = if wave {
            neon::corners(1.)
        } else if let Some(frame) = frame {
            Corners::from(frame.corner())
        } else {
            Corners::from(inner_radius)
        };
        let art = artwork_styled(
            game.info.cover_url.as_deref(),
            art_corners,
            if list { 48. * scale } else { width - 2. },
            if list { 72. * scale } else { width * 1.5 - 2. },
            false,
            is_away,
        );
        let held_corners = art_corners.map(|radius| *radius * hold_scale);
        let has_art = art.is_some();
        let bounds = self.scene.bounds.clone();
        let latest = if is_away || held_there {
            None
        } else {
            self.scene
                .latest
                .as_ref()
                .filter(|(i, _, _)| *i == index && self.scene.active == Some(index))
                .map(|(_, image, pose)| (image.clone(), *pose))
        };
        let has_3d = !list && latest.is_some();
        let pose = latest.as_ref().map(|(_, p)| *p).unwrap_or_default();
        let half_w = width * 0.5;
        let half_h = width * 0.75;
        let store_in_scene = has_3d && self.scene.active_appearance.overlay.has_launcher();
        let store_shift = if has_3d && !store_in_scene {
            pose.project_offset(-half_w + 32. * scale, half_h - 18. * scale)
        } else {
            (0., 0.)
        };
        let portrait_w = if list {
            48. * scale
        } else {
            (width - 2.).max(0.)
        };
        let portrait_h = if list { 72. * scale } else { width * 1.5 - 2. };
        // Match the centers painted by cover.wgsl using the displayed frame's pose.
        let control_offset = |inset: f32, bottom: bool| {
            has_3d.then(|| {
                let x = portrait_w * 0.5 - inset * scale;
                let y = portrait_h * 0.5 - inset * scale;
                pose.project_offset(x, if bottom { y } else { -y })
            })
        };
        let portrait_inner = div()
            .relative()
            .w(px(portrait_w * hold_scale))
            .h(px(portrait_h * hold_scale))
            .flex_shrink_0()
            .when(!has_3d, |d| {
                neon::rounded(d, held_corners).overflow_hidden()
            })
            .when(is_away, |d| d.opacity(0.45))
            .when(!is_away && hold_dim < 0.999, |d| d.opacity(hold_dim))
            .when(latest.is_none() && !has_art, |d| {
                d.children(generic_cover(&game.info.name, held_corners))
            })
            .when(latest.is_none(), |d| d.children(art))
            .child(
                canvas(
                    move |rect, _, _| {
                        if let Ok(mut map) = bounds.lock() {
                            map.insert(index, rect);
                        }
                        portrait_bounds.borrow_mut().insert(identity.clone(), rect);
                    },
                    move |rect, _, window, _| {
                        if let Some((image, _)) = latest {
                            let bleed_x = rect.size.width * peligames_scene::BLEED_MARGIN;
                            let bleed_y = rect.size.height * peligames_scene::BLEED_MARGIN;
                            let bounds = Bounds::from_corners(
                                point(rect.left() - bleed_x, rect.top() - bleed_y),
                                point(rect.right() + bleed_x, rect.bottom() + px(9. * scale)),
                            );
                            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                                crate::scene_bridge::paint_cover_scene(window, rect, image);
                            });
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
            .when(!has_art && !list && !(has_3d && self.scene.has_label()), |d| {
                let text = LabelText::library(scale);
                let (dx, dy) = pose.project_offset(0., -half_h + 25. * scale);
                let inset = width * peligames_scene::LABEL_INSET;
                d.child(
                    div()
                        .absolute()
                        .top(px(text.top + dy))
                        .left(px(inset + dx))
                        .right(px(inset - dx))
                        .truncate()
                        .text_color(white())
                        .text_size(px(text.letters))
                        .font_weight(FontWeight::BOLD)
                        .child(game.info.name.clone()),
                )
            })
            .when(!has_3d && !held_there && ((!hovered && !active) || !launchable), |d| {
                d.children(platform(&game, 8. * scale, scale, list, cx))
            });
        let outer_radius = 16. * scale;
        let room = size(px(portrait_w), px(portrait_h));
        let stoppable = hovered && console.as_ref().is_some_and(|console| console.can_stop);
        let portrait_inner = match &console {
            Some(console) => console.hold(portrait_inner, room, stoppable, cx).into_any_element(),
            None => portrait_inner.into_any_element(),
        };
        let portrait = div()
            .relative()
            .w(px(portrait_w))
            .h(px(portrait_h))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .child(portrait_inner)
            .when(list, |d| {
                d.children(self.card_hold_overlay(
                    &game,
                    inner_radius,
                    false,
                    (portrait_w, portrait_h),
                    cx,
                ))
            });
        let mut cover = div()
            .id(SharedString::from(format!("library-cover-{index}")))
            .debug_selector(move || format!("library-cover-{index}"))
            .track_focus(focus)
            .relative()
            .left(px(hold_dx))
            .top(px(hold_dy))
            .w_full()
            .rounded(px(outer_radius))
            .border_1()
            .border_color(if has_3d || held_there {
                transparent_black()
            } else if is_away {
                rgba(0xffffff1f).into()
            } else {
                rgba(0xffffff1a).into()
            })
            .bg(if has_3d || held_there {
                transparent_black()
            } else {
                palette(cx).card2.into()
            })
            .when(
                !list && !has_3d && !held_there && !is_away && self.launch_teleport.is_none(),
                |d| {
                    d.shadow(vec![BoxShadow {
                        color: rgba(0x0000004d).into(),
                        offset: point(px(0.), px(8. * scale)),
                        blur_radius: px(20. * scale),
                        spread_radius: px(0.),
                    }])
                },
            )
            .cursor_pointer()
            .when(list, |d| d.overflow_hidden())
            .when(!has_3d && !held_there && !is_away && !wave, |d| {
                d.hover(|d| d.border_color(Hsla::from(rgb(palette(cx).accent)).opacity(0.7)))
            })
            .when_some(frame.filter(|_| !has_3d && !held_there), |d, frame| frame.card(d))
            .when(wave && !has_3d && !held_there, |d| {
                let lit = if hovered && !is_away { 1. } else { 0. };
                neon::card(d, lit, cx)
            })
            .child(portrait)
            .when(!list, |d| {
                d.children(self.card_hold_overlay(
                    &game,
                    outer_radius,
                    true,
                    (width, width * 1.5),
                    cx,
                ))
            })
            .on_hover(cx.listener(move |s, over, w, cx| {
                let over = *over && s.route == Route::Library && s.launch_teleport.is_none();
                if over {
                    s.library_runtime.hovered = Some(index);
                    s.library_runtime.mods.leave_button();
                    if !s.preferences.library_list && !is_away {
                        s.enter_cover(index, w.mouse_position(), cx);
                    }
                } else {
                    if s.library_runtime.hovered == Some(index) {
                        s.library_runtime.hovered = None;
                    }
                    if s.scene.surface == crate::scene_bridge::CoverSurface::Library
                        && s.scene.hovered == Some(index)
                    {
                        s.leave_cover(index, cx);
                    }
                }
                cx.notify();
            }))
            .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                if s.route == Route::Library
                    && s.library_runtime.hovered == Some(index)
                    && !s.preferences.library_list
                    && !is_away
                {
                    s.request_cover(index, e.position, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                    s.begin_cover_hold(index, e.position, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    s.cancel_cover_hold(cx);
                    s.open_library_context(index, false, e.position, w, cx);
                    cx.stop_propagation();
                }),
            )
            .on_click(cx.listener(move |s, e: &ClickEvent, _, cx| {
                if matches!(e, ClickEvent::Mouse(_)) && s.take_suppressed_hold_click(index) {
                    s.cancel_cover_hold(cx);
                    cx.stop_propagation();
                    return;
                }
                s.library_open(index, cx);
            }))
            .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
                if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                    s.library_open(index, cx);
                    s.details_runtime.opened_with_keyboard = true;
                    cx.stop_propagation();
                }
            }));
        if held_there {
            let label = self.i18n.section("gameExecution", "cancel");
            cover = cover.children(stoppable.then(|| super::actions::stop_key(index, label, room, cx)));
        } else if launchable && !is_away && (active || hovered) && !self.open_with_mods(game.id()) {
            cover = cover.child(super::actions::quick_play(
                index,
                false,
                active,
                self.library_execution.is_stopping(game.id()),
                1.,
                scale,
                control_offset(27., true),
                cx,
            ));
        }
        if !is_away && !held_there {
            let [right, bottom] = peligames_scene::CoverOverlay::MODS;
            let lift = has_3d.then(|| {
                let (x, y) = (portrait_w * 0.5 - right * scale, portrait_h * 0.5 - bottom * scale);
                pose.project_offset(x, y)
            });
            let mods = self.cover_mods_button(index, hovered, lift, cx);
            cover = cover.children(mods);
        }
        if status == Some("running") && list && !is_away {
            cover = cover.child(running::running_frame(px(outer_radius), scale, cx));
        }
        if wave && !has_3d && !held_there {
            cover = cover.child(neon::frame(if hovered && !is_away { 1. } else { 0. }));
        }
        if let Some(frame) = frame.filter(|_| !has_3d && !held_there) {
            cover = cover.child(frame.draw(if hovered && !is_away { 1. } else { 0. }));
        }
        if list {
            cover = cover.flex().items_center().min_h(px(card_height(width, true, scale))).child(
                div()
                    .min_w_0()
                    .flex_1()
                    .ml(px(22. * scale))
                    .child(
                        div()
                            .text_ellipsis()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(13.5 * scale))
                            .line_height(px(20.25 * scale))
                            .child(game.info.name.clone()),
                    )
                    .child(
                        div()
                            .mt(px(2.))
                            .text_size(px(12. * scale))
                            .line_height(px(18. * scale))
                            .text_color(rgb(palette(cx).muted))
                            .child(caption.clone()),
                    ),
            );
        } else if !is_away {
            let (favorite_dx, favorite_dy) = match &console {
                Some(console) => {
                    let (inside, down) = console.corner(room);
                    (-f32::from(inside), f32::from(down))
                }
                None => control_offset(24., false).unwrap_or_default(),
            };
            let favorite_hit_padding = 2. * scale;
            cover = cover
                .when(!store_in_scene && !held_there, |d| d.child(
                    div()
                        .absolute()
                        .left(px(8. * scale + store_shift.0))
                        .bottom(px(8. * scale - store_shift.1))
                        .flex()
                        .items_center()
                        .gap(px(4. * scale))
                        .px(px(5. * scale))
                        .h(px(20. * scale))
                        .rounded_full()
                        .bg(rgba(0x00000094))
                        .when(wave, neon::badge)
                        .text_color(rgb(0xffffff))
                        .text_size(px(11. * scale))
                        .font_weight(FontWeight::BOLD)
                        .line_height(px(16. * scale))
                        .children(library_launcher(cx, &game.info.launcher, 12. * scale))
                        .child(game.info.launcher.clone()),
                ))
                .when(hovered || game.favorite, |d| d.child(
                    div()
                        .id(SharedString::from(format!("library-favorite-{index}")))
                        .debug_selector(move || format!("library-favorite-{index}"))
                        .tab_index(0)
                        .absolute()
                        .right(px(-favorite_hit_padding - favorite_dx))
                        .top(px(-favorite_hit_padding + favorite_dy))
                        .size(px(52. * scale))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(!has_3d, |target| {
                            target.child(
                                div()
                                    .size(px(32. * scale))
                                    .rounded_full()
                                    .bg(rgba(0x00000080))
                                    .when(wave, neon::favorite)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        icon_colored(
                                            if game.favorite {
                                                "library-heart-filled"
                                            } else {
                                                "library-heart"
                                            },
                                            rgb(if wave {
                                                neon::FAVORITE_INK
                                            } else if game.favorite {
                                                0xff5c8a
                                            } else {
                                                0xffffff
                                            }),
                                        )
                                        .size(px(18.5 * scale)),
                                    ),
                            )
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |s, e: &ClickEvent, _, cx| {
                            // The keyboard already answered when the key went down.
                            if matches!(e, ClickEvent::Mouse(_)) {
                                s.library_favorite(index, cx);
                            }
                            cx.stop_propagation();
                        }))
                        .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
                            if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                                s.library_favorite(index, cx);
                                cx.stop_propagation();
                            }
                        })),
                ));
        }
        div()
            .id(SharedString::from(format!("game-{index}")))
            .debug_selector(move || format!("game-{index}"))
            .w(px(width))
            .when(!list, |d| d.relative().h(px(card_height(width, false, scale))))
            .min_w_0()
            .child(cover)
            .when(!list, |d| {
                d.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(width * 1.5 + 9. * scale))
                        .px(px(2.))
                        .child(
                            div()
                                .text_ellipsis()
                                .font_family(typography::display(cx))
                                .when(wave, |d| d.text_color(rgb(neon::CAPTION)))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(13.5 * scale))
                                .line_height(px(20.25 * scale))
                                .child(game.info.name),
                        )
                        .child(
                            div()
                                .mt(px(2.))
                                .text_ellipsis()
                                .text_size(px(12. * scale))
                                .line_height(px(18. * scale))
                                .text_color(rgb(if wave {
                                    neon::CAPTION_NOTE
                                } else {
                                    palette(cx).muted
                                }))
                                .child(caption),
                        ),
                )
            })
            .into_any_element()
    }
    pub(super) fn library_recent(
        &self,
        index: usize,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let game = self.games[index].clone();
        let scale = self.preferences.scale;
        let status = self.game_status(game.id());
        let active = status.is_some();
        let focus = &self.library_runtime.focus[&(model::identity(&game), true)].handle;
        let hovered = self.library_runtime.recent_hovered == Some(index)
            || (self.keyboard_navigation && focus.contains_focused(window, cx));
        let progress = self
            .library_runtime
            .recent_hover_anim
            .get(&index)
            .copied()
            .unwrap_or(if hovered { 1. } else { 0. });
        let ease = if self.preferences.reduce_motion {
            if hovered { 1. } else { 0. }
        } else {
            let t = progress.clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        let (wave, frame) = (neon::active(cx), CoverFrame::of(cx));
        let art_corners = if wave {
            neon::corners(1.)
        } else if let Some(frame) = frame {
            Corners::from(frame.corner())
        } else {
            Corners::from((18. * scale - 1.).max(0.))
        };
        let border_base = palette(cx).line;
        let mut border_accent = rgb(palette(cx).accent);
        border_accent.a *= 0.55;
        let border_color = Rgba {
            r: border_base.r + (border_accent.r - border_base.r) * ease,
            g: border_base.g + (border_accent.g - border_base.g) * ease,
            b: border_base.b + (border_accent.b - border_base.b) * ease,
            a: border_base.a + (border_accent.a - border_base.a) * ease,
        };
        let art = artwork(
            self.recent_banner(&game),
            art_corners,
            width - 2.,
            148. * scale - 2.,
            true,
        );
        div()
            .id(SharedString::from(format!("recent-{index}")))
            .debug_selector(move || format!("recent-{index}"))
            .track_focus(focus)
            .relative()
            .top(px(-3. * ease))
            .w(px(width))
            .h(px(148. * scale))
            .rounded(px(18. * scale))
            .border_1()
            .border_color(border_color)
            .bg(palette(cx).card2)
            .overflow_hidden()
            .when(status == Some("running"), |d| d.shadow(running::running_glow(scale, cx)))
            .when(wave, |d| neon::card(d, ease, cx))
            .when_some(frame, |d, frame| frame.card(d))
            .cursor_pointer()
            .children(art)
            // Draw the veil directly: a stretched one-pixel atlas texture
            // can sample neighbouring artwork and introduce horizontal streaks.
            .child(
                neon::rounded(div(), art_corners)
                    .absolute()
                    .inset_0()
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(rgba(0x00000014), 0.28),
                        linear_color_stop(rgba(0x000000d9), 1.),
                    )),
            )
            .when(
                (!hovered && ease < 0.05 && !active) || !game.is_launchable(),
                |d| d.children(platform(&game, 12. * scale, scale, false, cx)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(16. * scale))
                    .right(px(
                        (16. + 46. * ease.max(if active { 1. } else { 0. })) * scale
                    ))
                    .bottom(px(14. * scale))
                    .text_color(rgb(0xffffff))
                    .child(
                        div()
                            .text_ellipsis()
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(16. * scale))
                            .line_height(px(24. * scale))
                            .child(game.info.name.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6. * scale))
                            .mt(px(3. * scale))
                            .text_size(px(12.5 * scale))
                            .line_height(px(20. * scale))
                            .opacity(0.82)
                            .children(library_launcher(cx, &game.info.launcher, 12. * scale))
                            .child(
                                self.status_caption(game.id())
                                    .unwrap_or_else(|| self.library_played(&game)),
                            ),
                    ),
            )
            .when(status == Some("running"), |d| {
                d.child(running::running_frame(art_corners, scale, cx))
            })
            .when(wave, |d| d.child(neon::frame(ease)))
            .children(frame.map(|frame| frame.draw(ease)))
            .on_hover(cx.listener(move |s, over, _, cx| {
                s.library_runtime.recent_hovered = if *over && s.route == Route::Library {
                    Some(index)
                } else {
                    None
                };
                s.library_runtime
                    .recent_hover_last
                    .get_or_insert_with(std::time::Instant::now);
                cx.notify();
            }))
            .when(game.is_launchable(), |d| {
                d.child(super::actions::quick_play(
                    index,
                    true,
                    active,
                    matches!(status, Some("stopping" | "loading")),
                    if active { 1. } else { ease },
                    scale,
                    None,
                    cx,
                ))
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    s.open_library_context(index, true, e.position, w, cx);
                    cx.stop_propagation();
                }),
            )
            .on_click(cx.listener(move |s, _, _, cx| s.library_open(index, cx)))
            .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
                if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                    s.library_open(index, cx);
                    s.details_runtime.opened_with_keyboard = true;
                    cx.stop_propagation();
                }
            }))
            .into_any_element()
    }
}
