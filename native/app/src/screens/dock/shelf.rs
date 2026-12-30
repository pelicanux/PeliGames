//! The shortcuts as cartridges on a shelf: one rises under the mouse and fits in when it is chosen.
use super::*;
use crate::{navigation::Route, widgets::icons::icon_colored};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Three in each row.
const COLUMNS: u16 = 3;
const TALL: f32 = 104.;
/// What is over the cartridge at rest, for it to rise.
const ROOM: f32 = 10.;
/// How far it goes down when it is chosen.
const FIT: f32 = 15.;
const FITTING: Duration = Duration::from_millis(150);
/// The groove where the cartridges are.
const GROOVE: f32 = 7.;

const PLASTIC: u32 = 0x8f8ba2;
const PLASTIC_LIT: u32 = 0xcfccdc;
const PLASTIC_LOW: u32 = 0x66627a;
const PAPER: u32 = 0xece2c6;
const INK: u32 = 0x1c2f66;
const STRIPES: [u32; 5] = [0xe2504f, 0xf2902c, 0xf6c84a, 0x2cb8a0, 0x3f7fe0];

/// What a cartridge of the shelf opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shelved {
    App(DockApp),
    /// Some game of the library.
    Surprise,
}

impl Shelved {
    fn id(self) -> String {
        match self {
            Self::App(app) => format!("dock-app-{app:?}"),
            Self::Surprise => "dock-surprise".into(),
        }
    }
}

impl Shell {
    /// What matches `term`, which is in small letters.
    pub(super) fn dock_shelf(&self, term: &str, cx: &mut Context<Self>) -> Option<Div> {
        let apps = self.dock_unpinned().into_iter().map(|app| {
            let info = self.dock_app_info(app);
            (Shelved::App(app), info.icon, info.name, info.description)
        });
        let surprise = (!self.games.is_empty()).then(|| {
            (
                Shelved::Surprise,
                "library-play",
                self.dock_text("Surpresa", "Surprise"),
                self.dock_text(
                    "Abre um jogo qualquer da biblioteca",
                    "Opens any game of the library",
                ),
            )
        });
        let found: Vec<_> = apps
            .chain(surprise)
            .filter(|(_, _, name, description)| {
                term.is_empty()
                    || name.to_lowercase().contains(term)
                    || description.to_lowercase().contains(term)
            })
            .collect();
        (!found.is_empty()).then(|| {
            div().grid().grid_cols(COLUMNS).gap_x(px(12.)).gap_y(px(8.)).px(px(4.)).children(
                found.into_iter().enumerate().map(|(at, (what, icon, name, hint))| {
                    self.dock_cartridge(at, what, icon, name, hint, cx)
                }),
            )
        })
    }

    fn dock_cartridge(
        &self,
        at: usize,
        what: Shelved,
        icon: &'static str,
        name: String,
        hint: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let id = what.id();
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let still = self.preferences.reduce_motion;
        let lit = self
            .nav_motion
            .borrow_mut()
            .sample(
                &id,
                self.dock.launcher_hover == Some(what),
                self.animation_epoch.elapsed().as_secs_f64(),
                still,
            )
            .background;
        let raised = if still { 0. } else { (ROOM - 2.) * lit };
        let cartridge = cartridge(icon, name, STRIPES[at % STRIPES.len()], lit, accent);
        let fitting = self.dock.fitting == Some(what);
        let cartridge = if fitting {
            let motion = Animation::new(FITTING).with_easing(ease_in_out);
            cartridge
                .with_animation("dock-fitting", motion, move |cartridge, share| {
                    cartridge.top(px(ROOM - raised + (FIT + raised) * share))
                })
                .into_any_element()
        } else {
            cartridge.top(px(ROOM - raised)).into_any_element()
        };
        let groove = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(GROOVE))
            .rounded(px(3.))
            .border_t_1()
            .border_color(black().opacity(0.6))
            .bg(Hsla::from(rgb(colors.surface)).blend(accent.opacity(0.16 + 0.4 * lit)));
        let selector = id.clone();
        let holder = div()
            .id(SharedString::from(id))
            .debug_selector(move || selector)
            .relative()
            .min_w_0()
            .h(px(TALL))
            .overflow_hidden()
            .rounded(px(8.))
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .focusable()
            .tab_index(0)
            // With the mouse, the cartridge that rises already says which one it is.
            .when(self.keyboard_navigation && !fitting, |d| d.focus(|d| d.border_color(accent)))
            // The name says enough of the others.
            .when(what == Shelved::Surprise, |d| d.tooltip(crate::widgets::hint::label(hint)))
            .child(cartridge)
            .child(groove)
            .on_hover(cx.listener(move |s, over, _, cx| {
                if *over {
                    s.dock.launcher_hover = Some(what);
                } else if s.dock.launcher_hover == Some(what) {
                    s.dock.launcher_hover = None;
                }
                cx.notify();
            }))
            .on_click(cx.listener(move |s, _, _, cx| s.fit_dock_cartridge(what, cx)));
        match what {
            Shelved::App(app) => self.dock_app_actions(holder, app, icon, true, cx),
            Shelved::Surprise => holder,
        }
    }

    /// It opens once the cartridge is in its place.
    fn fit_dock_cartridge(&mut self, what: Shelved, cx: &mut Context<Self>) {
        if self.dock.fitting.is_some() {
            return;
        }
        if self.preferences.reduce_motion {
            return self.open_dock_cartridge(what, cx);
        }
        self.dock.fitting = Some(what);
        cx.notify();
        cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(FITTING).await;
            let _ = shell.update(cx, |s, cx| {
                // The shelf may have been closed in the meantime.
                if s.dock.fitting == Some(what) {
                    s.open_dock_cartridge(what, cx);
                }
            });
        })
        .detach();
    }

    fn open_dock_cartridge(&mut self, what: Shelved, cx: &mut Context<Self>) {
        match what {
            Shelved::App(app) => self.activate_dock_app(self.dock_app_info(app).target, cx),
            Shelved::Surprise => {
                self.activate_dock_app(Route::Library.into(), cx);
                // The clock is random enough to choose a game.
                let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
                if let Some(at) = (now.subsec_micros() as usize).checked_rem(self.games.len()) {
                    self.library_open(at, cx);
                }
            }
        }
    }
}

