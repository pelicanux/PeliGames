//! The voice rooms that are open now, over the posts, and the way to open one.
use super::*;
use peligames_desktop::matrix::TemporaryRoom;

/// How many pictures the line of a room has place for.
const FACES: usize = 5;

impl Social {
    /// `None` when there are no rooms and the person cannot open one.
    pub(super) fn rooms(
        &self,
        s: &Shell,
        look: Look,
        needs: &mut Needs,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let rooms = s.temporary_rooms();
        let can_open = s.can_open_temporary_room();
        if rooms.is_empty() && !can_open {
            return None;
        }
        let chat = look
            .icon_button("social-open-chat", "matrix", look.text(s, "open_in_chat"))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::OpenChat)));
        let title = look
            .row(8.)
            .justify_between()
            .child(look.note(look.text(s, "rooms")).font_weight(FontWeight::SEMIBOLD))
            .child(chat);
        let lines: Vec<_> = rooms
            .iter()
            .map(|room| {
                needs.people.extend(room.people.iter().take(FACES).cloned());
                self.room_line(s, room, look, cx)
            })
            .collect();
        let new = can_open.then(|| {
            if self.naming_room {
                self.room_form(s, look, cx).into_any_element()
            } else {
                look.button("social-new-room", "matrix-speaker", look.text(s, "new_room"), false)
                    .justify_center()
                    .on_click(cx.listener(|s, _, window, cx| {
                        s.naming_room = true;
                        window.focus(&s.room.focus_handle(cx));
                        cx.notify();
                    }))
                    .into_any_element()
            }
        });
        let list = div().flex().flex_col().gap(look.px(8.));
        Some(list.child(title).children(lines).children(new))
    }

    fn room_line(&self, s: &Shell, room: &TemporaryRoom, look: Look, cx: &Context<Self>) -> Div {
        let close = s.can_close_temporary_room(room).then(|| self.close_room(s, room, look, cx));
        if s.in_voice_of(&room.id) {
            return self.current_room(s, room, close, look, cx);
        }
        let names: Vec<_> = room.people.iter().map(|user| s.community.short_name(user)).collect();
        let faces = room.people.iter().take(FACES).map(|user| look.avatar(s, user, 24.));
        let more = room.people.len().saturating_sub(FACES);
        let id = room.id.clone();
        let enter = look
            .button(
                format!("social-enter-{id}"),
                "matrix-speaker",
                look.text(s, "enter_room"),
                true,
            )
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::EnterRoom(id.clone()))));
        look.row(10.)
            .px(look.px(12.))
            .py(look.px(9.))
            .rounded(look.px(14.))
            .border_1()
            .border_color(look.border)
            .bg(look.surface)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(look.px(6.))
                    .child(
                        div().truncate().font_weight(FontWeight::SEMIBOLD).child(room.name.clone()),
                    )
                    .child(
                        look.row(4.)
                            .id(SharedString::from(format!("social-room-people-{}", room.id)))
                            .tooltip(look.hint(names.join(", ")))
                            .children(faces)
                            .children((more > 0).then(|| look.note(format!("+{more}")))),
                    ),
            )
            .child(enter)
            .children(close)
    }

    /// Closing it sends everybody away, so it is asked twice.
    fn close_room(
        &self,
        s: &Shell,
        room: &TemporaryRoom,
        look: Look,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = format!("social-close-{}", room.id);
        let sure = self.sure.as_ref() == Some(&id);
        let event = Event::CloseRoom(room.id.clone());
        let button = if sure {
            look.button(id.clone(), "close", look.text(s, "sure"), false)
        } else {
            look.icon_button(id.clone(), "close", look.text(s, "close_room")).relative()
        };
        let since = s.community.temporary.closing_since(&room.id);
        button
            .children(look.working(since, 8., self.still))
            .on_click(cx.listener(move |s, _, _, cx| s.press_risky(&id, &event, cx)))
    }

    fn room_form(&self, s: &Shell, look: Look, cx: &Context<Self>) -> Div {
        let opening = s.community.temporary.opening_since();
        let ready = !self.room.read(cx).content.trim().is_empty();
        let field = look.field("social-room-name", &self.room, cx).on_key_down(cx.listener(
            |s, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "enter" {
                    cx.stop_propagation();
                    s.ask_for_room(cx);
                }
            },
        ));
        let cancel = look
            .button("social-cancel-room", "close", look.text(s, "cancel"), false)
            .on_click(cx.listener(|s, _, _, cx| {
                s.naming_room = false;
                cx.notify();
            }));
        let open = look
            .button("social-open-room", "matrix-speaker", look.text(s, "open_room"), true)
            .when(!ready, |d| d.opacity(0.5))
            .children(look.working(opening, 10., self.still))
            .on_click(cx.listener(|s, _, _, cx| s.ask_for_room(cx)));
        div()
            .flex()
            .flex_col()
            .gap(look.px(9.))
            .p(look.px(12.))
            .rounded(look.px(14.))
            .border_1()
            .border_color(look.border)
            .bg(look.surface)
            .child(field)
            .child(look.note(look.text(s, "room_note")))
            .child(
                look.row(8.)
                    .justify_end()
                    .children(opening.is_none().then_some(cancel))
                    .child(open),
            )
    }

    fn ask_for_room(&mut self, cx: &mut Context<Self>) {
        let name = self.room.read(cx).content.trim().to_owned();
        if !name.is_empty() {
            cx.emit(Event::OpenRoom(name));
        }
    }

    /// The room that was asked for is open.
    pub(crate) fn room_opened(&mut self, cx: &mut Context<Self>) {
        self.naming_room = false;
        self.room.update(cx, |field, cx| field.clear(cx));
        cx.notify();
    }
}
