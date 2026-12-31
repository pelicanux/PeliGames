//! GameGrid presentation. Layout and interactions follow the existing library.
mod actions;
pub(crate) mod artwork;
mod backend;
pub(crate) mod cards;
pub(crate) mod console;
mod context_actions;
mod context_menu;
mod context_model;
pub(crate) mod copy_dialog;
pub(crate) mod cover_launch;
pub(crate) mod cover_mods;
pub(crate) mod drop_import;
mod empty;
pub(crate) mod execution;
pub(crate) mod launch_effect;
pub(crate) mod launch_message;
mod layout;
mod list_row;
pub(crate) mod logs;
pub(crate) mod model;
pub(crate) mod picture;
mod play_arcade;
pub(crate) mod play_face;
pub(crate) mod play_state;
mod recovery;
mod rows;
#[cfg(all(test, feature = "ui-tests", target_os = "linux"))]
mod rows_tests;
pub(crate) mod turned_cover;
pub(crate) mod running;
pub(crate) mod uninstall;
pub(crate) mod uninstall_dialog;
use crate::{navigation::*, state::Shell, widgets::*};
use gpui::{prelude::*, *};
use peligames_desktop::library::LibraryGame;
const LIBRARY_TOP_GAP: f32 = 18.;
const WORKSPACE_GUTTER: f32 = 24.;
const LIBRARY_LEFT_PADDING: f32 = 12.;
const LIBRARY_RIGHT_PADDING: f32 = 20.;
const SCROLL_OVERHANG: f32 = 12.;
pub struct CardFocus {
    pub handle: FocusHandle,
    pub _subscriptions: Vec<Subscription>,
}
pub struct State {
    pub toolbar_focus: super::library_toolbar::FocusState,
    recovery: recovery::State,
    pub(crate) mods: cover_mods::State,
    seats: console::Seats,
    context: Option<context_model::Menu>,
    remove_target: Option<LibraryGame>,
    remove_focus: Option<FocusHandle>,
    remove_material: dialog::Material,
    remove_return_focus: Option<FocusHandle>,
    pub log_windows: std::collections::BTreeMap<String, WindowHandle<logs::LogWindow>>,
    mutation_busy: bool,
    pub loaded: bool,
    /// Also draws the games that are out of sight, which the tests look for.
    pub(crate) draws_all: bool,
    /// Of the collection in the library and under the form that installs.
    places: [rows::Place; 2],
    pub focus_ready: bool,
    pub activity_loading: bool,
    pub banner_done: std::collections::BTreeSet<String>,
    pub artwork_pending: usize,
    pub artwork_exhausted: bool,
    pub captions: std::cell::RefCell<std::collections::HashMap<(String, u64, u64, String), String>>,
    pub artwork_attempted: std::collections::BTreeSet<String>,
    artwork_resolved: std::collections::BTreeMap<String, model::RememberedArtwork>,
    pub hovered: Option<usize>,
    pub recent_hovered: Option<usize>,
    pub recent_hover_anim: std::collections::HashMap<usize, f32>,
    pub recent_hover_last: Option<std::time::Instant>,
    pub focus: std::collections::BTreeMap<(String, bool), CardFocus>,
    pub header_height: std::rc::Rc<std::cell::Cell<f32>>,
    pub scroll_viewport: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    pub portrait_bounds:
        std::rc::Rc<std::cell::RefCell<std::collections::HashMap<String, Bounds<Pixels>>>>,
    pub scroll: ScrollHandle,
    pub scrollbar: crate::widgets::scrollbar::ScrollbarState,
}
impl State {
    /// An overlay consumes pointer-leave events; never carry a card's old hover
    /// through an overlay open/close cycle. Keyboard focus remains independent.
    pub(crate) fn clear_pointer_hover(&mut self) {
        self.hovered = None;
        self.recent_hovered = None;
        self.recent_hover_anim.clear();
        self.recent_hover_last = None;
    }
}

impl Default for State {
    fn default() -> Self {
        let scrollbar = crate::widgets::scrollbar::ScrollbarState::new();
        Self {
            recovery: Default::default(),
            mods: Default::default(),
            seats: Default::default(),
            toolbar_focus: Default::default(),
            context: None,
            remove_target: None,
            remove_focus: None,
            remove_material: Default::default(),
            remove_return_focus: None,
            log_windows: Default::default(),
            mutation_busy: false,
            loaded: false,
            draws_all: cfg!(test),
            places: Default::default(),
            focus_ready: false,
            activity_loading: false,
            banner_done: Default::default(),
            artwork_pending: 0,
            artwork_exhausted: false,
            captions: Default::default(),
            artwork_attempted: Default::default(),
            artwork_resolved: Default::default(),
            hovered: None,
            recent_hovered: None,
            recent_hover_anim: Default::default(),
            recent_hover_last: None,
            focus: Default::default(),
            header_height: std::rc::Rc::new(std::cell::Cell::new(54.)),
            scroll_viewport: Default::default(),
            portrait_bounds: Default::default(),
            scroll: scrollbar.scroll.clone(),
            scrollbar,
        }
    }
}
pub(crate) fn initial_recent_artwork_size(
    section_width: f32,
    main_width: f32,
    scale: f32,
) -> (f32, f32) {
    let cols = layout::recent_columns(section_width, main_width, scale);
    let w = layout::fit_row_item_width((section_width - 4.).max(1.), cols, 14. * scale);
    ((w - 2.).max(1.), (148. * scale - 2.).max(1.))
}

