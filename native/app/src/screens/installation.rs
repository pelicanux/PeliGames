//! The form that installs or adds a game, in one screen: each answer lights the next stage.
mod action;
mod actions;
mod cover;
mod cover_paint;
mod executable_choice;
mod fields;
mod launchers;
mod motion;
mod program;
mod proton;
mod proton_setup;
mod shortcuts;
mod stages;

use crate::{
    navigation::Route,
    state::Shell,
    widgets::{file_filter, icons::icon, palette},
};
use gpui::{prelude::*, *};
use peligames_desktop::installation::{
    WINDOWS_INSTALLER_EXTENSIONS, validate_windows_installer,
    validate_windows_program,
};
use peligames_desktop::pelinstall::ShortcutPlaces;
pub(crate) use {action::Action, program::Program};
pub(super) use {shortcuts::GameOf, stages::ANSWERS};

const LINE: u32 = 0xffffff14;
/// The most of the panel that the cover takes.
const COVER_SHARE: f32 = 0.38;
const CARD: u32 = 0xffffff0b;

#[derive(Default)]
pub(crate) struct Layout {
    pub(super) executable_choice: Option<executable_choice::State>,
    motion: Option<motion::Motion>,
    journey: stages::Journey,
    cover: cover::Cover,
    pub(super) shortcuts: ShortcutPlaces,
    pub(crate) action: Option<Action>,
    focus_requested: bool,
    /// The versions of Proton were already looked for.
    runners_known: bool,
    /// The person went to the page of Protons and what was filled waits.
    away: bool,
    panel_height: std::rc::Rc<std::cell::Cell<Pixels>>,
    column_height: std::rc::Rc<std::cell::Cell<Option<f32>>>,
    proton_anchor: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    query: Option<Entity<crate::widgets::input::TextInput>>,
    query_subscription: Option<Subscription>,
}

fn control(cx: &App, id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .tab_index(0)
        .focus(|style| style.border_color(rgb(palette(cx).accent)))
        .min_w_0()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .h(px(30.))
        .px(px(10.))
        .rounded(px(8.))
        .border_1()
        .border_color(transparent_black())
        .bg(transparent_black())
        .cursor_pointer()
        .hover(|s| s.bg(palette(cx).line).border_color(rgba(LINE)))
}
impl Layout {
    pub(super) fn forget_choices(&mut self) {
        self.shortcuts = Default::default();
        self.action = None;
    }
    pub(crate) fn is_away(&self) -> bool {
        self.away
    }
    pub(crate) fn action_to_resume(&self) -> Option<Action> {
        self.action.filter(|_| self.away)
    }
}

impl Shell {
    /// The form that has just opened begins at the file. A visit has a focus of its own.
    pub(super) fn focus_installation_form(&mut self, window: &mut Window, cx: &App) {
        if std::mem::take(&mut self.installation_layout.focus_requested) && !self.visiting(cx) {
            self.game_path.focus_handle(cx).focus(window);
        }
    }

    pub(super) fn entry_text(&self, key: &str) -> String {
        self.i18n.section("gameModes", key)
    }

