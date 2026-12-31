//! A new post: what the person wants to say and, when wanted, a picture, a GIF or a video that
//! comes from the file manager, and the game.
use super::*;
use crate::screens::community::album::add_files;
use peligames_desktop::matrix::{
    attachment::{extensions, kind_of},
    chat::{MediaKind, POST_PICTURES},
};
use std::path::{Path, PathBuf};

/// With fewer letters left than this, the person is told how many.
const FEW: usize = 200;
/// What is besides the text. It waits here while the person looks at something else.
#[derive(Default)]
pub(super) struct Draft {
    /// One video or some pictures.
    pub files: Vec<PathBuf>,
    pub game: Option<String>,
}

/// The button that adds each kind of file: its name, its drawing and the title of the dialog.
const KINDS: [(MediaKind, &str, &str, &str); 3] = [
    (MediaKind::Picture, "picture", "interface-image", "choose_picture"),
    (MediaKind::Gif, "gif", "community-gif", "choose_gif"),
    (MediaKind::Video, "video", "community-video", "choose_video"),
];

/// The drawing of what `file` is.
pub(super) fn icon_of(file: &Path) -> &'static str {
    let kind = KINDS.iter().find(|(kind, ..)| kind_of(file) == Some(*kind));
    kind.map_or("menu-document", |(_, _, icon, _)| icon)
}

impl Social {
    /// Asks for a file of this `kind` in the file manager.
    fn pick(&mut self, kind: MediaKind, name: &str, title: &str, cx: &mut Context<Self>) {
        let Some(shell) = self.shell.upgrade() else {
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
            multiple: kind != MediaKind::Video,
            accept_label: Some(text("choose_button").into()),
            title: Some(text(title).into()),
        };
        self.ask_files(options, Self::attach, cx);
    }

    /// Asks for files in the file manager, for `add` to receive them.
    pub(super) fn ask_files(
        &mut self,
        options: PathPromptOptions,
        add: impl FnOnce(&mut Self, Vec<PathBuf>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.picking.is_some() {
            return;
        }
        let picker = cx.prompt_for_paths(options);
        self.picking = Some(cx.spawn(async move |this, cx| {
            let picked = picker.await;
            let _ = this.update(cx, |s, cx| {
                s.picking = None;
                match picked {
                    Ok(Ok(Some(paths))) => add(s, paths, cx),
                    Ok(Err(error)) => {
                        let _ = s.shell.update(cx, |shell, cx| {
                            shell.push_notice("error", None, error.to_string(), None, cx);
                        });
                    }
                    _ => {}
                }
                cx.notify();
            });
        }));
    }

    pub(super) fn attach(&mut self, files: Vec<PathBuf>, cx: &mut Context<Self>) {
        if !add_files(&mut self.draft.files, files) {
            let _ = self.shell.update(cx, |shell, cx| {
                let most = shell.i18n.section("social", "most_pictures");
                let most = most.replace("{n}", &POST_PICTURES.to_string());
                shell.push_notice("info", None, most, None, cx);
            });
        }
        cx.notify();
    }

    /// Opens the new post as it was left, over the posts that are being seen.
    fn compose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let place = self.scroll.scroll.offset();
        self.show(View::Compose, cx);
        self.left_at = place;
        window.focus(&self.text.focus_handle(cx));
    }

    /// Where a new post is written, before the posts.
    pub(super) fn first_composer(
        &self,
        s: &Shell,
        needs: &mut Needs,
        bar: Option<AnyElement>,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let high = self.composer_high.clone();
        let measure = canvas(move |bounds, _, _| high.set(bounds.size.height), |_, _, _, _| {});
        div()
            .relative()
            .debug_selector(|| "social-first-composer".into())
            .child(self.composer(s, needs, bar, look, cx))
            .child(measure.absolute().inset_0())
    }

    /// The button of the top that writes a post, which comes as the composer goes out of sight.
    pub(super) fn post_button(
        &self,
        s: &Shell,
        look: Look,
        cx: &Context<Self>,
    ) -> Option<Stateful<Div>> {
        let high = self.composer_high.get();
        if high <= px(0.) || s.gallery() != Gallery::Open {
            return None;
        }
        let gone = (-self.scroll.scroll.offset().y - look.px(PADDING)) / high;
        let seen = ((gone - 0.6) / 0.4).clamp(0., 1.);
        (seen > 0.).then(|| {
            look.pill("social-post", Some(look.text(s, "post")), "community-post", true)
                .flex_row_reverse()
                .shadow(vec![BoxShadow {
                    color: black().opacity(0.45),
                    offset: point(px(0.), look.px(2.)),
                    blur_radius: look.px(8.),
                    spread_radius: px(0.),
                }])
                .opacity(seen)
                .on_click(cx.listener(|s, _, window, cx| s.compose(window, cx)))
        })
    }

