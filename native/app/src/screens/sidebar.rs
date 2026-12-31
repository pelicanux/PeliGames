//! Line-for-line navigation destinations and labels from ModernShell.tsx.
use super::dock::{
    BOTTOM_DOCK_ITEM_HEIGHT, SIDE_ICON_INSET, SIDE_ROW_PAD, SIDE_TEXT, SIDE_TEXT_GAP, look,
};
use crate::{
    navigation::*,
    state::Shell,
    widgets::{icons::*, palette},
};
use gpui::{prelude::*, *};
use peligames_desktop::{dock::Position, sidebar::Mode};

impl Shell {
    /// The time that `nav_motion` is asked with.
    pub(crate) fn motion_time(&self) -> f64 {
        self.animation_epoch.elapsed().as_secs_f64()
    }

    /// Whether `target` is the page that is open.
    pub(crate) fn is_at(&self, target: NavDestination, cx: &App) -> bool {
        match target {
            NavDestination::Settings(page) => {
                self.route == Route::Settings && self.settings_page == page
            }
            NavDestination::Page(route) => self.route == route,
            NavDestination::Social => self.social.read(cx).is_open(),
        }
    }

    pub(crate) fn nav_item(
        &self,
        target: NavDestination,
        drawing: &str,
        label: String,
        hint: String,
        badge: usize,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let hint_key = format!("{target:?}");
        let horizontal = self.dock_position() == Position::Bottom;
        let named = !horizontal && self.sidebar_frame.labels > 0.5;
        let hint_text = if hint.is_empty() || hint == label {
            label.clone()
        } else if named {
            hint
        } else {
            format!("{label}\n{hint}")
        };
        let hint_anchor = self.hints.register(hint_key.clone(), hint_text);
        let selected = !self.dock_launcher_selected() && self.is_at(target, cx);
        let hover = self.nav_motion.borrow_mut().sample(
            &format!("{target:?}"),
            self.nav_hover == Some(target),
            self.motion_time(),
            self.preferences.reduce_motion,
        );
        let look = self.dock_highlight(&hint_key, self.nav_hover == Some(target), selected, cx);
        let ink = look.ink;
        let underline = look.underline(&hint_key, cx);
        let arrow = look::arrow(horizontal, if horizontal { 2. } else { 3. }, look.selected, ink);
        div()
            .id(SharedString::from(format!("nav-{target:?}")))
            .track_focus(&self.nav_focus[&target])
            .tab_index(0)
            .relative()
            .child(crate::widgets::hint::anchor(hint_anchor))
            .child(underline)
            .when(horizontal, |d| {
                d.w(px(46.)).h(px(BOTTOM_DOCK_ITEM_HEIGHT)).justify_center()
            })
            .when(!horizontal, |d| {
                d.w_full()
                    .gap(px(SIDE_TEXT_GAP))
                    .pl(px(SIDE_ICON_INSET))
                    .pr(px(12.))
                    .py(px(SIDE_ROW_PAD))
            })
            .flex_shrink_0()
            .flex()
            .items_center()
            .rounded(px(12.))
            .font_family(crate::widgets::typography::BODY)
            .cursor_pointer()
            .text_color(ink)
            .child(if horizontal {
                arrow.top(px(5.)).left(px(17.))
            } else {
                arrow.left(px(-4.)).top(px(SIDE_ROW_PAD + 7.))
            })
            .on_hover(cx.listener(move |s, over, _, cx| {
                if *over {
                    s.nav_hover = Some(target);
                    s.begin_hint(&format!("{target:?}"), false, cx);
                } else if s.nav_hover == Some(target) {
                    s.nav_hover = None;
                    s.hints.leave(&format!("{target:?}"));
                }
                cx.notify();
            }))
            .child(self.dock_shortcut_icon(
                drawing,
                ink,
                horizontal,
                hover.scale,
                cx,
            ))
            .when(!horizontal, |d| {
                d.child(
                    look::title(label, px(SIDE_TEXT))
                        .flex_1()
                        .min_w_0()
                        .opacity(self.sidebar_frame.labels),
                )
            })
            .when(!horizontal && badge > 0, |b| {
                b.child(
                    look::title(badge.to_string(), px(21.))
                        .flex_shrink_0()
                        .opacity(0.75 * self.sidebar_frame.labels),
                )
            })
            .when(self.keyboard_navigation, |b| {
                b.focus(|b| {
                    b.shadow(vec![BoxShadow {
                        color: Hsla::from(rgb(palette(cx).accent)).blend(white().opacity(0.4)),
                        offset: point(px(0.), px(0.)),
                        blur_radius: px(0.),
                        spread_radius: px(2.),
                    }])
                })
            })
            .on_key_down(cx.listener(move |s, event: &KeyDownEvent, _, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    s.activate_dock_app(target, cx);
                    cx.stop_propagation();
                }
            }))
            .on_click(cx.listener(move |s, _, _, cx| s.activate_dock_app(target, cx)))
    }

    pub fn sidebar(&self, mode: Mode, cx: &mut Context<Self>) -> Stateful<Div> {
        let look::Highlight { ink: toggle_ink, .. } =
            self.dock_highlight("toggle", self.toggle_hover, false, cx);
        let toggle_label = self.i18n.modern(if mode == Mode::Rail {
            "expand"
        } else {
            "collapse"
        });
        let toggle_anchor = self.hints.register("sidebar-toggle".into(), toggle_label.clone());
        let colors = palette(cx);
        let position = self.dock_position();
        let horizontal = position == Position::Bottom;
        let list = self.dock_contents(horizontal, cx);
        super::dock::glass::surface(
            div().id("sidebar"),
            colors,
            self.preferences.interface.windows,
        )
        .debug_selector(|| "sidebar".into())
        // The expanded rail overlays the library; its empty areas are a hitbox too.
        .occlude()
        .child(crate::widgets::hint::anchor(self.dock.bounds.clone()))
        .track_focus(&self.sidebar_focus)
        .tab_group()
        .tab_index(0)
        .tab_stop(false)
        .relative()
        .when(!horizontal, |d| {
            d.h_full()
                .w(px(self.sidebar_frame.width))
                .px(px(12.))
                .py(px(12.))
                .flex_col()
        })
        .when(horizontal, |d| {
            d.w_full()
                .h(px(64.))
                .px(px(12.))
                .items_center()
                .border_t_1()
        })
        .flex_shrink_0()
        .flex()
        .gap(px(7.))
        .overflow_hidden()
        .when(!horizontal && position == Position::Left, |d| {
            d.border_r_1()
        })
        .when(!horizontal && position == Position::Right, |d| {
            d.border_l_1()
        })
        .border_color(colors.line)
        .when(!horizontal && mode == Mode::Rail, |b| {
            let radius = px(18. * self.sidebar_frame.overlay);
            if position == Position::Right {
                b.rounded_tl(radius).rounded_bl(radius)
            } else {
                b.rounded_tr(radius).rounded_br(radius)
            }
        })
        .when(
            !horizontal && mode == Mode::Rail && !colors.performance,
            |b| {
                b.shadow(vec![BoxShadow {
                    color: Hsla::from(rgba(0x00000059)).opacity(self.sidebar_frame.overlay),
                    offset: point(
                        px(if position == Position::Right {
                            -18.
                        } else {
                            18.
                        }),
                        px(0.),
                    ),
                    blur_radius: px(44.),
                    spread_radius: px(0.),
                }])
            },
        )
        .on_hover(cx.listener(|s, over, _, cx| {
            s.sidebar_hover = *over;
            cx.notify();
        }))
        .on_scroll_wheel(cx.listener(|s, _, _, cx| {
            s.hints.close();
            cx.notify();
        }))
        .child(self.dock_menu_button(horizontal, cx))
        .child(list)
        .when(!horizontal, |d| {
            d.child(
                div()
                    .flex_shrink_0()
                    .child(
                        div()
                            .id("sidebar-toggle")
                            .relative()
                            .child(crate::widgets::hint::anchor(toggle_anchor))
                            .track_focus(&self.sidebar_toggle_focus)
                            .tab_index(0)
                            .on_key_down(cx.listener(move |s, event: &KeyDownEvent, _, cx| {
                                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                    s.preferences.sidebar_collapsed = mode.toggle();
                                    s.save_preferences(cx);
                                    cx.stop_propagation();
                                }
                            }))
                            .text_color(toggle_ink)
                            .on_hover(cx.listener(|s, over, _, cx| {
                                s.toggle_hover = *over;
                                if *over {
                                    s.begin_hint("sidebar-toggle", false, cx);
                                } else {
                                    s.hints.leave("sidebar-toggle");
                                }
                                cx.notify();
                            }))
                            .flex()
                            .items_center()
                            .gap(px(SIDE_TEXT_GAP))
                            .pl(px(SIDE_ICON_INSET))
                            .pr(px(12.))
                            .py(px(SIDE_ROW_PAD))
                            .cursor_pointer()
                            .child(nav_icon(
                                cx,
                                "collapse",
                                toggle_ink,
                                1.,
                                self.sidebar_frame.rotation,
                            ))
                            .child(
                                look::title(toggle_label, px(20.)).opacity(self.sidebar_frame.labels),
                            )
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.preferences.sidebar_collapsed = mode.toggle();
                                s.save_preferences(cx);
                            })),
                    ),
            )
        })
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests {
    use crate::{
        navigation::{NavDestination, Route},
        state::Shell,
    };
    use gpui::{
        Context, Entity, IntoElement, Modifiers, MouseButton, Render, TestAppContext, Window, div,
        point, prelude::*, px, rgb,
    };
    use peligames_desktop::sidebar::Mode;
    struct Probe {
        shell: Entity<Shell>,
        clicks: usize,
    }
    impl Render for Probe {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let sidebar = self.shell.update(cx, |s, cx| {
                s.sidebar_frame.width = 232.;
                s.sidebar_frame.slot = 76.;
                s.sidebar_frame.overlay = 1.;
                s.sidebar_frame.mode = Mode::Rail;
                s.sidebar_frame.peek = true;
                s.sidebar_frame.labels = 1.;
                s.sidebar(Mode::Rail, cx)
            });
            div()
                .size_full()
                .relative()
                .child(
                    div()
                        .id("behind-sidebar")
                        .absolute()
                        .inset_0()
                        .bg(rgb(0x223344))
                        .on_mouse_down(MouseButton::Left, cx.listener(|s, _, _, _| s.clicks += 1)),
                )
                .child(div().absolute().left_0().top_0().h_full().child(sidebar))
        }
    }
    #[gpui::test]
    fn sidebar_empty_regions_occlude_library_but_navigation_still_works(cx: &mut TestAppContext) {
        let root =
            std::env::temp_dir().join(format!("peligames-sidebar-hitbox-{}", std::process::id()));
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(root.clone());
        let services = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
        let (probe, cx) = cx.add_window_view(|w, cx| {
            let shell = cx.new(|cx| Shell::new(services, root.join("home"), w, cx));
            Probe { shell, clicks: 0 }
        });
        cx.run_until_parked();
        // Top padding and the section heading are not navigation buttons, but still cover the page.
        for point in [point(px(150.), px(5.)), point(px(150.), px(28.))] {
            cx.simulate_click(point, Modifiers::default());
        }
        cx.update(|_, cx| assert_eq!(probe.read(cx).clicks, 0));
        let target = cx.update(|_, cx| {
            let shell = probe.read(cx).shell.read(cx);
            shell.hints.anchors.borrow()[&format!("{:?}", NavDestination::Page(Route::Install))]
                .bounds
                .get()
                .center()
        });
        cx.simulate_click(target, Modifiers::default());
        cx.update(|_, cx| {
            let shell = probe.read(cx).shell.read(cx);
            assert_eq!(shell.route, Route::Install, "it opens the form at once");
        });
        cx.simulate_click(point(px(400.), px(200.)), Modifiers::default());
        cx.update(|_, cx| assert_eq!(probe.read(cx).clicks, 1));
        cx.run_until_parked();
        let play_group = cx
            .debug_bounds("sidebar-play-group")
            .expect("play heading strip");
        let shell = cx.update(|_, cx| probe.read(cx).shell.clone());
        shell.update(cx, |s, cx| {
            s.route = Route::Settings;
            cx.notify();
        });
        cx.run_until_parked();
        let settings_group = cx
            .debug_bounds("sidebar-play-group")
            .expect("play heading strip in settings");
        assert_eq!(
            play_group, settings_group,
            "settings must preserve the play heading space"
        );
    }
}
