//! The voice rooms of the moment in the sidebar, which anyone of the community opens.
use super::{voice::VoiceRow, *};

impl Shell {
    pub(super) fn temporary_rooms_section(&self, cx: &mut Context<Self>) -> Option<Div> {
        let scale = self.preferences.scale * letters();
        let text = |key| self.i18n.section("social", key);
        let rooms = self.temporary_rooms();
        let can_open = self.can_open_temporary_room();
        if rooms.is_empty() && !can_open {
            return None;
        }
        let add = div()
            .id("matrix-add-temporary-room")
            .debug_selector(|| "matrix-add-temporary-room".into())
            .cursor_pointer()
            .p(px(3.0))
            .rounded(px(6.0))
            .hover(|h| h.bg(ink_a(0xb4ffcd14)))
            .tooltip(hint::label(text("new_room")))
            .child(icon_colored("matrix-plus", ink(CRT_DIM)).size(px(21.0 * scale)))
            .on_click(cx.listener(|s, _, window, cx| {
                let channels = &mut s.community.channels;
                channels.create_channel_kind = None;
                channels.naming_temporary = !channels.naming_temporary;
                if channels.naming_temporary {
                    channels.create_channel_input.update(cx, |field, cx| field.clear(cx));
                    window.focus(&channels.create_channel_input.focus_handle(cx));
                }
                cx.notify();
            }));
        let header = div()
            .mt(px(6.0))
            .mb(px(2.0))
            .px(px(4.0))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(15.5 * scale))
                    .text_color(ink(CRT_DIM))
                    .child(words(text("temporary_rooms"))),
            )
            .children(can_open.then_some(add));
        // They come after the channels, whose rows count from zero.
        let first = self.community.channels.room_list.len();
        let mut section = div().flex().flex_col().gap(px(4.0)).child(header);
        if can_open && self.community.channels.naming_temporary {
            section = section.child(self.channel_name_form(cx));
        }
        for (index, room) in rooms.into_iter().enumerate() {
            let close = self.can_close_temporary_room(&room).then(|| {
                let id = room.id.clone();
                div()
                    .id(("matrix-close-temporary", index))
                    .debug_selector(move || format!("matrix-close-temporary-{index}"))
                    .flex_shrink_0()
                    .p(px(3.0))
                    .rounded(px(4.0))
                    .hover(|h| h.bg(ink_a(0xb4ffcd14)))
                    .tooltip(hint::label(text("close_room")))
                    .child(icon_colored("close", ink(CRT_MUTED)).size(px(13.0 * scale)))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        // The room, which is under it, is not entered.
                        cx.stop_propagation();
                        s.community.channels.delete_channel_confirm = Some(id.clone());
                        cx.notify();
                    }))
                    .into_any_element()
            });
            section = section.child(self.voice_channel_row(
                VoiceRow {
                    index: first + index,
                    id: room.id,
                    label: room.name,
                    temporary: Some(room.people),
                    end: close,
                },
                cx,
            ));
        }
        Some(section)
    }
}
