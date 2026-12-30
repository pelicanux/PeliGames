//! What opens under the text that is being written: the emojis, or the games of the person, for
//! one of them to be tagged.
use super::*;
use crate::screens::library::artwork::cached_game_cover;
use std::path::PathBuf;

const ROW: f32 = 48.;
/// How many games are seen without scrolling.
const ROWS: f32 = 5.;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tray {
    Emojis,
    Games,
}

pub(super) fn emojis(cx: &mut Context<Social>) -> Entity<EmojiPicker> {
    let social = cx.weak_entity();
    cx.new(|_| {
        EmojiPicker::new(move |emoji, window, cx| {
            let Some(social) = social.upgrade() else { return };
            let field = social.read(cx).written().clone();
            field.update(cx, |field, cx| field.insert(emoji, window, cx));
        })
    })
}

impl Social {
    /// The field that is open, which the emojis go to: of a comment, of a message or of a post.
    fn written(&self) -> &Entity<TextInput> {
        match (&self.opened, &self.editing) {
            (None, _) if matches!(self.view, View::Chat(_)) => &self.chat.field,
            (None, _) => &self.text,
            (Some(_), None) => &self.comment,
            (Some(_), Some(_)) => &self.edit,
        }
    }

    pub(super) fn turn_tray(&mut self, tray: Tray, window: &mut Window, cx: &mut Context<Self>) {
        self.tray = (self.tray != Some(tray)).then_some(tray);
        if self.tray == Some(Tray::Games) {
            self.game.update(cx, |field, cx| field.clear(cx));
            self.games.scroll.set_offset(Point::default());
            window.focus(&self.game.focus_handle(cx));
        } else {
            window.focus(&self.written().focus_handle(cx));
        }
        cx.notify();
    }

    pub(super) fn tray(
        &self,
        s: &Shell,
        bar: Option<AnyElement>,
        look: Look,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let content = match self.tray? {
            Tray::Emojis => div().child(self.emojis.clone()),
            Tray::Games => self.finder(s, bar, look, cx),
        };
        Some(content.p(look.px(12.)).border_t_1().border_color(look.border))
    }

    /// The games with what was written in their names.
    fn found(&self, s: &Shell, cx: &App) -> Vec<String> {
        let words = self.game.read(cx).content.trim().to_lowercase();
        let mut games = s.games_of_post(self.draft.files.first().map(PathBuf::as_path));
        games.retain(|name| name.to_lowercase().contains(&words));
        games
    }

    fn tag(&mut self, game: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.draft.game = game;
        self.tray = None;
        window.focus(&self.text.focus_handle(cx));
        cx.notify();
    }

    fn finder(&self, s: &Shell, bar: Option<AnyElement>, look: Look, cx: &Context<Self>) -> Div {
        let games = self.found(s, cx);
        let first = games.first().cloned();
        let search = look
            .field("social-search-game", &self.game, cx)
            .on_key_down(cx.listener(move |s, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "enter"
                    && let Some(game) = first.clone()
                {
                    s.tag(Some(game), window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(icon_colored("search", look.muted).size(look.px(15.)));
        let nothing = games
            .is_empty()
            .then(|| look.note(look.text(s, "no_game_found")).py(look.px(18.)).text_center());
        let accent = look.accent;
        let rows = games.into_iter().enumerate().map(|(index, game)| {
            let chosen = self.draft.game.as_ref() == Some(&game);
            let id = SharedString::from(format!("social-game-{index}"));
            let selector = id.to_string();
            look.row(11.)
                .id(id)
                .debug_selector(move || selector)
                .h(look.px(ROW))
                .px(look.px(8.))
                .rounded(look.px(10.))
                .cursor_pointer()
                .hover(move |d| d.bg(accent.opacity(0.16)))
                .child(cover(s, &game, 28., look, cx))
                .child(div().flex_1().min_w_0().truncate().child(game.clone()))
                .when(chosen, |d| d.child(icon_colored("check", accent).size(look.px(16.))))
                .on_click(cx.listener(move |s, _, window, cx| {
                    s.tag((!chosen).then(|| game.clone()), window, cx);
                }))
        });
        div()
            .flex()
            .flex_col()
            .gap(look.px(8.))
            .child(search)
            .child(
                div()
                    .relative()
                    .map(|d| Self::moves_thumb(d, |s| &mut s.games, cx))
                    .child(
                        div()
                            .id("social-games")
                            .max_h(look.px(ROW * ROWS))
                            .pr(px(10.))
                            .overflow_y_scroll()
                            .track_scroll(&self.games.scroll)
                            .children(rows),
                    )
                    .children(bar),
            )
            .children(nothing)
    }

    /// The game of the post, which can be taken out.
    pub(super) fn tagged(&self, s: &Shell, look: Look, cx: &Context<Self>) -> Option<Div> {
        let game = self.draft.game.as_ref()?;
        let remove = look
            .icon_button("social-untag-game", "close", look.text(s, "untag_game"))
            .on_click(cx.listener(|s, _, window, cx| s.tag(None, window, cx)));
        Some(
            div().flex().child(
                look.row(9.)
                    .max_w_full()
                    .debug_selector(|| "social-tagged".into())
                    .pl(look.px(6.))
                    .pr(look.px(4.))
                    .py(look.px(4.))
                    .rounded(look.px(10.))
                    .border_1()
                    .border_color(look.accent.opacity(0.45))
                    .bg(look.accent.opacity(0.12))
                    .child(cover(s, game, 22., look, cx))
                    .child(div().min_w_0().truncate().child(game.clone()))
                    .child(remove),
            ),
        )
    }
}

/// The cover of the game called `name`, this `wide`.
fn cover(s: &Shell, name: &str, wide: f32, look: Look, cx: &App) -> Div {
    let game = s.games.iter().find(|game| game.info.name == name);
    let picture = game.and_then(|game| cached_game_cover(&game.info));
    let round = look.px(5.);
    div()
        .flex_shrink_0()
        .w(look.px(wide))
        .h(look.px(wide * 4. / 3.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(round)
        .bg(palette(cx).card2)
        .map(|d| match picture {
            Some(picture) => {
                d.child(img(picture).size_full().rounded(round).object_fit(ObjectFit::Cover))
            }
            None => d.child(icon_colored("menu-gamepad", look.muted).size(look.px(wide * 0.55))),
        })
}
