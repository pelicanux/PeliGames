//! The menus of the Hub: one open at a time, with the arrows moving among its options.
use super::*;
use crate::widgets::selection;

/// Every value of the category filter, in the order of its menu.
pub(super) const CATEGORIES: [&str; 4] = ["all", "mods", "frame-generation", "captures"];

const MENU_HEIGHT: f32 = 240.;
/// An option and its margins.
const MENU_ROW: f32 = 30.;

impl Shell {
    /// The surface of the open menu. A press outside closes it, except on the control that opened
    /// it, which closes it with its own click.
    pub(super) fn hub_menu(
        &self,
        id: String,
        width: f32,
        rows: Vec<Stateful<Div>>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let anchor = self.hub.menu_anchor.clone();
        selection::compact_surface(cx, id.clone().into(), width)
            .debug_selector(move || id.clone())
            .max_h(px(MENU_HEIGHT))
            .overflow_y_scroll()
            .track_scroll(&self.hub.menu_scroll)
            .children(rows.into_iter().map(|row| row.flex_shrink_0()))
            .on_mouse_down_out(cx.listener(move |s, event: &MouseDownEvent, _, cx| {
                if !anchor.get().contains(&event.position) {
                    s.hub.menu = None;
                    cx.notify();
                }
            }))
    }

    pub(super) fn hub_category_filter(&mut self, cx: &mut Context<Self>) -> Div {
        let trigger = self
            .hub_control(
                "hub-categories".into(),
                String::new(),
                Action::Categories,
                cx,
            )
            .relative()
            .h(px(34.))
            .px(px(13.))
            .gap(px(6.))
            .rounded_full()
            .child(icon(cx, "hub-filter").size(px(15.)))
            .child(self.ht(&self.hub.category))
            .child(icon(cx, "chevronDown").size(px(10.)));
        let open = self.hub.menu.as_deref() == Some("categories");
        let trigger = trigger.when(open, |d| {
            d.child(selection::anchor_tracker(self.hub.menu_anchor.clone()))
        });
        let menu = open.then(|| {
            let rows = CATEGORIES.map(|key| {
                let control = self.hub_raw_control(
                    format!("hub-category-{key}"),
                    String::new(),
                    Action::Category(key.into()),
                    cx,
                );
                let selected = self.hub.category == key;
                selection::compact_option(control, self.ht(key), selected, 1., cx)
            });
            deferred(
                self.hub_menu("hub-category-menu".into(), 190., rows.into(), cx)
                    .absolute()
                    .top(px(40.))
                    .right_0(),
            )
            .with_priority(1201)
        });
        div()
            .relative()
            .flex_shrink_0()
            .child(trigger)
            .children(menu)
    }

    /// The version in use, as the control that chooses among the ones kept on disk.
    pub(super) fn hub_version_choice(
        &mut self,
        id: &str,
        selected: &str,
        versions: &[String],
        cx: &mut Context<Self>,
    ) -> Div {
        let open = self.hub.menu.as_deref() == Some(id);
        let trigger = self
            .hub_base_control(
                format!("hub-version-{id}"),
                format!("v{selected}"),
                Action::Versions(id.into()),
                false,
                cx,
            )
            .relative()
            .h(px(20.))
            .px(px(6.))
            .gap(px(4.))
            .rounded(px(6.))
            .text_size(px(10.5))
            .child(icon(cx, "chevronDown").size(px(8.)))
            .when(open, |d| {
                d.child(selection::anchor_tracker(self.hub.menu_anchor.clone()))
            });
        let menu = open.then(|| {
            let rows = versions
                .iter()
                .map(|version| {
                    let control = self.hub_raw_control(
                        format!("hub-version-{id}-{version}"),
                        String::new(),
                        Action::Version(id.into(), version.clone()),
                        cx,
                    );
                    selection::compact_option(
                        control,
                        format!("v{version}"),
                        version == selected,
                        1.,
                        cx,
                    )
                })
                .collect();
            let menu = self.hub_menu(format!("hub-version-menu-{id}"), 150., rows, cx);
            div().absolute().top(px(24.)).left_0().child(
                deferred(anchored().snap_to_window_with_margin(px(8.)).child(menu))
                    .with_priority(1201),
            )
        });
        div().relative().child(trigger).children(menu)
    }

    fn hub_menu_items(&self) -> (Vec<String>, String, Option<String>) {
        match self.hub.menu.as_deref() {
            Some("categories") => (
                CATEGORIES
                    .into_iter()
                    .map(|v| format!("hub-category-{v}"))
                    .collect(),
                "hub-categories".into(),
                Some(format!("hub-category-{}", self.hub.category)),
            ),
            Some(id) => {
                let status = self.hub.overview.as_ref().and_then(|overview| {
                    let entries = overview.entries();
                    let entry = entries.iter().find(|entry| entry.manifest.id == id)?;
                    Some(overview.status(entry))
                });
                let status = status.unwrap_or_default();
                let option = |version: &String| format!("hub-version-{id}-{version}");
                (
                    status.versions.iter().map(option).collect(),
                    format!("hub-version-{id}"),
                    status.installed.as_ref().map(option),
                )
            }
            None => (vec![], String::new(), None),
        }
    }
    pub(super) fn hub_execute(&mut self, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        let trigger = matches!(&action, Action::Category(_) | Action::Version(..))
            .then(|| self.hub_menu_items().1);
        let opens = matches!(&action, Action::Categories | Action::Versions(_));
        let opens_report = matches!(&action, Action::Report(_));
        self.hub_action(action, cx);
        if opens_report
            && let Some(report) = &self.hub.report
        {
            w.focus(&report.focus);
            return;
        }
        let target = if opens && self.hub.menu.is_some() {
            let (keys, _, selected) = self.hub_menu_items();
            // The menu was not laid out yet, so the place of the option is a count of rows.
            let index = keys.iter().position(|key| Some(key) == selected.as_ref());
            let above = (index.unwrap_or(0) as f32 - 3.).max(0.) * MENU_ROW;
            self.hub.menu_scroll.set_offset(point(px(0.), px(-above)));
            selected
        } else {
            trigger
        };
        if let Some(target) = target {
            let focus = self
                .hub
                .focus
                .entry(target)
                .or_insert_with(|| cx.focus_handle())
                .clone();
            w.focus(&focus);
        }
    }
    pub(super) fn hub_menu_key(
        &mut self,
        key: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.hub.menu.is_none() {
            return false;
        }
        let (keys, trigger, _) = self.hub_menu_items();
        if key == "escape" {
            self.hub.menu = None;
            if let Some(focus) = self.hub.focus.get(&trigger) {
                w.focus(focus);
            }
            cx.notify();
            return true;
        }
        if keys.is_empty() || !["up", "down", "home", "end"].contains(&key) {
            return false;
        }
        let current = keys
            .iter()
            .position(|k| self.hub.focus.get(k).is_some_and(|f| f.is_focused(w)))
            .unwrap_or(0);
        let index = match key {
            "home" => 0,
            "end" => keys.len() - 1,
            "up" => (current + keys.len() - 1) % keys.len(),
            _ => (current + 1) % keys.len(),
        };
        let focus = self
            .hub
            .focus
            .entry(keys[index].clone())
            .or_insert_with(|| cx.focus_handle())
            .clone();
        w.focus(&focus);
        self.hub.menu_scroll.scroll_to_item(index);
        cx.notify();
        true
    }
}