    pub(super) fn forget_draft(&mut self, cx: &mut Context<Self>) {
        self.draft = Draft::default();
        self.text.update(cx, |field, cx| field.clear(cx));
    }

    fn publish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text.read(cx).content.trim().to_owned();
        let Draft { files, game } = &self.draft;
        if text.is_empty() && files.is_empty() {
            window.focus(&self.text.focus_handle(cx));
            return;
        }
        let post = GalleryChange::Post { text, files: files.clone(), game: game.clone() };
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
        let empty = self.draft.files.is_empty() && written.trim().is_empty();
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
        let files = &self.draft.files;
        let discard = look
            .icon_button("social-cancel", "library-trash", look.text(s, "discard"))
            .on_click(cx.listener(|s, _, _, cx| {
                s.forget_draft(cx);
                s.tray = None;
                if matches!(s.view, View::Compose) {
                    s.leave_view(cx);
                }
                cx.notify();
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
            .drag_over::<ExternalPaths>(move |d, _, _, _| d.border_color(accent))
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
                            .children(
                                (!files.is_empty())
                                    .then(|| self.attached(s, files, needs, look, cx)),
                            )
                            .children(self.tagged(s, look, cx)),
                    ),
            )
            .child(line)
            // An open post has the tray for its comments.
            .children(self.opened.is_none().then(|| self.tray(s, bar, look, cx)).flatten());
        div()
            .flex()
            .flex_col()
            .gap(look.px(10.))
            .child(card)
            .when(!empty, |d| d.child(look.note(look.shared(s, "publish_notice")).px(look.px(4.))))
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
                .sender("social-publish", Some(look.shared(s, "publish")), !empty)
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
            look.tool(
                id,
                icon,
                look.text(s, name),
                self.opened.is_none() && self.tray == Some(tray),
            )
            .on_click(cx.listener(move |s, _, window, cx| s.turn_tray(tray, window, cx)))
        });
        files.into_iter().chain(trays).collect()
    }

    /// The chosen files, which can be taken out: one in all of the width, or some side by side.
    fn attached(
        &self,
        s: &Shell,
        files: &[PathBuf],
        needs: &mut Needs,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        needs.files.extend(files.iter().cloned());
        let whole = look.wide.min(WIDEST) - 78.;
        let gap = 8.;
        let (width, height) = if files.len() == 1 {
            (whole, whole * 9. / 16.)
        } else {
            // Rounded down, for the three of them to be in one line.
            let side = ((whole - 2. * gap) / 3.).floor() - 1.;
            (side, side)
        };
        let files = files.iter().enumerate().map(|(index, file)| {
            let remove = look
                .over_picture(
                    format!("social-remove-file-{index}"),
                    "close",
                    look.text(s, "remove"),
                    30.,
                )
                .absolute()
                .top(look.px(7.))
                .right(look.px(7.))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.draft.files.remove(index);
                    cx.notify();
                }));
            div()
                .relative()
                .w(look.px(width))
                .h(look.px(height))
                .flex()
                .items_center()
                .justify_center()
                .rounded(look.px(14.))
                .clip_corners()
                .bg(palette(cx).card2)
                .child(self.small_copy(s, file, look, cx))
                .child(remove)
        });
        div().flex().flex_wrap().gap(look.px(gap)).children(files)
    }

    /// `file` as it is seen here or, when it cannot be, its name.
    fn small_copy(&self, s: &Shell, file: &Path, look: Look, cx: &App) -> AnyElement {
        let gallery = &s.community.gallery;
        match gallery.thumbnail(file) {
            Some(picture) => {
                img(picture).size_full().object_fit(ObjectFit::Cover).into_any_element()
            }
            None if gallery.has_no_thumbnail(file) => {
                let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
                div()
                    .w_full()
                    .px(look.px(12.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(look.px(8.))
                    .child(icon_colored(icon_of(file), look.muted).size(look.px(36.)))
                    .child(look.note(name).max_w_full().truncate())
                    .into_any_element()
            }
            None => pelican_loading(cx, look.px(48.), s.preferences.reduce_motion),
        }
    }
}
