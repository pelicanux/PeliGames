//! What is being written to someone, with the files that go with it.
use super::*;
use std::path::Path;

/// How many files go at once.
const FILES: usize = 10;

impl Social {
    fn send_chat(&mut self, cx: &mut Context<Self>) {
        let shell = self.shell.upgrade();
        let busy = shell.is_some_and(|shell| {
            shell.read(cx).community.direct.sending_since(&self.chat.user).is_some()
        });
        let text = self.chat.field.read(cx).content.trim().to_owned();
        let text = (!text.is_empty()).then_some(Piece::Text(text));
        let files = self.chat.files.iter().cloned().map(Piece::File);
        let pieces: Vec<_> = text.into_iter().chain(files).collect();
        if !busy && !pieces.is_empty() {
            self.tray = None;
            self.ask_talk(TalkChange::Say(pieces), cx);
            cx.notify();
        }
    }

    /// Takes out what arrived, unless the person already wrote something else.
    pub(in crate::screens::social) fn arrived(
        &mut self,
        user: &str,
        piece: &Piece,
        cx: &mut Context<Self>,
    ) {
        if self.chat.user != user {
            return;
        }
        match piece {
            Piece::Text(text) => self.chat.field.update(cx, |field, cx| {
                if field.content.trim() == text {
                    field.clear(cx);
                }
            }),
            Piece::File(path) => self.chat.files.retain(|file| file != path),
        }
        cx.notify();
    }

    fn pick_chat_files(&mut self, cx: &mut Context<Self>) {
        let Some(shell) = self.shell.upgrade() else { return };
        let text = |key: &str| shell.read(cx).i18n.section("social", key);
        let options = PathPromptOptions {
            file_filter: None,
            files: true,
            directories: false,
            multiple: true,
            accept_label: Some(text("choose_button").into()),
            title: Some(text("choose_files").into()),
        };
        let user = self.chat.user.clone();
        let add = move |s: &mut Self, files, _: &mut Context<Self>| {
            // The conversation may be with someone else by now.
            if s.chat.user == user {
                s.add_chat_files(files);
            }
        };
        self.ask_files(options, add, cx);
    }

    pub(crate) fn add_chat_files(&mut self, files: Vec<PathBuf>) {
        for file in files {
            if self.chat.files.len() < FILES && !self.chat.files.contains(&file) {
                self.chat.files.push(file);
            }
        }
    }

    pub(super) fn chat_writer(
        &self,
        s: &Shell,
        needs: &mut Needs,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let chat = &self.chat;
        let direct = &s.community.direct;
        let since = direct.sending_since(&chat.user);
        let still = s.preferences.reduce_motion;
        let empty = chat.files.is_empty() && chat.field.read(cx).content.trim().is_empty();
        let send = match direct.moving(&chat.user) {
            Some(moving) => look
                .moving_button(
                    "social-chat-cancel",
                    moving,
                    look.text(s, "cancel"),
                    &s.preferences.language,
                    still,
                )
                .on_click(cx.listener(|s, _, _, cx| s.ask_talk(TalkChange::CancelSay, cx))),
            None => look
                .sender("social-chat-send", None, !empty)
                .relative()
                .children(look.working(since, 16., still))
                .on_click(cx.listener(|s, _, _, cx| s.send_chat(cx))),
        };
        let attach = look
            .tool("social-chat-attach", "community-attach", look.text(s, "attach_files"), false)
            .on_click(cx.listener(|s, _, _, cx| s.pick_chat_files(cx)));
        let open = self.tray == Some(Tray::Emojis);
        let emojis = look
            .tool("social-chat-emoji", "matrix-emoji", look.text(s, "emoji"), open)
            .on_click(cx.listener(|s, _, window, cx| s.turn_tray(Tray::Emojis, window, cx)));
        needs.files.extend(chat.files.iter().cloned());
        let files = chat.files.iter().enumerate();
        let files: Vec<_> = files.map(|(i, file)| self.chosen_file(s, i, file, look, cx)).collect();
        let focus = chat.field.focus_handle(cx);
        let accent = look.accent;
        let card = div()
            .id("social-chat-write")
            .debug_selector(|| "social-chat-write".into())
            .rounded(look.px(16.))
            .border_1()
            .border_color(look.border)
            .hover(move |d| d.border_color(accent.opacity(0.45)))
            .drag_over::<ExternalPaths>(move |d, _, _, _| d.border_color(accent))
            .bg(look.surface)
            .cursor_text()
            .on_click(move |_, window, _| window.focus(&focus))
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "enter" {
                    s.send_chat(cx);
                    cx.stop_propagation();
                }
            }))
            .children((!files.is_empty()).then(|| {
                div().flex().flex_col().gap(look.px(6.)).p(look.px(10.)).pb_0().children(files)
            }))
            .child(
                div().px(look.px(14.)).pt(look.px(10.)).pb(look.px(4.)).child(chat.field.clone()),
            )
            .child(
                look.row(2.)
                    .p(look.px(6.))
                    .child(attach)
                    .child(emojis)
                    .child(div().flex_1())
                    .child(send),
            );
        div()
            .flex_shrink_0()
            .p(look.px(12.))
            .border_t_1()
            .border_color(look.border)
            .children(self.tray(s, None, look, cx).map(|tray| tray.border_0().pt_0()))
            .child(card)
    }

    fn chosen_file(
        &self,
        s: &Shell,
        index: usize,
        file: &Path,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let side = look.px(34.);
        let small = match s.community.gallery.thumbnail(file) {
            Some(picture) => img(picture)
                .size(side)
                .rounded(look.px(7.))
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => icon_colored(compose::icon_of(file), look.accent)
                .size(look.px(20.))
                .into_any_element(),
        };
        let remove = look
            .icon_button(format!("social-chat-remove-{index}"), "close", look.text(s, "remove"))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.chat.files.remove(index);
                cx.notify();
            }));
        look.row(10.)
            .px(look.px(6.))
            .py(look.px(4.))
            .rounded(look.px(10.))
            .bg(look.accent.opacity(0.1))
            .child(
                div()
                    .size(side)
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(small),
            )
            .child(div().flex_1().min_w_0().truncate().child(name))
            // It stays while it goes, to be sent again when it does not arrive.
            .when(s.community.direct.sending_since(&self.chat.user).is_none(), |d| d.child(remove))
    }
}
