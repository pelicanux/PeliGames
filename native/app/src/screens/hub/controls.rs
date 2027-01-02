//! Controls and texts shared by the pages of the Hub.
use super::*;

impl Shell {
    pub(crate) fn addon_title_with_bubble(
        &mut self,
        key: String,
        name: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.addon_title(key, name.clone(), name, 13.6, cx)
    }

    /// The name on one line, as `shown`, with the whole of it in a bubble under the pointer.
    pub(super) fn addon_title(
        &mut self,
        key: String,
        name: String,
        shown: String,
        text_size: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let show_bubble = self.hub.hovered_title.as_deref() == Some(key.as_str());
        let hover_key = key.clone();
        let bubble = show_bubble.then(|| {
            deferred(
                div()
                    .occlude()
                    .absolute()
                    .bottom(px(21.))
                    .left_0()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(9.))
                    .bg(rgb(p.surface))
                    .border_1()
                    .border_color(Hsla::from(rgb(p.accent)).opacity(0.32))
                    .shadow(vec![BoxShadow {
                        color: Hsla::from(rgba(0x00000070)),
                        offset: point(px(0.), px(4.)),
                        blur_radius: px(12.),
                        spread_radius: px(0.),
                    }])
                    .font_family(crate::widgets::typography::BODY)
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(12.))
                    .text_color(rgb(p.text))
                    .whitespace_nowrap()
                    .child(name),
            )
            .with_priority(1500)
        });
        div()
            .id(SharedString::from(key))
            .relative()
            .w_full()
            .on_hover(cx.listener(move |s, over, _, cx| {
                if *over {
                    s.hub.hovered_title = Some(hover_key.clone());
                } else if s.hub.hovered_title.as_deref() == Some(hover_key.as_str()) {
                    s.hub.hovered_title = None;
                }
                cx.notify();
            }))
            .child(
                div()
                    .w_full()
                    .text_size(px(text_size))
                    .line_height(relative(1.3))
                    .font_weight(FontWeight::BOLD)
                    .truncate()
                    .child(shown),
            )
            .children(bubble)
    }

    pub(super) fn ht(&self, key: &str) -> String {
        self.i18n.section("addons", key)
    }

    pub(super) fn hub_control(
        &mut self,
        id: String,
        label: String,
        action: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let over = Hsla::from(rgb(palette(cx).text)).opacity(0.09);
        self.hub_raw_control(id, label, action, cx)
            .hover(move |d| d.bg(over))
    }

    pub(super) fn hub_raw_control(
        &mut self,
        id: String,
        label: String,
        action: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.hub_base_control(id, label, action, true, cx)
    }

    /// `dim` fades the control while an operation blocks the Hub. A control inside another one
    /// leaves that to the outer one, or it would fade twice.
    pub(super) fn hub_base_control(
        &mut self,
        id: String,
        label: String,
        action: Action,
        dim: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let focus = self
            .hub
            .focus
            .entry(id.clone())
            .or_insert_with(|| cx.focus_handle())
            .clone();
        let blocked = self.hub.blocks(&action);
        // While the queue goes on the cards do not fade, only what cannot be done in them.
        let dim = dim || self.hub.queue.running();
        button_frame(cx, SharedString::from(id.clone()))
            .debug_selector(move || id.clone())
            .when(!blocked, |d| d.track_focus(&focus).tab_index(0))
            .when(blocked && dim, |d| d.opacity(0.45))
            .focus(|d| d.border_color(rgb(palette(cx).accent)))
            .on_click(cx.listener({
                let action = action.clone();
                move |s, event: &ClickEvent, window, cx| {
                    // The keys already acted when they were pressed.
                    if !blocked && !matches!(event, ClickEvent::Keyboard(_)) {
                        s.hub_execute(action.clone(), window, cx);
                    }
                    cx.stop_propagation();
                }
            }))
            .on_key_down(cx.listener(move |s, e: &KeyDownEvent, window, cx| {
                if blocked {
                    return;
                }
                let key = e.keystroke.key.as_str();
                if ["up", "down"].contains(&key)
                    && s.hub.menu.is_none()
                    && matches!(&action, Action::Categories | Action::Versions(_))
                {
                    s.hub_execute(action.clone(), window, cx);
                    cx.stop_propagation();
                    return;
                }
                if s.hub_menu_key(key, window, cx) {
                    cx.stop_propagation();
                    return;
                }
                if ["enter", "space"].contains(&key) {
                    s.hub_execute(action.clone(), window, cx);
                    cx.stop_propagation();
                }
            }))
            .when(!label.is_empty(), |d| d.child(label))
    }

    pub(super) fn hub_link(
        &mut self,
        id: String,
        label: String,
        action: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let accent = rgb(palette(cx).accent);
        self.hub_raw_control(id, label, action, cx)
            .h_auto()
            .min_h(px(16.))
            .p_0()
            .border_0()
            .rounded_none()
            .bg(transparent_black())
            .justify_start()
            .gap(px(5.))
            .text_color(rgb(palette(cx).muted))
            .hover(move |d| d.bg(transparent_black()).text_color(accent))
    }

    pub(super) fn hub_icon(
        &mut self,
        id: String,
        name: &str,
        label: String,
        action: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.hub_control(id, String::new(), action, cx)
            .size(px(30.))
            .px_0()
            .rounded(px(9.))
            .tooltip(move |_, cx| cx.new(|_| Tip(label.clone())).into())
            .child(icon(cx, name).size(px(15.)))
    }
}

pub(crate) struct Tip(pub(crate) String);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        div()
            .max_w(px(320.))
            .whitespace_normal()
            .line_height(relative(1.4))
            .px(px(12.))
            .py(px(8.))
            .rounded(px(10.))
            .bg(rgb(p.surface))
            .border_1()
            .border_color(Hsla::from(rgb(p.accent)).opacity(0.32))
            .shadow(vec![BoxShadow {
                color: Hsla::from(rgba(0x00000070)),
                offset: point(px(0.), px(6.)),
                blur_radius: px(14.),
                spread_radius: px(0.),
            }])
            .font_family(crate::widgets::typography::BODY)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(12.))
            .text_color(rgb(p.text))
            .child(self.0.clone())
    }
}
