//! InstallGameSummary / InstallGamePanels with the final modern.css overrides.
//! Draft artwork and installation/registration use the typed desktop services.
mod executable_choice;
mod motion;

use crate::{
    navigation::Route,
    state::Shell,
    widgets::{file_filter, icons::icon, palette},
};
use gpui::{prelude::*, *};
use peligames_desktop::installation::{
    WINDOWS_INSTALLER_EXTENSIONS, WINDOWS_PROGRAM_EXTENSIONS, validate_windows_installer,
    validate_windows_program,
};
const LINE: u32 = 0xffffff14;
const CARD: u32 = 0xffffff0b;

#[derive(Default)]
pub(crate) struct Layout {
    pub(super) executable_choice: Option<executable_choice::State>,
    motion: Option<motion::Motion>,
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
fn field(
    colors: crate::widgets::theme::Palette,
    label: String,
    content: impl IntoElement,
    scale: f32,
) -> Div {
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(5.))
        .child(
            div()
                .text_size(px(14. * scale))
                .line_height(px(21. * scale))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(colors.muted))
                .child(label),
        )
        .child(content)
}
fn frame() -> Div {
    div()
        .relative()
        .flex()
        .items_center()
        .gap(px(8.))
        .w_full()
        .min_w_0()
        .min_h(px(38.))
        .px(px(11.))
        .py(px(8.))
        .border_1()
        .border_color(rgba(LINE))
        .rounded(px(10.))
        .bg(rgba(CARD))
}
impl Shell {
    fn installation_path(&self, directory: bool, cx: &mut Context<Self>) -> Div {
        let input = if directory {
            self.game_directory.clone()
        } else {
            self.game_path.clone()
        };
        let focused = input.focus_handle(cx);
        frame()
            .child(div().flex_1().min_w_0().child(input))
            .child(
                control(
                    cx,
                    if directory {
                        "pick-prefix"
                    } else {
                        "pick-executable"
                    },
                )
                .w(px(18.))
                .h(px(18.))
                .flex_shrink_0()
                .p_0()
                .child(
                    icon(cx, "folderSearch")
                        .size(px(18.))
                        .text_color(rgb(palette(cx).muted)),
                )
                .on_click(cx.listener(move |s, _, _, cx| s.pick_install_path(directory, cx))),
            )
            .on_mouse_down(MouseButton::Left, move |_, window, _| {
                focused.focus(window);
                // The panel around it takes the focus otherwise.
                window.prevent_default();
            })
    }
    pub fn installation_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let scale = self.preferences.scale;
        let add = self.installation_mode_add;
        let ready = self.installation_ready(cx);
        let name = self.game_name.read(cx).content.to_string();
        let measured = self.installation_layout.column_height.clone();
        let cover_height = measured.get().unwrap_or(335.) * scale;
        let cover_width = cover_height * (2. / 3.);
        let entity = cx.entity_id();
        let summary = div()
            .debug_selector(|| "installation-summary".into())
            .pt(px(6.))
            .w(px(cover_width))
            .min_w_0()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(
                div().w_full().flex().flex_col().gap(px(8.)).child(
                    div()
                        .debug_selector(|| "installation-cover".into())
                        .relative()
                        .w_full()
                        .h(px(cover_height))
                        .rounded(px(14.))
                        .overflow_hidden()
                        .border_1()
                        .border_color(rgba(LINE))
                        .bg(palette(cx).line)
                        .shadow(vec![BoxShadow {
                            color: rgba(0x00000022).into(),
                            offset: point(px(0.), px(6.)),
                            blur_radius: px(18.),
                            spread_radius: px(0.),
                        }])
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            crate::screens::library::artwork::artwork(
                                self.installation_artwork.cover.as_deref(),
                                14.,
                                cover_width,
                                cover_height,
                                false,
                            )
                            .unwrap_or_else(|| {
                                crate::widgets::artwork::artwork("peligames.svg")
                                .size(px(60.))
                                .object_fit(ObjectFit::Contain)
                                .opacity(0.65)
                                .into_any_element()
                            }),
                        ),
                ),
            );
        let locations = if self.game_directory.read(cx).content.is_empty() {
            div()
                .flex()
                .gap(px(3.))
                .p(px(3.))
                .border_1()
                .border_color(rgba(LINE))
                .rounded(px(11.))
                .bg(rgba(CARD))
                .child(
                    control(cx, "default-install-directory")
                        .debug_selector(|| "installation-default-folder".into())
                        .flex_1()
                        .when(self.installation_folder.is_chosen(), |d| d.bg(palette(cx).line))
                        .text_size(px(12. * scale))
                        .child(self.entry_text("defaultLocation"))
                        .on_click(cx.listener(|s, _, _, cx| s.choose_default_folder(cx))),
                )
                .child(
                    control(cx, "choose-install-directory")
                        .flex_1()
                        .text_size(px(12. * scale))
                        .child(self.entry_text("chooseLocation"))
                        .on_click(cx.listener(|s, _, _, cx| s.pick_install_path(true, cx))),
                )
        } else {
            self.installation_path(true, cx)
        };
        let waits_for_name = self.installation_folder.is_chosen() && name.trim().is_empty();
        let locations = div().flex().flex_col().gap(px(6.)).child(locations).when(waits_for_name, |d| {
            d.child(
                div()
                    .debug_selector(|| "installation-folder-hint".into())
                    .text_size(px(11.5 * scale))
                    .text_color(rgb(palette(cx).muted))
                    .child(self.entry_text("defaultLocationHint")),
            )
        });
        let proton_hint = self.hints.register(
            "installation-proton-info".into(),
            self.entry_text("protonHint"),
        );
        let proton_label = div()
            .flex()
            .justify_between()
            .items_center()
            .child(
                div()
                    .text_size(px(14. * scale))
                    .line_height(px(21. * scale))
                .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(palette(cx).muted))
                    .child(self.entry_text(if add {
                        "runWithProton"
                    } else {
                        "installWithProton"
                    })),
            )
            .child(
                control(cx, "installation-proton-info")
                    .tab_stop(false)
                    .relative()
                    .size(px(18.))
                    .p_0()
                    .child(
                        icon(cx, "installation-info")
                            .size(px(16.))
                            .text_color(rgb(palette(cx).muted)),
                    )
                    .child(crate::widgets::hint::anchor(proton_hint))
                    .on_hover(cx.listener(|s, over, _, cx| {
                        if *over {
                            s.begin_hint("installation-proton-info", false, cx)
                        } else {
                            s.hints.leave("installation-proton-info");
                            cx.notify();
                        }
                    })),
            );
        let fields = div()
            .w_full()
            .min_w_0()
            .grid()
            .grid_cols(2)
            .gap(px(14.))
            .child(field(
                palette(cx),
                self.entry_text("gameName"),
                self.suggested_name_field(frame()
                    .id("installation-name-field")
                    .debug_selector(|| "installation-name-field".into())
                    .cursor(CursorStyle::IBeam)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|s, _, window, cx| {
                            s.game_name.focus_handle(cx).focus(window);
                            // The panel around it takes the focus otherwise.
                            window.prevent_default();
                        }),
                    )
                    .child(self.game_name.clone()), cx),
                scale,
            ))
            .child(field(
                palette(cx),
                self.entry_text("installationLocation"),
                locations,
                scale,
            ))
            .child({
                let proton_anchor = self.installation_layout.proton_anchor.clone();
                div()
                    .id("installation-proton-field")
                    .min_w_0()
                    .relative()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(proton_label)
                    .child(
                        frame()
                            .id("installation-proton")
                            .tab_index(0)
                            .focus(|style| style.border_color(rgb(palette(cx).accent)))
                            .debug_selector(|| "installation-proton".into())
                            .justify_between()
                            .text_size(px(13. * scale))
                            .cursor_pointer()
                            .child(crate::widgets::selection::anchor_tracker(
                                proton_anchor.clone(),
                            ))
                            .child(
                                div().flex_1().min_w_0().truncate().child(
                                self.installation_runners
                                    .iter()
                                    .find(|r| r.path == self.installation_proton)
                                    .map(|r| r.display_name())
                                    .unwrap_or_else(|| self.entry_text("selectProton")),
                                ),
                            )
                            .child(icon(cx, "chevronDown").size(px(12.)))
                            .on_click(cx.listener(|s, _, w, cx| {
                                s.installation_proton_open = !s.installation_proton_open;
                                if s.installation_proton_open {
                                    let placeholder = s.i18n.section("ui-modern-game-options", "search_proton_versions");
                                    let scale = s.preferences.scale;
                                    let query = cx.new(|cx| {
                                        let mut input = crate::widgets::proton_picker::query(placeholder, scale, cx);
                                        input.enable_tab_stop();
                                        input
                                    });
                                    s.installation_layout.query_subscription = Some(cx.observe(&query, |_, _, cx| cx.notify()));
                                    query.focus_handle(cx).focus(w);
                                    s.installation_layout.query = Some(query);
                                }
                                cx.notify();
                            })),
                    )
                    .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                        if e.keystroke.key == "escape" && s.installation_proton_open {
                            s.installation_proton_open = false;
                            cx.stop_propagation();
                            cx.notify();
                        }
                    }))
                    .when(self.installation_proton_open, |view| {
                        let Some(query) = self.installation_layout.query.clone() else { return view; };
                        let needle = query.read(cx).content.trim().to_lowercase();
                        let panel_focus = gpui::Hsla::from(rgb(palette(cx).accent)).opacity(0.22);
                        let rows = self.installation_runners.iter().enumerate()
                            .filter(|(_, runner)| needle.is_empty() || runner.name.to_lowercase().contains(&needle))
                            .map(|(index, runner)| {
                                let path = runner.path.clone();
                                crate::widgets::selection::compact_option(
                                    div()
                                        .id(SharedString::from(format!("installation-runner-{index}")))
                                        .tab_index(0)
                                        .focus(|d| d.bg(panel_focus))
                                        .debug_selector(move || format!("installation-runner-{index}"))
                                        .flex()
                                        .cursor_pointer(),
                                    runner.display_name(), self.installation_proton == runner.path, scale, cx,
                                )
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.installation_proton = path.clone();
                                    s.installation_proton_open = false;
                                    cx.notify();
                                })).into_any_element()
                            }).collect::<Vec<_>>();
                        let manage = crate::widgets::button(cx, "installation-proton-manage",
                            self.i18n.section("ui-modern-game-options", "manage_versions"))
                            .w_full().justify_start()
                            .tab_index(0)
                            .focus(|d| d.bg(panel_focus))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.installation_proton_open = false;
                                s.activate_navigation(crate::navigation::NavDestination::Settings(crate::navigation::SettingsPage::Protons), cx);
                            })).into_any_element();
                        let trigger_anchor = proton_anchor.clone();
                        view.child(deferred(
                            crate::widgets::selection::compact_surface(cx, "installation-runners-list".into(), 0.)
                                .debug_selector(|| "installation-runners-list".into())
                                .absolute().left_0().top(relative(1.)).mt(px(8.)).w_full()
                                .on_mouse_down_out(cx.listener(move |s, event: &MouseDownEvent, _, cx| {
                                    if trigger_anchor.get().contains(&event.position) {
                                        return;
                                    }
                                    if s.installation_proton_open {
                                        s.installation_proton_open = false;
                                        cx.notify();
                                    }
                                }))
                                .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                                    if e.keystroke.key == "escape" && s.installation_proton_open {
                                        s.installation_proton_open = false;
                                        cx.stop_propagation();
                                        cx.notify();
                                    }
                                }))
                                .child(crate::widgets::proton_picker::content(
                                    query, rows, manage, self.entry_text("noInstalledProtons"), 300., scale, cx,
                                )),
                        ).with_priority(450))
                    })
            })
            .child(field(
                palette(cx),
                self.entry_text("executable"),
                self.installation_path(false, cx),
                scale,
            ));
        let config = div()
            .debug_selector(|| "installation-config".into())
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
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        icon(cx, "settings")
                            .size(px(18.))
                            .text_color(rgb(palette(cx).muted)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(14. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.entry_text("installationSettings")),
                    ),
            )
            .child(fields)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_start()
                    .gap(px(12.))
                    .pt(px(14.))
                    .border_t_1()
                    .border_color(rgba(LINE))
                    .child(
                        div()
                            .id("installation-submit-action")
                            .debug_selector(|| "installation-submit".into())
                            .flex_shrink_0()
                            .min_w(px(180.))
                            .min_h(px(46.))
                            .px(px(24.))
                            .py(px(11.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(9.))
                            .rounded(px(13.))
                            .border_1()
                            .border_color(rgba(LINE))
                            .bg(palette(cx).line)
                            .text_color(rgb(palette(cx).muted))
                            .text_size(px(14. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .opacity(if ready { 1. } else { 0.6 })
                            .when(ready, |view| {
                                view.cursor_pointer()
                                    .tab_index(0)
                                    .focus(|style| style.border_color(rgb(palette(cx).accent)))
                                    .bg(rgba(0xf9731633))
                                    .border_color(rgba(0xf9731666))
                            })
                            .on_click(cx.listener(|s, _, _, cx| s.submit_installation(cx)))
                            .child(
                                icon(cx, if add { "plusCircle" } else { "entry-download" })
                                    .size(px(19.))
                                    .text_color(rgb(palette(cx).muted)),
                            )
                            .child(if self.installation_busy {
                                self.entry_text(if add { "adding" } else { "installerRunning" })
                            } else if add {
                                self.entry_text("add")
                            } else {
                                self.i18n.section("installAction", "install")
                            }),
                    )
                    .when(self.installation_busy && !add && self.installation_cancel.is_some(), |row| {
                        row.child(
                            control(cx, "installation-cancel-action")
                                .debug_selector(|| "installation-cancel".into())
                                .flex_shrink_0()
                                .min_h(px(46.))
                                .px(px(18.))
                                .rounded(px(13.))
                                .child(self.i18n.section("confirm", "cancel"))
                                .on_click(cx.listener(|s, _, _, cx| s.cancel_installation(cx))),
                        )
                    }),
            );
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
                        div().debug_selector(|| "installation-game-title".into())
                            .pr(px(30.)).text_size(px(28. * scale)).line_height(px(35. * scale))
                            .font_weight(FontWeight(650.))
                            .child(if name.trim().is_empty() {
                                self.entry_text("genericName")
                            } else { name }),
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
        let add = self.installation_mode_add;
        let file_filter = (!directory).then(|| {
            file_filter::windows(
                &self.preferences.language,
                if add { WINDOWS_PROGRAM_EXTENSIONS } else { WINDOWS_INSTALLER_EXTENSIONS },
            )
        });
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
                            if add {
                                validate_windows_program(&path.to_string_lossy())
                            } else {
                                validate_windows_installer(&path.to_string_lossy())
                            }
                        }).await
                    }
                }
                Ok(Ok(None)) => return,
                _ => Err(String::new()),
            };
            let _ = this.update(cx, |shell, cx| {
                if shell.route != Route::Install || shell.installation_mode_add != add {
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
            for add in [false, true] {
                view.update(cx, |s, cx| {
                    s.preferences.scale = scale;
                    s.preferences.reduce_motion = true;
                    s.route = Route::Install;
                    s.installation_mode_add = add;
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
                assert!((f32::from(cover.top()) - f32::from(title.top())).abs() <= 1., "top {scale} {add}: {cover:?} {title:?}");
                assert!((f32::from(cover.bottom()) - f32::from(panel.bottom())).abs() <= 1., "bottom {scale} {add}: {cover:?} {panel:?}");
                let ratio = f32::from(cover.size.width) / f32::from(cover.size.height);
                assert!((ratio - 2. / 3.).abs() < 0.01);
            }
        }
        drop(view);
        let _ = std::fs::remove_dir_all(root);
    }
}
