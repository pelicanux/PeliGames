//! Pelinstall: the installation assistant, opened for a Windows file or by itself.
mod actions;
mod card;
mod dialogs;
mod finish;
mod flow;
mod folders;
mod form;
mod leaving;
mod location;
mod look;
mod operation;
mod proton;
mod selector;
mod settings_menu;
mod shortcuts;
mod start;
mod titlebar;
mod window_size;

use crate::{
    i18n::Translations,
    widgets::{
        input::TextInput,
        scrollbar::{ScrollbarState, vertical_scrollbar},
        theme, typography,
    },
};
use gpui::{prelude::*, *};
use look::Look;
use peligames_desktop::{
    DesktopServices,
    pelinstall::{CoverSearch, Match, Outcome, Program},
    preferences::Preferences,
    startup::Installer,
};
use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
};

pub(crate) fn open(installer: Installer, cx: &mut App) -> anyhow::Result<AnyWindowHandle> {
    let preferences = installer.services.preferences().unwrap_or_default();
    theme::install(&preferences, cx);
    let bounds = Bounds::centered(None, window_size::INITIAL, cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(window_size::MINIMUM),
            titlebar: None,
            window_decorations: Some(WindowDecorations::Client),
            app_id: Some(crate::window_identity::INSTALLER.into()),
            ..Default::default()
        },
        move |window, cx| {
            window.set_window_title("Pelinstall");
            // The person is in the window of the installer while this one says that it works.
            window.keep_moving_while_inactive();
            cx.new(|cx| Assistant::new(installer, preferences, window, cx))
        },
    )
    .map(Into::into)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Install,
    Add,
    Repair,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    Start,
    Name,
    Location,
    Proton,
    Review,
    Running,
    Done,
    Removed,
}

/// What the library knows about the opened file.
#[derive(Default)]
struct Library {
    checking: bool,
    matches: Vec<Match>,
    /// Entry the actions of the first step work on.
    target: usize,
}

/// Lists that scroll by themselves.
#[derive(Clone, Copy)]
enum List {
    Body,
    Protons,
    Executables,
}