impl Shell {
    pub(crate) fn drag_library_scrollbar(&mut self, mouse_y: f32, cx: &mut Context<Self>) {
        self.library_runtime.scrollbar.drag_to(mouse_y);
        cx.notify();
    }
    fn library_scrollbar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        crate::widgets::scrollbar::vertical_scrollbar(
            "library-scrollbar",
            &self.library_runtime.scrollbar,
            -14.,
            |s, over, _| s.library_runtime.scrollbar.hover = over,
            |s, y, _| {
                s.library_runtime.scrollbar.start_thumb_drag(y);
            },
            self.preferences.reduce_motion,
            cx,
        )
    }
    pub fn library_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.load_library(cx);
        self.prepare_library_focus(window, cx);
        let installing = self.route == Route::Install;
        self.sync_library_cover_overlay(cx);
        let scale = self.preferences.scale;
        // Use the same animated slot width as the shell in this frame, including its 1px border.
        let main_width =
            (f32::from(window.viewport_size().width) - self.sidebar_frame.slot - 2.).max(1.);
        let width = (main_width - 2. * WORKSPACE_GUTTER).max(1.);
        let draft = installing.then(|| self.installation_reveal(width, window, cx));
        let query = self.query.read(cx).content.to_lowercase();
        let all_matching = model::filtered(&self.games, &query, "all", &self.preferences.language);
        let unfiltered_count = all_matching.len();
        let games = if self.library_filter == "all" {
            all_matching.clone()
        } else {
            all_matching
                .iter()
                .copied()
                .filter(|&i| {
                    let g = &self.games[i];
                    model::matches_filter(g, &self.library_filter, &self.preferences.custom_folders)
                })
                .collect()
        };
        let recent =
            if self.preferences.show_recent && self.library_filter == "all" && query.is_empty() {
                model::recent_from_filtered(&self.games, &all_matching)
            } else {
                vec![]
            };
        let section_width = (width - LIBRARY_LEFT_PADDING - LIBRARY_RIGHT_PADDING).max(1.);
        let grid_width = (section_width - 28. * scale).max(1.);
        let cover_scale = self.preferences.cover_width / 160.;
        let grid_cols = layout::grid_columns(grid_width, scale, cover_scale);
        let cover_width = layout::fit_row_item_width(grid_width, grid_cols, 16. * scale);
        let heading = if self.library_filter == "all" {
            self.i18n.modern("allGames")
        } else if self.library_filter == "favorites" {
            self.i18n.section("gameGrid", "favorites")
        } else {
            self.library_filter
                .split('\u{1f}')
                .map(|v| {
                    if v == "favorites" {
                        self.i18n.section("gameGrid", "favorites")
                    } else {
                        v.to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join(" · ")
        };
        let has_recent = !recent.is_empty();
        let mut content = div()
            .id(if installing {
                "installation-library-content"
            } else {
                "library-scroll"
            })
            .debug_selector(|| "library-scroll".into())
            .min_h_0()
            .flex()
            .flex_col();
        let mut recent_animating = false;
        let now = std::time::Instant::now();
        let dt = self
            .library_runtime
            .recent_hover_last
            .map(|prev| now.saturating_duration_since(prev).as_secs_f32().min(0.05))
            .unwrap_or(0.);
        for &index in &recent {
            let focus =
                &self.library_runtime.focus[&(model::identity(&self.games[index]), true)].handle;
            let hovered = self.library_runtime.recent_hovered == Some(index)
                || (self.keyboard_navigation && focus.contains_focused(window, cx));
            let target = if hovered { 1. } else { 0. };
            let entry = self
                .library_runtime
                .recent_hover_anim
                .entry(index)
                .or_insert(target);
            if self.preferences.reduce_motion {
                *entry = target;
            } else if (*entry - target).abs() > 0.001 {
                let step = (dt / 0.20).max(1. / 120.);
                if *entry < target {
                    *entry = (*entry + step).min(target);
                } else {
                    *entry = (*entry - step).max(target);
                }
                if (*entry - target).abs() > 0.001 {
                    recent_animating = true;
                } else {
                    *entry = target;
                }
            }
        }
        self.library_runtime
            .recent_hover_anim
            .retain(|idx, value| recent.contains(idx) && *value > 0.001);
        if recent_animating {
            self.library_runtime.recent_hover_last = Some(now);
            window.request_animation_frame();
        } else {
            self.library_runtime.recent_hover_last = None;
        }
        if !recent.is_empty() {
            let recent_cols = layout::recent_columns(section_width, main_width, scale);
            let recent_width =
                layout::fit_row_item_width((section_width - 4.).max(1.), recent_cols, 14. * scale);
            content =
                content.child(
                    div()
                        .mb(px(8.))
                        .child(self.library_section(
                            self.i18n.modern("continuePlaying"),
                            self.i18n.modern("recent"),
                            true,
                            cx,
                        ))
                        .child(
                            div()
                                .w_full()
                                .grid()
                                .grid_cols(recent_cols as u16)
                                .gap(px(14. * scale))
                                .px(px(2.))
                                .mt(px(-8. * scale))
                                .pt(px(10. * scale))
                                .pb(px(8. * scale))
                                .children(recent.into_iter().map(|index| {
                                    self.library_recent(index, recent_width, window, cx)
                                })),
                        ),
                );
        }
        if unfiltered_count > 0 {
            content = content.child(
                self.library_section(
                    heading,
                    self.i18n
                        .modern("gamesCount")
                        .replace("{n}", &games.len().to_string()),
                    !has_recent,
                    cx,
                ),
            );
            let list_mode = self.preferences.library_list;
            let gap_x = 16. * scale;
            let gap_y = if list_mode { 14. * scale } else { 18. * scale };
            let columns = if list_mode { 1usize } else { grid_cols };
            let scroll = (!installing).then_some(&self.library_runtime.scroll);
            let place = self.library_runtime.places[usize::from(installing)].clone();
            let place_top = place.top(scroll);
            let rows = rows::Rows {
                top: place_top + if list_mode { 0. } else { 12. * scale },
                height: cards::card_height(cover_width, list_mode, scale),
                gap: gap_y,
                columns,
            };
            let window_height = f32::from(window.viewport_size().height);
            let draws_all = self.library_runtime.draws_all;
            content = content.child(
                div()
                    .debug_selector(|| "library-collection".into())
                    .relative()
                    .w_full()
                    .gap_y(px(gap_y))
                    .when(list_mode, |d| d.flex().flex_col())
                    .when(!list_mode, |d| {
                        d.grid()
                            .grid_cols(grid_cols as u16)
                            .gap_x(px(gap_x))
                            .pt(px(12. * scale))
                            .pb(px(20. * scale))
                            .px(px(14. * scale))
                    })
                    .children(games.into_iter().enumerate().map(|(pos, index)| {
                        let width = if list_mode { section_width } else { cover_width };
                        if !draws_all
                            && !rows.near(pos, window_height)
                            && self.scene.active != Some(index)
                            && self.library_runtime.hovered != Some(index)
                        {
                            let focused = self
                                .library_runtime
                                .focus
                                .get(&(model::identity(&self.games[index]), false))
                                .is_some_and(|f| f.handle.contains_focused(window, cx));
                            if !focused {
                                return div()
                                    .id(SharedString::from(format!("game-{index}")))
                                    .debug_selector(move || format!("game-{index}"))
                                    .w(px(width))
                                    .h(px(rows.height))
                                    .min_w_0()
                                    .flex_shrink_0()
                                    .into_any_element();
                            }
                        }
                        if list_mode {
                            self.library_row(index, width, window, cx)
                        } else {
                            self.library_card(index, width, window, cx)
                        }
                    }))
                    .child(place.follow(place_top, scroll)),
            );
        } else if !self.library_scanning {
            content = content.child(self.library_empty(window, cx));
        }
        // Header and scrolling covers are siblings. Scrolling never changes the
        // controls' coordinates; cover pixels still pass beneath the glass header.
        // Negative inline gutter (-12px) + 24px/32px padding match App.css .game-grid-container
        // so leftmost zoomed/tilted covers have clearance and never clip against the scrollport.
        if installing {
            // Match the regular scrollport's net gutters without changing its scroll state.
            content = content
                .pl(px(LIBRARY_LEFT_PADDING))
                .pr(px(LIBRARY_RIGHT_PADDING));
        } else {
            content = content
                .track_scroll(&self.library_runtime.scroll)
                .absolute()
                // Scroll behind the toolbar's top margin; clip at the titlebar.
                .top(px(-LIBRARY_TOP_GAP))
                .bottom_0()
                .left(px(-SCROLL_OVERHANG))
                .right(px(-SCROLL_OVERHANG))
                .pl(px(LIBRARY_LEFT_PADDING + SCROLL_OVERHANG))
                .pr(px(LIBRARY_RIGHT_PADDING + SCROLL_OVERHANG))
                .pt(px(self.library_runtime.header_height.get()
                    + 16.
                    + LIBRARY_TOP_GAP))
                .pb(px(32.))
                .overflow_y_scroll();
        }
        let toolbar = self.library_toolbar(window, cx);
        let scrollbar = (!installing).then(|| self.library_scrollbar(cx)).flatten();
        let scroll_viewport = self.library_runtime.scroll_viewport.clone();
        let measure = canvas(
            move |bounds, _, _| scroll_viewport.set(bounds),
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .top(px(-LIBRARY_TOP_GAP));
        let workspace = div().relative().w_full();
        let workspace = if installing {
            workspace
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(toolbar)
                .child(content)
        } else {
            workspace
                .flex_1()
                .min_h_0()
                .child(content)
                .child(toolbar)
                .children(scrollbar)
                .child(measure)
        };

        div()
            .id("library-workspace")
            .font_family(crate::widgets::typography::BODY)
            .text_size(px(16. * scale))
            .line_height(relative(1.5))
            .font_weight(FontWeight::NORMAL)
            .flex()
            .flex_col()
            .size_full()
            .px(px(WORKSPACE_GUTTER))
            .pt(px(LIBRARY_TOP_GAP))
            .pb(px(if installing { 32. } else { 0. }))
            .when(installing, |d| d.overflow_y_scroll())
            .children(draft)
            .child(workspace)
            .into_any_element()
    }
    fn library_section(&self, title: String, note: String, first: bool, cx: &App) -> Div {
        let scale = self.preferences.scale;
        let colors = palette(cx);
        div()
            .debug_selector(move || {
                if first {
                    "library-section-first".into()
                } else {
                    "library-section".into()
                }
            })
            .flex()
            .items_baseline()
            .gap(px(10.))
            .mt(px(if first { 2. } else { 14. * scale }))
            .mb(px(12. * scale))
            .child(if neon::active(cx) {
                neon::section_title(&title, 18. * scale, 27. * scale, cx).into_any_element()
            } else {
                library_section_heading(title, scale, colors).into_any_element()
            })
            .child(
                div()
                    .text_size(px((16. / 1.2) * scale))
                    .line_height(px(20. * scale))
                    .text_color(rgb(colors.muted))
                    .child(note),
            )
    }
}

/// Renders a library section heading with the accent-tinted gradient and soft glow from `App.css`.
fn library_section_heading(title: String, scale: f32, colors: theme::Palette) -> Div {
    let font_size = px(18. * scale);
    let line_height = px(27. * scale);
    let mut heading_font = font(crate::widgets::typography::BODY).bold();
    heading_font.weight = FontWeight::BOLD;
    let (start, end) = colors.section_heading_gradient();
    let count = title.chars().count();
    let denom = count.saturating_sub(1).max(1) as f32;
    let runs: Vec<TextRun> = title
        .chars()
        .enumerate()
        .map(|(ix, ch)| {
            let color = theme::mix_rgb(start, end, ix as f32 / denom);
            TextRun {
                len: ch.len_utf8(),
                font: heading_font.clone(),
                color: rgb(color).into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            }
        })
        .collect();
    let glow = (!colors.performance && !title.is_empty()).then(|| {
        let glow_title = title.clone();
        let glow_font = heading_font.clone();
        let glow_color: Hsla = Hsla::from(rgb(colors.accent)).opacity(0.018);
        canvas(
            move |_, window, _| {
                let run = TextRun {
                    len: glow_title.len(),
                    font: glow_font.clone(),
                    color: glow_color,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                window
                    .text_system()
                    .shape_line(glow_title.clone().into(), font_size, &[run], None)
            },
            move |bounds, line, window, cx| {
                let base = bounds.origin + point(px(0.), px(2. * scale));
                let _ = line.paint(base, line_height, window, cx);
                for (ring_r, steps) in [(1.6 * scale, 6usize), (3.4 * scale, 10usize)] {
                    for step in 0..steps {
                        let angle = (step as f32 / steps as f32) * std::f32::consts::TAU;
                        let offset = point(px(angle.cos() * ring_r), px(angle.sin() * ring_r));
                        let _ = line.paint(base + offset, line_height, window, cx);
                    }
                }
            },
        )
        .absolute()
        .inset_0()
    });
    div()
        .relative()
        .text_size(font_size)
        .line_height(line_height)
        .font_weight(FontWeight::BOLD)
        .children(glow)
        .child(StyledText::new(title).with_runs(runs))
}
