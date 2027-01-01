//! The menu that comes in from the left: the destinations of the sidebar of the window, in the
//! same order and with the same names and icons, the community, which the window has in the bar of
//! the library, and under them the ways out: back to the window, or closing the launcher.
use super::{
    Event, FullScreen,
    metrics::{CONTROL, HEADER, Metrics, SMALL},
    parts::RADIUS,
    roll::Roll,
};
use crate::{
    navigation::{NavDestination, Route},
    screens::dock::{catalog::AppInfo, look},
    state::Shell,
    widgets::{
        focus_nav::{FocusNav, Target},
        glide::Glide,
        palette,
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::{
    dock::{Entry, Group},
    navigation_sound::Tone,
};
use std::time::{Duration, Instant};

pub(super) const EXIT: &str = "full-screen-exit";
pub(super) const QUIT: &str = "full-screen-quit";
const WIDTH: f32 = 424.;
const PADDING: f32 = 24.;
const GAP: f32 = 4.;
const HEADING: f32 = 30.;
/// The letters of the destinations.
const TITLE: f32 = 26.;
/// Space around the ways out, at the bottom.
const FOOT: f32 = 10.;
const SLIDE: Duration = Duration::from_millis(180);

pub(super) struct Menu {
    nav: FocusNav,
    /// What the sidebar leaves to its shortcuts, while that list is the open one.
    shortcuts: Option<FocusNav>,
    /// How much of the panel is on the screen.
    slide: Glide,
    roll: Roll,
}

#[derive(Clone, Copy)]
enum Choice {
    Go(NavDestination),
    Shortcuts,
    Leave,
    Quit,
}

struct Item {
    id: SharedString,
    choice: Choice,
    icon: &'static str,
    label: String,
    description: String,
    badge: Option<usize>,
    selected: bool,
}

enum Row {
    Heading(String),
    Item(Item),
}

impl Menu {
    fn new(now: Instant, reduced: bool) -> Self {
        let start = if reduced { 1. } else { 0. };
        Self {
            nav: Default::default(),
            shortcuts: None,
            slide: Glide::between(start, 1., SLIDE, now),
            roll: Default::default(),
        }
    }

    pub fn nav(&mut self) -> &mut FocusNav {
        self.shortcuts.as_mut().unwrap_or(&mut self.nav)
    }

    /// Keeps the focus in view. The ways out do not scroll with the others.
    fn follow(&mut self, view: f32) {
        let Some(target) = self.nav().current().cloned() else {
            return;
        };
        if way_out(&target.id).is_some() {
            self.roll.leave(&target);
        } else {
            self.roll.follow(Some(&target), view);
        }
    }
}

fn way_out(id: &str) -> Option<Choice> {
    match id {
        EXIT => Some(Choice::Leave),
        QUIT => Some(Choice::Quit),
        _ => None,
    }
}

/// What stays at the bottom of the menu.
fn ways_out(shell: &Shell) -> Vec<Item> {
    let item = |id: &'static str, choice, icon, text| Item {
        id: id.into(),
        choice,
        icon,
        label: shell.i18n.section("full-screen", text),
        description: String::new(),
        badge: None,
        selected: false,
    };
    vec![
        item(EXIT, Choice::Leave, "exit-fullscreen", "exit"),
        item(QUIT, Choice::Quit, "exit-door", "quit"),
    ]
}

/// The open list, read from what the sidebar shows.
/// `here` is where the mode is, when no page of the window is being visited.
fn rows(shell: &Shell, shortcuts: bool, here: Option<NavDestination>, cx: &App) -> Vec<Row> {
    let selected = |target| here.map_or_else(|| shell.is_at(target, cx), |here| here == target);
    let item = |id: String, info: AppInfo| {
        let library = info.target == Route::Library.into();
        Row::Item(Item {
            id: format!("full-screen-menu-{id}").into(),
            selected: selected(info.target),
            choice: Choice::Go(info.target),
            icon: info.icon,
            label: info.name,
            description: info.description,
            badge: library.then_some(shell.games.len()).filter(|games| *games > 0),
        })
    };
    let app = |app| item(format!("{app:?}"), shell.dock_app_info(app));
    let unpinned = shell.dock_unpinned();
    if shortcuts {
        let heading = Row::Heading(shell.dock_launcher_text()[0].clone());
        return std::iter::once(heading).chain(unpinned.into_iter().map(app)).collect();
    }
    let [label, description] = shell.dock_launcher_text();
    let launcher = (!unpinned.is_empty()).then_some(Row::Item(Item {
        id: "full-screen-menu-shortcuts".into(),
        choice: Choice::Shortcuts,
        icon: "dock-brand",
        label,
        description,
        badge: None,
        selected: false,
    }));
    let entries = shell.dock_entries();
    let group = Entry::Group(Group::Community);
    // First in its group, or at the end.
    let place = entries.iter().position(|entry| *entry == group).unwrap_or(entries.len());
    let mut rows: Vec<Row> = entries
        .into_iter()
        .map(|entry| match entry {
            Entry::App(pinned) => app(pinned),
            entry => Row::Heading(shell.dock_group_name(&entry)),
        })
        .collect();
    rows.insert((place + 1).min(rows.len()), item("Social".into(), shell.community_info()));
    launcher.into_iter().chain(rows).collect()
}

impl FullScreen {
    /// Opens the menu, or closes it when it is open.
    pub(super) fn toggle_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            self.sound(Tone::Back, cx);
            return;
        }
        self.options = None;
        self.menu = Some(Menu::new(cx.background_executor().now(), self.reduced));
        self.sound(Tone::Confirm, cx);
    }

    /// What of the menu is being seen in the mode itself.
    fn here(&self) -> Option<NavDestination> {
        let community = self.in_community();
        let place = if community { NavDestination::Social } else { Route::Library.into() };
        (!self.visiting).then_some(place)
    }

    /// Goes back from the shortcuts to the menu, and from the menu to what is under it.
    pub(super) fn leave_menu(&mut self) -> bool {
        let Some(menu) = &mut self.menu else {
            return false;
        };
        if menu.shortcuts.take().is_some() {
            menu.roll.forget();
        } else {
            self.menu = None;
        }
        true
    }

    fn choose_in_menu(&mut self, choice: Choice, cx: &mut Context<Self>) {
        match choice {
            Choice::Go(target) => cx.emit(Event::Go(target)),
            Choice::Leave => self.leave_with(Event::Leave, cx),
            Choice::Quit => cx.emit(Event::Quit),
            Choice::Shortcuts => {
                if let Some(menu) = &mut self.menu {
                    menu.shortcuts = Some(FocusNav::default());
                    menu.roll.forget();
                }
            }
        }
    }

    /// Confirms what is in focus in the menu.
    pub(super) fn confirm_in_menu(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let Some(shell) = self.shell.upgrade() else {
            return false;
        };
        if let Some(choice) = way_out(id) {
            self.choose_in_menu(choice, cx);
            return true;
        }
        let shortcuts = self.menu.as_ref().is_some_and(|menu| menu.shortcuts.is_some());
        let choice =
            rows(shell.read(cx), shortcuts, self.here(), cx).into_iter().find_map(
                |row| match row {
                    Row::Item(item) if item.id == id => Some(item.choice),
                    _ => None,
                },
            );
        if let Some(choice) = choice {
            self.choose_in_menu(choice, cx);
        }
        choice.is_some()
    }

    /// The panel from `top` to `bottom` of the screen, over a veil that closes it.
    pub(super) fn menu_layer(
        &mut self,
        top: Pixels,
        bottom: Pixels,
        metrics: &Metrics,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let shell = self.shell.upgrade()?;
        let here = self.here();
        let menu = self.menu.as_mut()?;
        let now = cx.background_executor().now();
        if menu.slide.moving(now) {
            window.request_animation_frame();
        }
        let shown = menu.slide.value(now);
        if shell.read(cx).nav_motion.borrow().moving(shell.read(cx).motion_time()) {
            window.request_animation_frame();
        }
        let out = if menu.shortcuts.is_none() { ways_out(shell.read(cx)) } else { Vec::new() };
        let rows = rows(shell.read(cx), menu.shortcuts.is_some(), here, cx);

        let width = metrics.of(WIDTH - 2. * PADDING);
        let mut cursor = metrics.of(GAP * 2.);
        let areas: Vec<_> = rows
            .iter()
            .map(|row| {
                let height = match row {
                    Row::Heading(name) if name.is_empty() => metrics.of(HEADING / 2.),
                    Row::Heading(_) => metrics.of(HEADING),
                    Row::Item(_) => metrics.of(CONTROL),
                };
                let origin = point(metrics.px(PADDING), px(cursor));
                cursor += height + metrics.of(GAP);
                Bounds::new(origin, size(px(width), px(height)))
            })
            .collect();
        let targets = rows.iter().zip(&areas).filter_map(|(row, &area)| match row {
            Row::Item(item) => Some(Target { id: item.id.clone(), group: "menu", area }),
            Row::Heading(_) => None,
        });
        // For the directions they are after the last destination, wherever the list is scrolled to.
        let below = |start: f32, index: usize| {
            let top = start + metrics.of((CONTROL + GAP) * index as f32);
            let origin = point(metrics.px(PADDING), px(top));
            Bounds::new(origin, size(px(width), metrics.px(CONTROL)))
        };
        let last = out.iter().enumerate().map(|(index, item)| Target {
            id: item.id.clone(),
            group: "menu",
            area: below(cursor, index),
        });
        menu.nav().sync(targets.chain(last).collect());
        // In the mode the panel also goes under the name at the top.
        let header = (metrics.px(HEADER) - top).max(metrics.px(GAP * 2.));
        let foot = match out.len() as f32 {
            0. => px(0.),
            count => metrics.px(count * (CONTROL + GAP) - GAP + 2. * FOOT),
        };
        let view = px(metrics.height) - top - bottom - header - foot;
        menu.follow(f32::from(view));
        let focused = menu.nav().current().map(|target| target.id.clone());
        let scroll = menu.roll.scroll.clone();

        let colors = palette(cx);
        let draw = |item: Item, area, cx: &mut Context<Self>| {
            let lit = focused.as_ref() == Some(&item.id);
            let id = item.id.clone();
            let face = item.face(lit, shell.read(cx), metrics, cx);
            self.target(id, area, lit, RADIUS, face, metrics, cx).into_any_element()
        };
        let out = (!out.is_empty()).then(|| {
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .w_full()
                .h(foot)
                .border_t_1()
                .border_color(colors.line)
                .children(out.into_iter().enumerate().map(|(index, item)| {
                    draw(item, below(metrics.of(FOOT), index), cx)
                }))
        });
        let content: Vec<_> = rows
            .into_iter()
            .zip(areas)
            .map(|(row, area)| match row {
                Row::Heading(name) => heading(name, area, metrics, cx).into_any_element(),
                Row::Item(item) => draw(item, area, cx),
            })
            .collect();
        let list = div()
            .id("full-screen-menu-list")
            .absolute()
            .top(header)
            .left_0()
            .w_full()
            .h(view)
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .child(div().relative().w_full().h(px(cursor + metrics.of(GAP))).children(content));
        let panel = div()
            .id("full-screen-menu")
            .debug_selector(|| "full-screen-menu".into())
            .occlude()
            .absolute()
            .top_0()
            .bottom_0()
            .left(metrics.px(WIDTH) * (shown - 1.))
            .w(metrics.px(WIDTH))
            .border_r_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.background))
            .child(list)
            .children(out);
        Some(
            div()
                .id("full-screen-menu-veil")
                .occlude()
                .absolute()
                .top(top)
                .bottom(bottom)
                .left_0()
                .w_full()
                .bg(Hsla::from(rgba(0x000000a6)).opacity(shown))
                .on_click(cx.listener(|s, _, _, cx| {
                    if s.menu.is_some() {
                        s.toggle_menu(cx);
                        cx.notify();
                    }
                }))
                .child(panel)
                .into_any_element(),
        )
    }
}