    pub fn installation_panel(&self, room: f32, cx: &mut Context<Self>) -> AnyElement {
        let scale = self.preferences.scale;
        let measured = self.installation_layout.column_height.clone();
        // As tall as the form, but never so wide that the form gets taller because of it.
        let cover_height = (measured.get().unwrap_or(335.) * scale).min(room * COVER_SHARE * 1.5);
        let cover_width = cover_height * (2. / 3.);
        let entity = cx.entity_id();
        let summary = div()
            .debug_selector(|| "installation-summary".into())
            .pt(px(6.))
            .flex_shrink_0()
            .child(self.installation_cover_view(cover_width, cover_height, cx));
        let pair = || div().flex().flex_wrap().gap(px(12.));
        let half = |stage: Div| stage.flex_1().min_w(px(210.));
        let stages = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(self.action_stage(cx))
            .child(self.program_stage(cx))
            .child(pair().child(half(self.name_stage(cx))).child(half(self.location_stage(cx))))
            .child(pair().child(half(self.proton_stage(cx))).child(half(self.shortcuts_stage(cx))));
        let config = div()
            .debug_selector(|| "installation-config".into())
            .relative()
            .w_full()
            .min_w(px(340.))
            .p(px(18.))
            .rounded(px(18.))
            .border_1()
            .border_color(rgba(LINE))
            .bg(if palette(cx).opaque {
                palette(cx).card
            } else {
                rgba(CARD)
            })
            .when(!palette(cx).opaque, |panel| {
                panel.backdrop_blur(px(palette(cx).panel_blur))
            })
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(stages)
            .child(self.installation_actions(cx))
            .children(self.stage_spark(cx));
        div()
            .id("installation-panel")
            .tab_index(0)
            .tab_stop(false)
            .tab_group()
            .debug_selector(|| "installation-panel".into())
            .w_full()
            .relative()
            .p(px(20.))
            .rounded(px(24.))
            .border_1()
            .border_color(rgba(LINE))
            .bg(rgba(0x0c0d158c))
            .font_family(crate::widgets::typography::BODY)
            .flex()
            .flex_wrap()
            .items_start()
            .gap(px(20.))
            .child(crate::widgets::background::rounded_layer(
                self.installation_background.clone(),
                24.,
            ))
            .children(super::details::material::background_artwork(
                self.installation_artwork.cover.as_deref(),
                self.installation_artwork.banner.as_deref(),
                palette(cx).light,
                self.installation_artwork.height.clone(),
                self.animation_epoch,
                self.preferences.reduce_motion,
            ))
            .child(summary)
            .child(
                div().flex_1().min_w(px(340.)).flex().flex_col().gap(px(14.)).pt(px(6.))
                    .on_children_prepainted(move |children, _, cx| {
                        let top = children.iter().map(|b| f32::from(b.top())).reduce(f32::min);
                        let bottom = children.iter().map(|b| f32::from(b.bottom())).reduce(f32::max);
                        if let Some(height) = top.zip(bottom).map(|(top, bottom)| (bottom - top) / scale) {
                            if height > 0. && measured.get().is_none_or(|old| (old - height).abs() > 0.5) {
                                measured.set(Some(height));
                                cx.notify(entity);
                            }
                        }
                    })
                    .child(
                        div().flex().flex_wrap().items_center().gap(px(10.)).pr(px(36.)).child(
                        div().debug_selector(|| "installation-game-title".into())
                            .flex_1().min_w(px(200.)).text_size(px(28. * scale)).line_height(px(35. * scale))
                            .font_weight(FontWeight(650.))
                            .child(self.installation_title(cx)),
                        )
                        .child(self.installation_launchers(room, cx)),
                    )
                    .child(config),
            )
            .child(
                control(cx, "close-install-panel")
                    .absolute().top(px(12.)).right(px(12.))
                    .size(px(30.)).p_0().rounded_full()
                    .border_color(rgba(LINE)).bg(rgba(CARD))
                    .child(icon(cx, "close").size(px(16.)))
                    .on_click(cx.listener(|s, _, _, cx| s.navigate(Route::Library, cx))),
            )
            .into_any_element()
    }
    fn pick_install_path(&mut self, directory: bool, cx: &mut Context<Self>) {
        let file_filter = (!directory)
            .then(|| file_filter::windows(&self.preferences.language, WINDOWS_INSTALLER_EXTENSIONS));
        let result = cx.prompt_for_paths(PathPromptOptions {
            file_filter,
            files: !directory,
            directories: directory,
            multiple: false,
            accept_label: Some(self.entry_text(if directory {
                "selectInstallationFolder"
            } else {
                "selectExecutable"
            }).into()),
            title: Some(self.entry_text(if directory { "browseDirectory" } else { "browseExecutable" }).into()),
        });
        cx.spawn(async move |this, cx| {
            let result = match result.await {
                Ok(Ok(Some(paths))) => {
                    let Some(path) = paths.into_iter().next() else { return; };
                    if directory {
                        Ok(path)
                    } else {
                        cx.background_executor().spawn(async move {
                            validate_windows_installer(&path.to_string_lossy())
                        }).await
                    }
                }
                Ok(Ok(None)) => return,
                _ => Err(String::new()),
            };
            let _ = this.update(cx, |shell, cx| {
                if shell.route != Route::Install {
                    return;
                }
                match result {
                    Ok(path) => {
                        let input = if directory { &shell.game_directory } else { &shell.game_path };
                        input.update(cx, |input, cx| input.set_content(path.to_string_lossy().into_owned(), cx));
                        shell.message = None;
                    }
                    Err(error) => shell.message = Some(if error.is_empty() { shell.entry_text("pickerError") } else { error }),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod geometry_tests {
    use crate::{state::Shell, navigation::Route};
    use gpui::TestAppContext;
    #[gpui::test]
    fn cover_aligns_with_title_and_panel_at_both_ends(cx: &mut TestAppContext) {
        cx.update(crate::widgets::input::init);
        let root = std::env::temp_dir().join(format!("peligames-installation-alignment-{}", std::process::id()));
        let services = peligames_desktop::DesktopServices::open(root.join("config/PeliGames")).unwrap();
        let (view, cx) = cx.add_window_view(|w, cx| Shell::new(services, root.join("home"), w, cx));
        for scale in [0.8_f32, 1., 1.25] {
            for add in super::Action::ALL {
                view.update(cx, |s, cx| {
                    s.preferences.scale = scale;
                    s.preferences.reduce_motion = true;
                    s.route = Route::Install;
                    s.choose_installation(add, cx);
                    cx.notify();
                });
                cx.run_until_parked();
                // The first prepaint measures the right column; the following
                // frame lays out the cover using that intrinsic height.
                cx.update(|window, _| window.refresh());
                cx.run_until_parked();
                let cover = cx.debug_bounds("installation-cover").unwrap();
                let title = cx.debug_bounds("installation-game-title").unwrap();
                let panel = cx.debug_bounds("installation-config").unwrap();
                assert!((f32::from(cover.top()) - f32::from(title.top())).abs() <= 1., "top {scale} {add:?}: {cover:?} {title:?}");
                assert!((f32::from(cover.bottom()) - f32::from(panel.bottom())).abs() <= 1., "bottom {scale} {add:?}: {cover:?} {panel:?}");
                let ratio = f32::from(cover.size.width) / f32::from(cover.size.height);
                assert!((ratio - 2. / 3.).abs() < 0.01);
            }
        }
        drop(view);
        let _ = std::fs::remove_dir_all(root);
    }
}