struct Assistant {
    services: DesktopServices,
    home: PathBuf,
    preferences: Preferences,
    i18n: Translations,
    /// The file the window was opened for.
    opened: Option<PathBuf>,
    step: Step,
    mode: Option<Mode>,
    file: String,
    library: Library,
    icon: card::FileIcon,
    name: Entity<TextInput>,
    location: location::Location,
    directory: Entity<TextInput>,
    proton: proton::Picker,
    /// Programs in the prefix being repaired.
    repairable: Vec<Program>,
    shortcuts: shortcuts::Shortcuts,
    covers: Arc<CoverSearch>,
    /// Search started while the name is reviewed, and the name it is for.
    cover_search: Option<(String, Task<()>)>,
    busy: bool,
    error: Option<String>,
    cancel: Arc<AtomicBool>,
    cancelling: bool,
    /// The window was closed during an installation, and closes once it stops.
    close_after_cancel: bool,
    outcome: Option<Outcome>,
    programs: Vec<Program>,
    chosen: Option<String>,
    choosing: bool,
    launcher_opening: bool,
    closing: bool,
    dialogs: dialogs::Dialogs,
    selector: selector::Selectors,
    settings: settings_menu::Menu,
    size: window_size::Follower,
    scrolls: [ScrollbarState; 3],
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl Assistant {
    fn new(
        installer: Installer,
        preferences: Preferences,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let Installer {
            home,
            services,
            file,
        } = installer;
        let (opened, error) = match file {
            Ok(file) => (file, None),
            Err(error) => (None, Some(error)),
        };
        let i18n = Translations::new(&preferences.language);
        let input = |placeholder: String, cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut input = TextInput::new(placeholder, cx);
                input.compact_chrome = true;
                input.compact_font_size = 14. * preferences.scale;
                input.enable_tab_stop();
                input
            })
        };
        let name = input(i18n.section("pelinstall", "enter_a_name"), cx);
        let directory = input(String::new(), cx);
        let query = input(i18n.section("pelinstall", "search_version"), cx);
        let focus = cx.focus_handle();
        window.focus(&focus);
        let subscriptions = vec![
            cx.observe(&name, |assistant, _, cx| {
                assistant.search_cover(cx);
                cx.notify();
            }),
            cx.observe(&query, |_, _, cx| cx.notify()),
            cx.observe(&directory, Self::directory_edited),
            cx.observe_window_activation(window, |assistant, window, cx| {
                if window.is_window_active() {
                    assistant.refresh_shortcuts(window, cx);
                }
            }),
        ];
        let assistant = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            assistant
                .update(cx, |assistant, cx| {
                    if !assistant.closing {
                        assistant.request_close(window, cx);
                    }
                    assistant.closing
                })
                .unwrap_or(true)
        });
        let mut assistant = Self {
            file: opened
                .as_ref()
                .map(|file| file.to_string_lossy().into_owned())
                .unwrap_or_default(),
            services,
            home,
            preferences,
            i18n,
            opened,
            step: Step::Start,
            mode: None,
            library: Library::default(),
            icon: Default::default(),
            name,
            location: Default::default(),
            directory,
            proton: proton::Picker::new(query),
            repairable: Vec::new(),
            shortcuts: Default::default(),
            covers: Default::default(),
            cover_search: None,
            busy: false,
            error,
            cancel: Default::default(),
            cancelling: false,
            close_after_cancel: false,
            outcome: None,
            programs: Vec::new(),
            chosen: None,
            choosing: false,
            launcher_opening: false,
            closing: false,
            dialogs: dialogs::Dialogs::new(cx),
            selector: Default::default(),
            settings: Default::default(),
            size: Default::default(),
            scrolls: Default::default(),
            focus,
            _subscriptions: subscriptions,
        };
        assistant.check_library(window, cx);
        assistant
    }

    fn text(&self, key: &str) -> String {
        self.i18n.section("pelinstall", key)
    }

    fn name(&self, cx: &App) -> String {
        self.name.read(cx).content.trim().to_owned()
    }

    /// Entry of the library that the first step shows.
    fn target(&self) -> Option<&Match> {
        self.library
            .matches
            .get(self.library.target)
            .or(self.library.matches.first())
    }

    fn valid_file(&self) -> bool {
        !self.file.is_empty()
            && (self.mode != Some(Mode::Add) || self.file.to_ascii_lowercase().ends_with(".exe"))
    }

    /// Works in the background; the result only arrives while the window exists.
    fn run<T: Send + 'static>(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&DesktopServices, &std::path::Path) -> T + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let (services, home) = (self.services.clone(), self.home.clone());
        let work = cx
            .background_executor()
            .spawn(async move { work(&services, &home) });
        cx.spawn_in(window, async move |this, cx| {
            let result = work.await;
            let _ = this.update_in(cx, |assistant, window, cx| {
                done(assistant, result, window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// A list limited to `height`, with the scrollbar of the launcher.
    fn scrolling(
        &self,
        id: &'static str,
        list: List,
        height: f32,
        rows: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .relative()
            .flex_shrink_0()
            .child(
                div()
                    .id(id)
                    .max_h(px(height))
                    .overflow_y_scroll()
                    .track_scroll(&self.scrolls[list as usize].scroll)
                    .pr(px(4.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .children(rows),
            )
            .children(self.scrollbar(id, list, cx))
    }

    fn scrollbar(
        &self,
        id: &'static str,
        list: List,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        vertical_scrollbar(
            format!("{id}-scrollbar"),
            &self.scrolls[list as usize],
            0.,
            move |assistant: &mut Self, near, _| assistant.scrolls[list as usize].hover = near,
            move |assistant: &mut Self, y, _| assistant.scrolls[list as usize].start_thumb_drag(y),
            self.preferences.reduce_motion,
            cx,
        )
    }

    fn body(&mut self, look: Look, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut body = vec![self.file_card(look, cx)];
        body.extend(self.progress(look));
        body.extend(match self.step {
            Step::Start => self.start_step(look, cx),
            Step::Name => self.name_step(look, window, cx),
            Step::Location => self.location_step(look, window, cx),
            Step::Proton => self.proton_step(look, window, cx),
            Step::Review => self.review_step(look, window, cx),
            Step::Running => self.running_step(look),
            Step::Done if self.choosing => self.choice_step(look, cx),
            Step::Done => self.done_step(look, cx),
            Step::Removed => self.removed_step(look),
        });
        body.extend(self.error.clone().map(|error| {
            div()
                .id("installer-error")
                .debug_selector(|| "installer-error".into())
                .px(px(14.))
                .py(px(12.))
                .rounded(px(14.))
                .border_1()
                .border_color(rgba(0xef44444d))
                .bg(rgba(0xef44441a))
                .text_color(rgb(look.error))
                .text_size(look.rem(0.8125))
                .line_height(relative(1.45))
                .child(error)
                .into_any_element()
        }));
        body.extend(self.actions(look, cx));
        body
    }
}

impl Render for Assistant {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::new(cx);
        let body = self.body(look, window, cx);
        let layers: Vec<_> = [
            self.settings_layer(look, window, cx),
            self.selector_layer(look, window, cx),
            self.dialog_layer(look, window, cx),
        ]
        .into_iter()
        .flatten()
        .collect();
        div()
            .debug_selector(|| "installer-window".into())
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|assistant, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "tab" if event.keystroke.modifiers.shift => window.focus_prev(),
                    "tab" => window.focus_next(),
                    "escape" if assistant.close_menus(cx) => {}
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .on_mouse_move(cx.listener(|assistant, event: &MouseMoveEvent, _, cx| {
                for scroll in &assistant.scrolls {
                    if scroll.is_dragging() {
                        scroll.drag_to(f32::from(event.position.y));
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|assistant, _, _, _| {
                    for scroll in &mut assistant.scrolls {
                        scroll.end_thumb_drag();
                    }
                }),
            )
            .flex()
            .flex_col()
            .rounded(px(16.))
            .clip_corners()
            .border_1()
            .border_color(look.line)
            .bg(look.window)
            .text_color(rgb(look.text))
            .text_size(look.rem(0.875))
            .line_height(relative(1.5))
            .font_family(typography::BODY)
            .child(self.titlebar(look, window, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("installer-body")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.scrolls[List::Body as usize].scroll)
                            .px(px(20.))
                            .pt(px(window_size::BODY_TOP))
                            .pb(px(20.))
                            .child(
                                div()
                                    .relative()
                                    .flex()
                                    .flex_col()
                                    .gap(px(14.))
                                    .children(body)
                                    .child(self.size.measure()),
                            ),
                    )
                    .children(self.scrollbar("installer-body", List::Body, cx)),
            )
            .children(layers)
            .children(crate::screens::window_frame::resize_handles(window))
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests;
