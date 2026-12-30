//! A new post: the picture comes from the file manager, and then the caption and the game.
use super::*;
use peligames_desktop::chosen_image;
use std::path::PathBuf;

/// How many games are offered.
const GAMES: usize = 6;

pub(super) struct Draft {
    picture: PathBuf,
    pub game: Option<String>,
}

impl Social {
    /// Asks for the picture in the file manager.
    pub(super) fn pick(&mut self, cx: &mut Context<Self>) {
        let Some(shell) = self.shell.upgrade().filter(|_| self.picking.is_none()) else {
            return;
        };
        let text = |key: &str| shell.read(cx).i18n.section("social", key);
        let patterns = chosen_image::PATTERNS.map(str::to_owned).to_vec();
        let options = PathPromptOptions {
            file_filter: Some((text("pictures").into(), patterns)),
            files: true,
            directories: false,
            multiple: false,
            accept_label: Some(text("choose_button").into()),
            title: Some(text("choose").into()),
        };
        let picker = cx.prompt_for_paths(options);
        self.picking = Some(cx.spawn(async move |this, cx| {
            let picked = picker.await;
            let _ = this.update(cx, |s, cx| {
                s.picking = None;
                match picked {
                    Ok(Ok(Some(paths))) => {
                        if let Some(picture) = paths.into_iter().next() {
                            s.compose(picture, cx);
                        }
                    }
                    Ok(Err(error)) => {
                        let _ = s.shell.update(cx, |shell, cx| {
                            shell.push_notice("error", None, error.to_string(), None, cx);
                        });
                    }
                    _ => {}
                }
            });
        }));
    }

    pub(super) fn compose(&mut self, picture: PathBuf, cx: &mut Context<Self>) {
        self.caption.update(cx, |field, cx| field.clear(cx));
        self.show(View::Compose(Draft { picture, game: None }), cx);
    }

    fn publish(&mut self, cx: &mut Context<Self>) {
        if let View::Compose(draft) = &self.view {
            cx.emit(Event::Change(GalleryChange::Post {
                picture: draft.picture.clone(),
                caption: self.caption.read(cx).content.trim().to_owned(),
                game: draft.game.clone(),
            }));
        }
    }

    pub(super) fn composer(
        &self,
        s: &Shell,
        draft: &Draft,
        needs: &mut Needs,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        needs.files.push(draft.picture.clone());
        let still = s.preferences.reduce_motion;
        let working = s.community.gallery.working(&Work::Post);
        let picture = s.community.gallery.thumbnail(&draft.picture);
        let mut games = s.games_of_picture(&draft.picture);
        games.truncate(GAMES);
        let games = games.into_iter().enumerate().map(|(index, game)| {
            let chosen = draft.game.as_ref() == Some(&game);
            let label = game.clone();
            let id = SharedString::from(format!("social-game-{index}"));
            let selector = id.to_string();
            div()
                .id(id)
                .debug_selector(move || selector)
                .max_w_full()
                .px(look.px(11.))
                .py(look.px(5.))
                .rounded_full()
                .border_1()
                .border_color(if chosen { look.accent } else { look.border })
                .bg(if chosen { look.accent.opacity(0.2) } else { look.surface })
                .cursor_pointer()
                .hover(move |d| d.border_color(look.accent))
                .child(div().truncate().child(label))
                .on_click(cx.listener(move |s, _, _, cx| {
                    if let View::Compose(draft) = &mut s.view {
                        draft.game = (!chosen).then(|| game.clone());
                    }
                    cx.notify();
                }))
        });
        div()
            .flex()
            .flex_col()
            .gap(look.px(14.))
            .child(
                div()
                    .h(look.px((WIDTH - 30.) * 9. / 16.))
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(look.px(14.))
                    .overflow_hidden()
                    .bg(palette(cx).card2)
                    .map(|d| match picture {
                        Some(picture) => {
                            d.child(img(picture).size_full().object_fit(ObjectFit::Contain))
                        }
                        None => d.child(loading_ring(cx, look.px(28.), still)),
                    }),
            )
            .child(look.field("social-caption", &self.caption, cx))
            .child(look.note(look.shared(s, "which_game")))
            .child(div().flex().flex_wrap().gap(look.px(7.)).children(games))
            .child(look.note(look.shared(s, "publish_notice")))
            .child(
                look.row(9.)
                    .justify_end()
                    .child(
                        look.button("social-cancel", "close", look.text(s, "cancel"), false)
                            .on_click(cx.listener(|s, _, _, cx| s.show(View::Posts, cx))),
                    )
                    .child(
                        look.button("social-publish", "check", look.shared(s, "publish"), true)
                            .children(look.working(working, 10., still))
                            .on_click(cx.listener(|s, _, _, cx| s.publish(cx))),
                    ),
            )
    }
}
