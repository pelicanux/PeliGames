//! GameCoverMenu, CoverGameActions and CoverContextMenuPanel, in original order.
use super::context_model::{Action, Menu, Rules, position};
use super::*;
use crate::widgets::icons::icon_colored;
use std::{cell::Cell, rc::Rc};
impl Shell {
    pub(crate) fn dismiss_library_context(&mut self) {
        self.library_runtime.context = None;
    }
    pub(crate) fn open_library_context(
        &mut self,
        index: usize,
        recent: bool,
        cursor: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(game) = self.games.get(index).cloned() else {
            return;
        };
        let return_focus = self.library_runtime.focus[&(model::identity(&game), recent)]
            .handle
            .clone();
        let focus = cx.focus_handle();
        window.focus(&focus);
        self.clear_cover();
        self.library_popup = None;
        self.hints.close();
        self.library_runtime.context = Some(Menu {
            game,
            cursor,
            focus,
            return_focus,
            height: Rc::new(Cell::new(0.)),
        });
        cx.notify();
    }
    pub(crate) fn close_library_context(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(menu) = self.library_runtime.context.take() {
            window.focus(&menu.return_focus);
            cx.notify();
        }
    }
    fn context_row(
        &self,
        action: Action,
        drawing: &str,
        label: String,
        disabled: bool,
        danger: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let unsupported = action == Action::Start
            && self
                .library_runtime
                .context
                .as_ref()
                .is_some_and(|menu| !Rules::for_game(&menu.game).start);
        let hint_key = "cover-menu-unsupported-start";
        let anchor = unsupported.then(|| {
            self.hints.register(
                hint_key.into(),
                self.i18n.section("native-cover-menu", "unsupportedStart"),
            )
        });
        let scale = self.preferences.scale;
        let color = if danger { 0xef4444 } else { palette(cx).text };
        div()
            .id(SharedString::from(format!("cover-menu-{}", action.id())))
            .debug_selector(move || format!("cover-menu-{}", action.id()))
            .when(!disabled, |d| d.focusable())
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(9.))
            .px(px(16. * scale))
            .py(px(8. * scale))
            .text_color(rgb(color))
            .text_size(px(14.4 * scale))
            .line_height(px(21.6 * scale))
            .font_weight(FontWeight::NORMAL)
            .opacity(if disabled { 0.45 } else { 1. })
            .when(!disabled, |d| {
                d.cursor_pointer()
                    .hover(|d| d.bg(Hsla::from(rgb(palette(cx).accent)).opacity(0.12)))
            })
            .child(icon_colored(drawing, rgb(color)).size(px(20.)))
            .child(label)
            .children(anchor.map(crate::widgets::hint::anchor))
            .on_hover(cx.listener(move |s, over, _, cx| {
                if unsupported {
                    if *over {
                        s.begin_hint(hint_key, false, cx);
                    } else {
                        s.hints.leave(hint_key);
                    }
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |s, _, w, cx| {
                if !disabled {
                    s.dispatch_cover_action(action, w, cx);
                }
                cx.stop_propagation();
            }))
            .on_key_down(cx.listener(move |s, e: &KeyDownEvent, w, cx| {
                if !disabled && ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                    s.dispatch_cover_action(action, w, cx);
                    cx.stop_propagation();
                }
            }))
            .into_any_element()
    }
    pub(crate) fn library_context_layer(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.library_runtime.context.clone()?;
        let game = &menu.game;
        let rules = Rules::for_game(game);
        let blocked = self.installation_busy || self.library_runtime.mutation_busy;
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let viewport = window.viewport_size();
        let width = 280_f32.min(f32::from(viewport.width) - 16.).max(1.);
        let max_height = (f32::from(viewport.height) - 66.).max(1.);
        let estimate = (if menu.height.get() > 0. {
            menu.height.get()
        } else {
            480. * scale
        })
        .min(max_height);
        let origin = position(menu.cursor, size(px(width), px(estimate)), viewport);
        let measured = menu.height.clone();
        let entity = cx.entity_id();
        let status = self.game_status(game.id());
        let active = status.is_some();
        let stopping = status == Some("stopping");
        let actions = div()
            .flex()
            .flex_col()
            .py(px(5.))
            .border_b_1()
            .border_color(Hsla::from(rgb(colors.accent)).opacity(0.2))
            .child(self.context_row(
                Action::Start,
                if active {
                    "library-stop"
                } else {
                    "library-play"
                },
                self.i18n.section(
                    "gameExecution",
                    if stopping {
                        "stopping"
                    } else if active {
                        "cancel"
                    } else {
                        "start"
                    },
                ),
                (blocked && !active) || !rules.start || stopping || status == Some("loading"),
                active,
                cx,
            ))
            .child(self.context_row(
                Action::Favorite,
                if game.favorite {
                    "library-heart-filled"
                } else {
                    "library-heart"
                },
                self.i18n.section(
                    "gameGrid",
                    if game.favorite {
                        "unfavorite"
                    } else {
                        "favorite"
                    },
                ),
                false,
                false,
                cx,
            ))
            .when(rules.duplicate, |d| {
                d.child(self.context_row(
                    Action::Duplicate,
                    "library-copy",
                    self.i18n.section("native-cover-menu", "copy"),
                    blocked,
                    false,
                    cx,
                ))
            })
            .child(self.context_row(
                Action::Details,
                "library-info",
                self.i18n.modern("details"),
                false,
                false,
                cx,
            ))
            .child(self.context_row(
                Action::Logs,
                "library-logs",
                self.i18n.section("native-cover-menu", "logs"),
                false,
                false,
                cx,
            ));
        let configured = self.covers.configured;
        let hint_text = if configured { 0x94d8bc } else { 0xe5c783 };
        let hint_border = if configured { 0x34d3993d } else { 0xfbbf243d };
        let hint_bg = if configured { 0x34d3990f } else { 0xfbbf2414 };
        let hint = div()
            .m(px(8. * scale))
            .p(px(10.4 * scale))
            .rounded(px(7.))
            .border_1()
            .border_color(rgba(hint_border))
            .bg(rgba(hint_bg))
            .text_color(rgb(hint_text))
            .text_size(px(12. * scale))
            .line_height(px(18. * scale))
            .child(div().mb(px(8. * scale)).child(self.i18n.section(
                "steamgrid",
                if configured {
                    "configuredHint"
                } else {
                    "missingHint"
                },
            )))
            .child(
                div()
                    .id("cover-menu-configure")
                    .debug_selector(|| "cover-menu-configure".into())
                    .focusable()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(6.4 * scale))
                    .child(icon_colored("connection-externalLink", rgb(hint_text)).size(px(14.)))
                    .child(
                        div()
                            .underline()
                            .child(self.i18n.section("steamgrid", "configure")),
                    )
                    .on_click(
                        cx.listener(|s, _, w, cx| {
                            s.dispatch_cover_action(Action::Configure, w, cx)
                        }),
                    )
                    .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                        if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                            s.dispatch_cover_action(Action::Configure, w, cx);
                            cx.stop_propagation();
                        }
                    })),
            );
        Some(
            div()
                .id("library-cover-context")
                .debug_selector(|| "library-cover-context".into())
                .track_focus(&menu.focus)
                .occlude()
                .absolute()
                // Absolute children start inside native-shell's one-pixel border.
                .left(origin.x - px(1.))
                .top(origin.y - px(1.))
                .w(px(width))
                .max_h(px(max_height))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .font_family(crate::widgets::typography::BODY)
                .rounded(px(10.))
                .border_1()
                .border_color(colors.line)
                .bg(linear_gradient(
                    125.,
                    linear_color_stop(
                        if colors.light {
                            rgba(0xdce4eed6)
                        } else {
                            rgba(0x06090fe6)
                        },
                        0.,
                    ),
                    linear_color_stop(
                        if colors.light {
                            rgba(0xc6d3e4c7)
                        } else {
                            rgba(0x070a11db)
                        },
                        1.,
                    ),
                ))
                .when(!colors.performance, |d| {
                    d.backdrop_blur(px(colors.panel_blur * 1.75))
                })
                .shadow(vec![BoxShadow {
                    color: rgba(0x00000073).into(),
                    offset: point(px(0.), px(10.)),
                    blur_radius: px(28.),
                    spread_radius: px(0.),
                }])
                .on_click(|_, _, cx| cx.stop_propagation())
                .on_mouse_down_out(cx.listener(|s, e: &MouseDownEvent, w, cx| {
                    if e.button == MouseButton::Left {
                        s.close_library_context(w, cx);
                    }
                }))
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.key == "escape" {
                        s.close_library_context(w, cx);
                        cx.stop_propagation();
                    }
                }))
                .child(actions)
                .child(hint)
                .child(self.context_row(
                    Action::ChangeCover,
                    "library-edit",
                    self.i18n.section("gameGrid", "changeCover"),
                    false,
                    false,
                    cx,
                ))
                .child(self.context_row(
                    Action::ResetCover,
                    "repair",
                    self.i18n.section("gameGrid", "resetCover"),
                    false,
                    false,
                    cx,
                ))
                .child(self.context_row(
                    Action::Scan,
                    "search",
                    self.i18n.section("gameGrid", "rescan"),
                    blocked,
                    false,
                    cx,
                ))
                .when(rules.remove, |d| {
                    d.child(
                        self.context_row(
                            Action::Remove,
                            "library-trash",
                            self.i18n
                                .section("ui-game-cover-menu", "remove_from_library"),
                            blocked,
                            true,
                            cx,
                        ),
                    )
                })
                .when(rules.uninstall, |d| {
                    d.child(self.context_row(
                        Action::Uninstall,
                        "library-trash",
                        self.i18n.modern("uninstall"),
                        blocked,
                        true,
                        cx,
                    ))
                })
                .child(
                    canvas(
                        move |bounds, _, cx| {
                            // Canvas inset_0 measures the padding box; add menu border.
                            let h = f32::from(bounds.size.height) + 2.;
                            if (measured.get() - h).abs() > 0.1 {
                                measured.set(h);
                                cx.notify(entity);
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
                .into_any_element(),
        )
    }
    pub(super) fn dispatch_cover_action(
        &mut self,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.library_runtime.context.clone() else {
            return;
        };
        let identity = model::identity(&menu.game);
        self.close_library_context(window, cx);
        let Some(index) = self
            .games
            .iter()
            .position(|g| model::identity(g) == identity)
        else {
            return;
        };
        let rules = Rules::for_game(&self.games[index]);
        let blocked = self.installation_busy || self.library_runtime.mutation_busy;
        if (blocked
            && matches!(
                action,
                Action::Start
                    | Action::Duplicate
                    | Action::Scan
                    | Action::Remove
                    | Action::Uninstall
            ))
            || action == Action::Start && !rules.start
            || action == Action::Duplicate && !rules.duplicate
            || action == Action::Remove && !rules.remove
            || action == Action::Uninstall && !rules.uninstall
        {
            return;
        }
        match action {
            Action::Favorite => self.library_favorite(index, cx),
            Action::Details => self.library_open(index, cx),
            Action::Scan => self.rescan_library(cx),
            Action::Configure => {
                self.settings_page = SettingsPage::Covers;
                self.navigate(Route::Settings, cx);
            }
            Action::ChangeCover => self.pick_library_cover(index, cx),
            Action::ResetCover => self.reset_library_cover(index, cx),
            Action::Remove => {
                let focus = cx.focus_handle();
                window.focus(&focus);
                self.library_runtime.remove_focus = Some(focus);
                self.library_runtime.remove_return_focus = Some(menu.return_focus.clone());
                self.library_runtime.remove_target = Some(self.games[index].clone());
                cx.notify();
            }
            Action::Start => {
                let game = self.games[index].clone();
                self.start_or_stop_game(&game, cx);
            }
            Action::Duplicate => {
                let game = self.games[index].clone();
                self.open_copy_dialog(&game, window, cx);
            }
            Action::Logs => {
                let game = self.games[index].clone();
                self.open_game_logs(&game, window, cx);
            }
            Action::Uninstall => {
                let game = self.games[index].clone();
                self.request_game_uninstall(&game, window, cx);
            }
        }
    }
}