/// The plastic with its grips and, over it, the label with a stripe of `color`.
fn cartridge(icon: &str, name: String, color: u32, lit: f32, light: Hsla) -> Div {
    let grip = || {
        let line = || div().h(px(2.)).w_full().bg(rgb(PLASTIC_LOW));
        div()
            .w(px(5.))
            .h_full()
            .py(px(4.))
            .flex()
            .flex_col()
            .justify_between()
            .children((0..11).map(|_| line()))
    };
    let label = div()
        .flex_1()
        .min_w_0()
        .h(px(70.))
        .flex()
        .flex_col()
        .items_center()
        .overflow_hidden()
        .rounded(px(3.))
        .bg(rgb(PAPER))
        .child(div().w_full().h(px(7.)).flex_shrink_0().bg(rgb(color)))
        .child(
            div().flex_1().flex().items_center().child(icon_colored(icon, rgb(INK)).size(px(28.))),
        )
        .child(
            div()
                .w_full()
                .px(px(3.))
                .pb(px(5.))
                .truncate()
                .text_center()
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(INK))
                .child(name),
        );
    div()
        .absolute()
        .left_0()
        .right_0()
        .h(px(TALL))
        .p(px(6.))
        .flex()
        .gap(px(4.))
        .rounded_t(px(7.))
        .border_1()
        .border_color(rgb(PLASTIC_LIT))
        .bg(rgb(PLASTIC))
        .when(lit > 0., |d| d.shadow(vec![glass::shadow(light.opacity(0.45 * lit), 0., 0., 10.)]))
        .child(grip())
        .child(label)
        .child(grip())
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests {
    use super::{FITTING, Shelved};
    use crate::{
        navigation::{Route, SettingsPage},
        screens::{
            appimage::tests::{Computer, click, launcher},
            community::made_up,
        },
    };
    use gpui::{Modifiers, MouseButton, TestAppContext, point, px};
    use peligames_desktop::dock::{App, Entry};

    #[gpui::test]
    fn a_cartridge_opens_once_it_is_in_its_place(cx: &mut TestAppContext) {
        let (_profile, shell, _, cx) = launcher("dock-shelf", Computer::default(), cx);
        shell.update(cx, |s, _| s.preferences.reduce_motion = false);
        cx.update(|window, cx| shell.update(cx, |s, cx| s.open_dock_launcher(window, cx)));
        cx.run_until_parked();
        click(cx, "dock-app-Covers");
        cx.update(|_, cx| {
            let s = shell.read(cx);
            assert_eq!(s.dock.fitting, Some(Shelved::App(App::Covers)));
            assert!(s.dock.launcher.is_some());
        });
        cx.executor().advance_clock(FITTING);
        cx.run_until_parked();
        cx.update(|_, cx| {
            let s = shell.read(cx);
            assert!(s.dock.launcher.is_none() && s.dock.fitting.is_none());
            assert_eq!((s.route, s.settings_page), (Route::Settings, SettingsPage::Covers));
        });
    }

    #[gpui::test]
    fn the_surprise_opens_a_game_and_needs_one(cx: &mut TestAppContext) {
        let (_profile, shell, _, cx) = launcher("dock-surprise", Computer::default(), cx);
        for games in [vec![], vec![made_up::game("Aurora")]] {
            let some = !games.is_empty();
            shell.update(cx, |s, _| {
                s.preferences.reduce_motion = true;
                s.close_dock_layer();
                s.games = games;
            });
            cx.update(|window, cx| shell.update(cx, |s, cx| s.open_dock_launcher(window, cx)));
            cx.run_until_parked();
            assert_eq!(cx.debug_bounds("dock-surprise").is_some(), some);
        }
        click(cx, "dock-surprise");
        cx.update(|_, cx| assert_eq!(shell.read(cx).route, Route::Game(0)));
    }

    #[gpui::test]
    fn a_cartridge_is_dragged_to_the_dock(cx: &mut TestAppContext) {
        let (_profile, shell, _, cx) = launcher("dock-drag", Computer::default(), cx);
        shell.update(cx, |s, _| made_up::entitle(s, "owner"));
        cx.update(|window, cx| shell.update(cx, |s, cx| s.open_dock_launcher(window, cx)));
        cx.run_until_parked();
        let covers = Entry::App(App::Covers);
        let from = cx.debug_bounds("dock-app-Covers").unwrap().center();
        let to = cx.update(|_, cx| {
            let dock = &shell.read(cx).dock;
            assert!(!shell.read(cx).dock_entries().contains(&covers));
            dock.scrollbar.scroll.bounds().center()
        });
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        for at in [from + point(px(-20.), px(0.)), to] {
            cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::default());
            cx.run_until_parked();
        }
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| {
            let s = shell.read(cx);
            assert!(s.dock_entries().contains(&covers));
            // It was carried, and not chosen.
            assert!(s.dock.fitting.is_none() && s.route != Route::Settings);
        });
    }
}
