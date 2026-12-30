//! A new post: what the person wants to say and, when wanted, a picture, a GIF or a video that
//! comes from the file manager, and the game.
use super::*;
use peligames_desktop::matrix::{
    attachment::{extensions, kind_of},
    chat::MediaKind,
};
use std::path::PathBuf;

/// How many games are offered.
const GAMES: usize = 6;

/// What is besides the text. It waits here while the person looks at something else.
#[derive(Default)]
pub(super) struct Draft {
    pub file: Option<PathBuf>,
    pub game: Option<String>,
}

/// The button that adds each kind of file: its name, its drawing and the title of the dialog.
const KINDS: [(MediaKind, &str, &str, &str); 3] = [
    (MediaKind::Picture, "picture", "interface-image", "choose_picture"),
    (MediaKind::Gif, "gif", "community-gif", "choose_gif"),
    (MediaKind::Video, "video", "community-video", "choose_video"),
];

impl Social {
    /// Asks for a file of this `kind` in the file manager.
    fn pick(&mut self, kind: MediaKind, name: &str, title: &str, cx: &mut Context<Self>) {
        let Some(shell) = self.shell.upgrade().filter(|_| self.picking.is_none()) else {
            return;
        };
        let text = |key: &str| shell.read(cx).i18n.section("social", key);
        let patterns = extensions(kind)
            .iter()
            .flat_map(|name| [format!("*.{name}"), format!("*.{}", name.to_uppercase())]);
        let options = PathPromptOptions {
            file_filter: Some((text(name).into(), patterns.collect())),
            files: true,
            directories: false,
            multiple: false,
            accept_label: Some(text("choose_button").into()),
            title: Some(text(title).into()),
        };
        let picker = cx.prompt_for_paths(options);
        self.picking = Some(cx.spawn(async move |this, cx| {
            let picked = picker.await;
            let _ = this.update(cx, |s, cx| {
                s.picking = None;
                match picked {
                    Ok(Ok(Some(paths))) => s.attach(paths.into_iter().next(), cx),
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

    pub(super) fn attach(&mut self, file: Option<PathBuf>, cx: &mut Context<Self>) {
        self.draft.file = file;
        cx.notify();
    }

    /// Opens the new post as it was left.
    pub(super) fn compose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show(View::Compose, cx);
        window.focus(&self.text.focus_handle(cx));
    }

    pub(super) fn forget_draft(&mut self, cx: &mut Context<Self>) {
        self.draft = Draft::default();
        self.text.update(cx, |field, cx| field.clear(cx));
    }

    fn publish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text.read(cx).content.trim().to_owned();
        let Draft { file, game } = &self.draft;
        if text.is_empty() && file.is_none() {
            window.focus(&self.text.focus_handle(cx));
            return;
        }
        let post = GalleryChange::Post { text, file: file.clone(), game: game.clone() };
        cx.emit(Event::Change(post));
    }

    pub(super) fn composer(
        &self,
        s: &Shell,
        needs: &mut Needs,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let empty = self.draft.file.is_none() && self.text.read(cx).content.trim().is_empty();
        let focus = self.text.focus_handle(cx);
        let accent = look.accent;
        let field = div()
            .id("social-text")
            .debug_selector(|| "social-text".into())
            .w_full()
            .p(look.px(14.))
            .rounded(look.px(14.))
            .border_1()
            .border_color(look.border)
            .hover(move |d| d.border_color(accent.opacity(0.6)))
            .bg(look.surface)
            .cursor_text()
            .on_click(move |_, window, _| window.focus(&focus))
            .child(self.text.clone());
        let notice = if empty { "empty_post" } else { "publish_notice" };
        div()
            .flex()
            .flex_col()
            .gap(look.px(14.))
            .child(field)
            .child(match &self.draft.file {
                Some(file) => self.attached(s, file, needs, look, cx),
                None => self.adders(s, look, cx),
            })
            .child(look.note(look.shared(s, "which_game")))
            .child(self.games(s, look, cx))
            .child(look.note(look.shared(s, notice)))
            .child(
                look.row(9.)
                    .justify_end()
                    .child(
                        look.button("social-cancel", "close", look.text(s, "discard"), false)
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.forget_draft(cx);
                                s.show(View::Posts, cx);
                            })),
                    )
                    .child(self.publisher(s, empty, look, cx)),
            )
    }

    /// The button that posts. While the post goes, it says how much already went and cancels.
    fn publisher(&self, s: &Shell, empty: bool, look: Look, cx: &Context<Self>) -> Stateful<Div> {
        match &s.community.gallery.posting {
            Some(posting) => look
                .moving_button(
                    "social-cancel-post",
                    posting,
                    look.text(s, "cancel"),
                    &s.preferences.language,
                    s.preferences.reduce_motion,
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::CancelPost))),
            None => look
                .button("social-publish", "check", look.shared(s, "publish"), true)
                .when(empty, |d| d.opacity(0.5))
                .on_click(cx.listener(|s, _, window, cx| s.publish(window, cx))),
        }
    }

    fn adders(&self, s: &Shell, look: Look, cx: &Context<Self>) -> Div {
        look.row(9.).children(KINDS.map(|(kind, name, icon, title)| {
            look.button(format!("social-add-{name}"), icon, look.text(s, name), false)
                .flex_1()
                .justify_center()
                .on_click(cx.listener(move |s, _, _, cx| s.pick(kind, name, title, cx)))
        }))
    }

    /// The chosen file, which can be taken out.
    fn attached(
        &self,
        s: &Shell,
        file: &PathBuf,
        needs: &mut Needs,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        needs.files.push(file.clone());
        let gallery = &s.community.gallery;
        let kind = KINDS.iter().find(|(kind, ..)| kind_of(file) == Some(*kind));
        let icon = kind.map_or("interface-image", |(_, _, icon, _)| icon);
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        div()
            .relative()
            .h(look.px(look.wide * 9. / 16.))
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .rounded(look.px(14.))
            .clip_corners()
            .bg(palette(cx).card2)
            .child(match gallery.thumbnail(file) {
                Some(picture) => {
                    img(picture).size_full().object_fit(ObjectFit::Contain).into_any_element()
                }
                None if gallery.has_no_thumbnail(file) => {
                    icon_colored(icon, look.muted).size(look.px(44.)).into_any_element()
                }
                None => loading_ring(cx, look.px(28.), s.preferences.reduce_motion),
            })
            .child(
                look.row(8.)
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .p(look.px(8.))
                    .bg(black().opacity(0.62))
                    .text_color(white())
                    .child(icon_colored(icon, white()).size(look.px(16.)))
                    .child(div().flex_1().min_w_0().truncate().child(name))
                    .child(
                        look.button("social-remove-file", "close", look.text(s, "remove"), false)
                            .text_color(rgb(palette(cx).text))
                            .on_click(cx.listener(|s, _, _, cx| s.attach(None, cx))),
                    ),
            )
    }

    fn games(&self, s: &Shell, look: Look, cx: &Context<Self>) -> Div {
        let mut games = s.games_of_post(self.draft.file.as_deref());
        games.truncate(GAMES);
        let games = games.into_iter().enumerate().map(|(index, game)| {
            let chosen = self.draft.game.as_ref() == Some(&game);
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
                    s.draft.game = (!chosen).then(|| game.clone());
                    cx.notify();
                }))
        });
        div().flex().flex_wrap().gap(look.px(7.)).children(games)
    }
}
