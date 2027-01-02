//! The files that go with what is written in a room: chosen, pasted or dropped over the chat.
use crate::{
    screens::{
        community::{CommunityState, moving::Moving},
        social::Look,
    },
    state::Shell,
    widgets::input::{Pasted, picture_extension},
};
use gpui::{prelude::*, *};
use std::{path::PathBuf, sync::Arc};

/// How many files go at once.
const FILES: usize = 10;

/// What is pasted in the field of the chat may be files.
pub(crate) fn receive_pasted(community: &CommunityState, cx: &mut Context<Shell>) {
    let field = &community.chat.composer;
    field.update(cx, |field, _| field.takes_files = true);
    cx.subscribe(field, |s, _, pasted: &Pasted, cx| match pasted {
        Pasted::Files(files) => s.add_matrix_files(files.clone(), cx),
        Pasted::Picture(picture) => s.add_matrix_picture(picture.clone(), cx),
    })
    .detach();
}

impl Shell {
    pub(super) fn add_matrix_files(&mut self, files: Vec<PathBuf>, cx: &mut Context<Self>) {
        let chosen = &mut self.community.chat.files;
        for file in files.into_iter().filter(|file| file.is_file()) {
            if chosen.len() < FILES && !chosen.contains(&file) {
                chosen.push(file);
            }
        }
        let chosen = chosen.clone();
        self.add_thumbnails(chosen, cx);
        cx.notify();
    }

    fn add_matrix_picture(&mut self, picture: Arc<Image>, cx: &mut Context<Self>) {
        let Some(extension) = picture_extension(picture.format) else {
            let message = self.i18n.section("social", "only_media");
            return self.push_notice("info", None, message, None, cx);
        };
        let host = self.services.clone();
        let room = self.community.channels.selected_room.clone();
        cx.spawn(async move |this, cx| {
            let keeping = async move { host.keep_pasted_picture(&picture.bytes, extension) };
            let kept = cx.background_executor().spawn(keeping).await;
            let _ = this.update(cx, |s, cx| match kept {
                // Another room may be open by now.
                Ok(file) if s.community.channels.selected_room == room => {
                    s.add_matrix_files(vec![file], cx)
                }
                Ok(_) => {}
                Err(error) => s.push_notice("error", None, error, None, cx),
            });
        })
        .detach();
    }

    pub(super) fn pick_matrix_files(&mut self, cx: &mut Context<Self>) {
        let text = |key| Some(self.i18n.section("social", key).into());
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            file_filter: None,
            files: true,
            directories: false,
            multiple: true,
            accept_label: text("choose_button"),
            title: text("choose_files"),
        });
        let room = self.community.channels.selected_room.clone();
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(files))) = chosen.await {
                let _ = this.update(cx, |s, cx| {
                    if s.community.channels.selected_room == room {
                        s.add_matrix_files(files, cx);
                    }
                });
            }
        })
        .detach();
    }

    /// Sends the files to `room`, one message for each. What does not arrive stays to be sent
    /// again.
    pub(super) fn send_matrix_files(&mut self, room: String, cx: &mut Context<Self>) {
        let chat = &mut self.community.chat;
        if chat.busy || chat.files.is_empty() || self.community.channels.selected_room != room {
            return;
        }
        let files = chat.files.clone();
        if cfg!(test) {
            chat.files.clear();
            cx.notify();
            return;
        }
        let phase = self.i18n.section("social", "sending");
        let moving = Moving::begin(phase, |community| community.chat.moving.as_mut(), cx);
        let transfer = moving.transfer();
        let host = self.services.clone();
        let chat = &mut self.community.chat;
        (chat.busy, chat.moving, chat.scroll_to_bottom) = (true, Some(moving), true);
        chat.send_task = Some(cx.spawn(async move |this, cx| {
            let mut failed = None;
            for file in files {
                let (host, transfer) = (host.clone(), transfer.clone());
                let (room, path) = (room.clone(), file.clone());
                let sending = async move { host.matrix_say_file(&room, &path, transfer) };
                if let Err(error) = cx.background_executor().spawn(sending).await {
                    failed = Some(error);
                    break;
                }
                let _ = this.update(cx, |s, cx| {
                    s.community.chat.files.retain(|one| *one != file);
                    cx.notify();
                });
            }
            let _ = this.update(cx, |s, cx| {
                s.stop_matrix_files(cx);
                if let Some(error) = failed {
                    s.push_notice("error", None, error, None, cx);
                }
            });
        }));
        cx.notify();
    }

    fn stop_matrix_files(&mut self, cx: &mut Context<Self>) {
        let chat = &mut self.community.chat;
        (chat.busy, chat.moving, chat.send_task) = (false, None, None);
        cx.notify();
    }

    /// What goes with the next message, over the field.
    pub(super) fn matrix_files(&self, cx: &mut Context<Self>) -> Option<Div> {
        let chat = &self.community.chat;
        if chat.files.is_empty() && chat.moving.is_none() {
            return None;
        }
        let look = Look::over_chat(self.preferences.scale, cx);
        let text = |key| self.i18n.section("social", key);
        let files = chat.files.iter().enumerate().map(|(index, file)| {
            let remove = look
                .icon_button(format!("matrix-file-remove-{index}"), "close", text("remove"))
                .on_click(cx.listener(move |s, _, window, cx| {
                    s.community.chat.files.remove(index);
                    // Enter sends the others, and does not remove the next one.
                    s.community.chat.composer.focus_handle(cx).focus(window);
                    cx.notify();
                }));
            let file = look.file_row(self, file).w(look.px(240.));
            // It stays while it goes, to be sent again when it does not arrive.
            file.when(chat.moving.is_none(), |d| d.child(remove))
        });
        let moving = chat.moving.as_ref().map(|moving| {
            let language = &self.preferences.language;
            let still = self.preferences.reduce_motion;
            look.moving_button("matrix-files-cancel", moving, text("cancel"), language, still)
                .on_click(cx.listener(|s, _, _, cx| s.stop_matrix_files(cx)))
        });
        let list = div().debug_selector(|| "matrix-files".into()).flex().flex_wrap().items_center();
        Some(list.gap(look.px(6.)).text_size(look.px(13.)).children(files).children(moving))
    }
}
