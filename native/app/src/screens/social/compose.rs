//! A new post: what the person wants to say and, when wanted, a picture, a GIF or a video that
//! comes from the file manager, and the game.
use super::*;
use peligames_desktop::matrix::{
    attachment::{extensions, kind_of},
    chat::MediaKind,
};
use std::path::PathBuf;

/// With fewer letters left than this, the person is told how many.
const FEW: usize = 200;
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
        bar: Option<AnyElement>,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let written = self.text.read(cx).content.clone();
        let empty = self.draft.file.is_none() && written.trim().is_empty();
        let (focus, accent) = (self.text.focus_handle(cx), look.accent);
        let me = s.community.session.user_id.clone().unwrap_or_default();
        needs.people.push(me.clone());
        let field = div()
            .id("social-text")
            .debug_selector(|| "social-text".into())
            .w_full()
            .pt(look.px(8.))
            .cursor_text()
            .on_click(move |_, window, _| window.focus(&focus))
            .child(self.text.clone());
        let left = POST_LETTERS.saturating_sub(written.chars().count());
        let left = (left < FEW).then(|| look.note(left.to_string()).flex_shrink_0());
        let file = self.draft.file.as_ref();
        let discard = look
            .icon_button("social-cancel", "library-trash", look.text(s, "discard"))
            .on_click(cx.listener(|s, _, _, cx| {
                s.forget_draft(cx);
                s.show(View::Posts, cx);
            }));
        let line = look
            .row(2.)
            .p(look.px(8.))
            .border_t_1()
            .border_color(look.border)
            .children(self.tools(s, look, cx))
            .child(div().flex_1())
            .children(left)
            .when(!empty, |d| d.child(discard))
            .child(div().w(look.px(6.)))
            .child(self.publisher(s, empty, look, cx));
        let card = div()
            .rounded(look.px(16.))
            .border_1()
            .border_color(look.border)
            .hover(move |d| d.border_color(accent.opacity(0.45)))
            .bg(look.surface)
            .child(
                div()
                    .flex()
                    .gap(look.px(12.))
                    .p(look.px(14.))
                    .child(div().flex_shrink_0().child(look.avatar(s, &me, 38.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(look.px(12.))
                            .child(field)
                            .children(file.map(|file| self.attached(s, file, needs, look, cx)))
                            .children(self.tagged(s, look, cx)),
                    ),
            )
            .child(line)
            .children(self.tray(s, bar, look, cx));
        div()
            .flex()
            .flex_col()
            .gap(look.px(10.))
            .child(card)
            .child(look.note(look.shared(s, "publish_notice")).px(look.px(4.)))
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

    /// What can be added to the text, one drawing for each.
    fn tools(&self, s: &Shell, look: Look, cx: &Context<Self>) -> Vec<Stateful<Div>> {
        let files = KINDS.map(|(kind, name, icon, title)| {
            look.tool(format!("social-add-{name}"), icon, look.text(s, name), false)
                .on_click(cx.listener(move |s, _, _, cx| s.pick(kind, name, title, cx)))
        });
        let trays = [
            (Tray::Emojis, "social-emoji", "matrix-emoji", "emoji"),
            (Tray::Games, "social-tag-game", "menu-gamepad", "tag_game"),
        ];
        let trays = trays.map(|(tray, id, icon, name)| {
            look.tool(id, icon, look.text(s, name), self.tray == Some(tray))
                .on_click(cx.listener(move |s, _, window, cx| s.turn_tray(tray, window, cx)))
        });
        files.into_iter().chain(trays).collect()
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
            .h(look.px((look.wide - 78.) * 9. / 16.))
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
}