fn heading(name: String, area: Bounds<Pixels>, metrics: &Metrics, cx: &App) -> Div {
    div()
        .absolute()
        .left(area.left() + metrics.px(12.))
        .top(area.top())
        .h(area.size.height)
        .flex()
        .items_end()
        .text_size(metrics.px(SMALL))
        .line_height(relative(1.5))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(palette(cx).muted))
        .child(name.to_uppercase())
}

impl Item {
    fn face(self, focused: bool, shell: &Shell, metrics: &Metrics, cx: &App) -> Div {
        let colors = palette(cx);
        // The motion and the arrow of the dock, with the focus in the place of the mouse.
        let hover = shell.nav_motion.borrow_mut().sample(
            &self.id,
            focused,
            shell.motion_time(),
            shell.preferences.reduce_motion,
        );
        let look::Highlight { ink, selected: open, .. } =
            shell.dock_highlight(&self.id, focused, self.selected, cx);
        let scale = metrics.scale * 1.1;
        let badge = shell.dock_badge(self.icon, ink, scale, hover.scale, cx);
        div()
            .relative()
            .size_full()
            .px(metrics.px(12.))
            .flex()
            .items_center()
            .gap(metrics.px(14.))
            .rounded(metrics.px(RADIUS))
            .text_color(ink)
            .child(
                look::arrow(false, 3. * metrics.scale, open, ink)
                    .left(metrics.px(3.))
                    .top(metrics.px((CONTROL - 18.) / 2.)),
            )
            .child(
                div()
                    .size(metrics.px(38.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(badge),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(look::title(self.label, metrics.px(TITLE)))
                    .when(!self.description.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(metrics.px(SMALL))
                                .line_height(relative(1.35))
                                .text_color(rgb(colors.muted))
                                .truncate()
                                .child(self.description),
                        )
                    }),
            )
            .children(self.badge.map(|count| {
                look::title(count.to_string(), metrics.px(TITLE)).flex_shrink_0().opacity(0.75)
            }))
    }
}
