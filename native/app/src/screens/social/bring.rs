//! Files that arrive in the panel without the file manager: pasted or dropped over it.
use super::*;
use crate::widgets::input::Pasted;
use peligames_desktop::matrix::attachment::kind_of;

impl Social {
    /// What is pasted in the fields of a post and of a conversation may be files.
    pub(super) fn receive_pasted(&self, cx: &mut Context<Self>) {
        for field in [&self.text, &self.chat.field] {
            field.update(cx, |field, _| field.takes_files = true);
            cx.subscribe(field, |s, _, pasted: &Pasted, cx| match pasted {
                Pasted::Files(files) => s.bring(files.clone(), cx),
                Pasted::Picture(picture) => s.bring_picture(picture.clone(), cx),
            })
            .detach();
        }
    }

    /// Puts `files` where the person is writing. From the posts, they begin a new one.
    pub(super) fn bring(&mut self, mut files: Vec<PathBuf>, cx: &mut Context<Self>) {
        files.retain(|file| file.is_file());
        if files.is_empty() {
            return;
        }
        match self.view {
            View::Chat(_) => self.add_chat_files(files),
            View::Posts | View::Compose if self.opened.is_none() => {
                let all = files.len();
                files.retain(|file| kind_of(file).is_some());
                if files.len() < all {
                    self.tell("only_media", cx);
                }
                if !files.is_empty() {
                    if matches!(self.view, View::Posts) {
                        // Where they are seen.
                        self.scroll.scroll.set_offset(Point::default());
                    }
                    self.attach(files, cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }

    fn bring_picture(&mut self, picture: Arc<Image>, cx: &mut Context<Self>) {
        let extension = match picture.format {
            ImageFormat::Png => "png",
            ImageFormat::Jpeg => "jpg",
            ImageFormat::Webp => "webp",
            ImageFormat::Gif => "gif",
            _ => return self.tell("only_media", cx),
        };
        let Some(shell) = self.shell.upgrade() else {
            return;
        };
        let service = shell.read(cx).services.clone();
        let user = self.chat.user.clone();
        cx.spawn(async move |this, cx| {
            let kept = cx
                .background_executor()
                .spawn(async move { service.keep_pasted_picture(&picture.bytes, extension) })
                .await;
            let _ = this.update(cx, |s, cx| match kept {
                // The conversation may be with someone else by now.
                Ok(_) if matches!(s.view, View::Chat(_)) && s.chat.user != user => {}
                Ok(file) => s.bring(vec![file], cx),
                Err(error) => {
                    let _ = s.shell.update(cx, |shell, cx| {
                        shell.push_notice("error", None, error, None, cx);
                    });
                }
            });
        })
        .detach();
    }

    fn tell(&self, key: &str, cx: &mut Context<Self>) {
        let _ = self.shell.update(cx, |shell, cx| {
            let text = shell.i18n.section("social", key);
            shell.push_notice("info", None, text, None, cx);
        });
    }
}
