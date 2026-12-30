//! What the accounts show to the others and how the conversations call the person.
use super::*;

impl Shell {
    pub(super) fn connection_shown_to_others(&self, look: Look, cx: &mut Context<Self>) -> Div {
        let sharing = self.preferences.connections.matrix_sharing;
        let presence = self.connections.presence.as_ref();
        let recording = presence.is_some_and(|presence| presence.status().preferences.enabled);
        card(look, cx)
            .child(title(look, self.connection_text("shown_to_others")))
            .child(
                self.connection_switch("matrix-sharing", "sharing", sharing, look, cx).on_click(
                    cx.listener(|s, _, _, cx| s.set_connection_preference("sharing", cx)),
                ),
            )
            .child(
                self.connection_switch("discord-presence", "recording", recording, look, cx)
                    .on_click(cx.listener(|s, _, _, cx| s.toggle_discord_presence(cx))),
            )
    }

    pub(super) fn connection_conversations(&self, look: Look, cx: &mut Context<Self>) -> Div {
        let p = &self.preferences.connections;
        card(look, cx)
            .child(title(look, self.connection_text("conversations")))
            .child(
                self.connection_switch("matrix-covers", "covers", p.matrix_covers, look, cx)
                    .on_click(cx.listener(|s, _, _, cx| s.set_connection_preference("covers", cx))),
            )
            .child(
                self.connection_switch("matrix-sound", "sound", p.sound_enabled, look, cx)
                    .on_click(cx.listener(|s, _, _, cx| s.set_connection_preference("sound", cx))),
            )
            .when(p.sound_enabled, |d| d.child(self.connection_volume(look, cx)))
    }

    /// `key` is the one of the title, and the hint has the same with `_hint`.
    fn connection_switch(
        &self,
        id: &'static str,
        key: &str,
        on: bool,
        look: Look,
        cx: &App,
    ) -> Stateful<Div> {
        let row = look
            .row(12.)
            .id(id)
            .debug_selector(move || id.into())
            .mt(look.px(8.))
            .px(look.px(8.))
            .mx(look.px(-8.))
            .py(look.px(7.))
            .rounded(look.px(10.))
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .hover(|d| d.bg(palette(cx).card2))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(look.px(14.))
                    .child(self.connection_text(key))
                    .child(note(look, self.connection_text(&format!("{key}_hint")))),
            )
            .child(toggle::rail(cx, SharedString::from(format!("{id}-rail")), on, false));
        reached(look, row)
    }

    fn connection_volume(&self, look: Look, cx: &mut Context<Self>) -> Div {
        let volume = self.preferences.connections.sound_volume;
        let share = f32::from(volume) / 100.;
        let label = self.connection_text("volume").replace("{volume}", &volume.to_string());
        let track = div()
            .relative()
            .h(px(6.))
            .w_full()
            .rounded_full()
            .bg(palette(cx).line)
            .child(div().h_full().w(relative(share)).rounded_full().bg(look.accent))
            .child(
                div()
                    .absolute()
                    .left(relative(share))
                    .top(px(-5.))
                    .ml(px(-8.))
                    .size(px(16.))
                    .rounded_full()
                    .bg(look.accent),
            );
        let slider = div()
            .id("matrix-volume")
            .debug_selector(|| "matrix-volume".into())
            .relative()
            .flex_1()
            .min_w(px(50.))
            .h(px(26.))
            .px(px(3.))
            .flex()
            .items_center()
            .rounded(px(8.))
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .child(track)
            .child(hint::anchor(self.connections.volume_bounds.clone()))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, e: &MouseDownEvent, _, cx| {
                    s.connections.volume_dragging = true;
                    s.drag_sound_volume(e.position, cx);
                }),
            )
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if s.connections.volume_dragging && e.pressed_button == Some(MouseButton::Left) {
                    s.drag_sound_volume(e.position, cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, cx| s.finish_sound_volume(cx)))
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| s.finish_sound_volume(cx)),
            )
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                let volume = s.preferences.connections.sound_volume;
                let next = match e.keystroke.key.as_str() {
                    "left" | "down" => volume.saturating_sub(1),
                    "right" | "up" => volume.saturating_add(1),
                    "home" => 0,
                    "end" => 100,
                    _ => return,
                };
                s.set_sound_volume(next, cx);
                cx.stop_propagation();
            }));
        let test = self.connection_text("test_sound");
        look.row(12.)
            .mt(look.px(10.))
            .child(note(look, label).flex_shrink_0().w(look.px(96.)))
            .child(reached(look, slider))
            .child(
                button(
                    look,
                    "matrix-sound-test".into(),
                    "connection-sound",
                    test,
                    false,
                    volume > 0,
                )
                .when(volume > 0, |d| {
                    d.on_click(cx.listener(|s, _, _, cx| s.test_notification_sound(cx)))
                }),
            )
    }
}
