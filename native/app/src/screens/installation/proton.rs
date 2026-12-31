//! The choice of the Proton that runs the game, with the search in its list.
use super::{fields::frame, stages::Stage, *};
use crate::widgets::{
    button,
    input::TextInput,
    proton_picker,
    selection::{anchor_tracker, compact_option, compact_surface},
};

/// The most that the list takes. It opens upwards, where the form leaves room for it, and only
/// goes down when the panel is scrolled and there is less than this above.
const LIST_HEIGHT: f32 = 250.;
const GAP: f32 = 8.;

impl Shell {
    pub(super) fn proton_stage(&self, cx: &mut Context<Self>) -> Div {
        let proton_hint =
            self.hints.register("installation-proton-info".into(), self.entry_text("protonHint"));
        let info = control(cx, "installation-proton-info")
            .tab_stop(false)
            .relative()
            .size(px(18.))
            .p_0()
            .child(icon(cx, "installation-info").size(px(16.)).text_color(rgb(palette(cx).muted)))
            .child(crate::widgets::hint::anchor(proton_hint))
            .on_hover(cx.listener(|s, over, _, cx| {
                if *over {
                    s.begin_hint("installation-proton-info", false, cx)
                } else {
                    s.hints.leave("installation-proton-info");
                    cx.notify();
                }
            }));
        let field = if self.proton_is_missing(cx) {
            self.proton_setup_field(cx).into_any_element()
        } else {
            self.proton_field(cx).into_any_element()
        };
        let content = div()
            .id("installation-proton-field")
            .min_w_0()
            .relative()
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(field)
            .on_key_down(cx.listener(Self::proton_list_key))
            .when(self.installation_proton_open, |view| view.children(self.proton_list(cx)));
        self.stage(Stage::Proton, "proton", Some(info.into_any_element()), content, cx)
    }

    fn proton_field(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let chosen = self
            .installation_runners
            .iter()
            .find(|runner| runner.path == self.installation_proton)
            .map(|runner| runner.display_name())
            .unwrap_or_else(|| self.entry_text("selectProton"));
        frame(cx)
            .id("installation-proton")
            .tab_index(0)
            .focus(|style| style.border_color(rgb(palette(cx).accent)))
            .debug_selector(|| "installation-proton".into())
            .justify_between()
            .text_size(px(13. * self.preferences.scale))
            .cursor_pointer()
            .child(anchor_tracker(self.installation_layout.proton_anchor.clone()))
            .child(div().flex_1().min_w_0().truncate().child(chosen))
            .child(icon(cx, "chevronDown").size(px(12.)))
            .on_click(cx.listener(|s, _, window, cx| s.toggle_proton_list(window, cx)))
    }

    pub(super) fn toggle_proton_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.installation_proton_open = !self.installation_proton_open;
        if self.installation_proton_open && !self.proton_is_missing(cx) {
            let placeholder = self.i18n.section("ui-modern-game-options", "search_proton_versions");
            let scale = self.preferences.scale;
            let query = cx.new(|cx| {
                let mut input = proton_picker::query(placeholder, scale, cx);
                input.enable_tab_stop();
                input
            });
            self.installation_layout.query_subscription =
                Some(cx.observe(&query, |_, _, cx| cx.notify()));
            query.focus_handle(cx).focus(window);
            self.installation_layout.query = Some(query);
        }
        cx.notify();
    }

    fn proton_list_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" && self.installation_proton_open {
            self.installation_proton_open = false;
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn proton_list(&self, cx: &mut Context<Self>) -> Option<Deferred> {
        let content = if self.proton_is_missing(cx) {
            self.proton_alternatives(cx)
        } else {
            self.proton_versions(self.installation_layout.query.clone()?, cx)
        };
        let anchor = self.installation_layout.proton_anchor.clone();
        let above = anchor.get().top() >= px(LIST_HEIGHT + 2. * GAP);
        let list = compact_surface(cx, "installation-runners-list".into(), 0.)
            .debug_selector(|| "installation-runners-list".into())
            .absolute()
            .left_0()
            .map(|list| {
                if above {
                    list.bottom(relative(1.)).mb(px(GAP))
                } else {
                    list.top(relative(1.)).mt(px(GAP))
                }
            })
            .w_full()
            .on_mouse_down_out(cx.listener(move |s, event: &MouseDownEvent, _, cx| {
                if s.installation_proton_open && !anchor.get().contains(&event.position) {
                    s.installation_proton_open = false;
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(Self::proton_list_key))
            .child(content);
        Some(deferred(list).with_priority(450))
    }

    fn proton_versions(&self, query: Entity<TextInput>, cx: &mut Context<Self>) -> Div {
        let scale = self.preferences.scale;
        let needle = query.read(cx).content.trim().to_lowercase();
        let focus = Hsla::from(rgb(palette(cx).accent)).opacity(0.22);
        let rows = self
            .installation_runners
            .iter()
            .enumerate()
            .filter(|(_, runner)| needle.is_empty() || runner.name.to_lowercase().contains(&needle))
            .map(|(index, runner)| {
                let path = runner.path.clone();
                let row = div()
                    .id(SharedString::from(format!("installation-runner-{index}")))
                    .tab_index(0)
                    .focus(|row| row.bg(focus))
                    .debug_selector(move || format!("installation-runner-{index}"))
                    .flex()
                    .cursor_pointer();
                let selected = self.installation_proton == runner.path;
                compact_option(row, runner.display_name(), selected, scale, cx)
                    .children((index == 0).then(|| self.recommended_tag(cx)))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.installation_proton = path.clone();
                        s.installation_proton_open = false;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let manage = self.i18n.section("ui-modern-game-options", "manage_versions");
        let manage = button(cx, "installation-proton-manage", manage)
            .w_full()
            .justify_start()
            .tab_index(0)
            .focus(|row| row.bg(focus))
            .on_click(cx.listener(|s, _, _, cx| s.visit_proton_page(cx)))
            .into_any_element();
        let empty = self.entry_text("noInstalledProtons");
        proton_picker::content(query, rows, manage, empty, LIST_HEIGHT, scale, cx)
    }
}
