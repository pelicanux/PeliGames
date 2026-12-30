//! A new post: the panel asks for what the person wants to say and for the game, and a picture, a
//! GIF or a video is chosen, when wanted, among the ones of this computer.
use super::{
    super::{
        line::{Choice, Line, choice},
        side::Kind,
    },
    *,
};
use crate::screens::community::{album::add_files, gallery::Work};
use peligames_desktop::matrix::{attachment::kind_of, chat::POST_PICTURES};

const FILE: &str = "full-screen-picture-";
const TEXT: &str = "full-screen-post-text";
const ADD: &str = "full-screen-post-file";
const REMOVE: &str = "full-screen-post-file-remove-";
const GAME: &str = "full-screen-post-game-";
const SEARCH: &str = "full-screen-post-search";
const NO_GAME: &str = "full-screen-post-game-none";
const PUBLISH: &str = "full-screen-publish";
const COLUMNS: usize = 4;

/// It waits here while the person looks at something else.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Draft {
    pub text: String,
    pub files: Vec<PathBuf>,
    /// The name of the game, when the person says which one it is.
    pub game: Option<String>,
    /// What is looked for among the names of the games.
    pub search: String,
}

impl Draft {
    fn is_empty(&self) -> bool {
        self.text.is_empty() && self.files.is_empty()
    }
}

impl FullScreen {
    pub(super) fn compose_needs(&self, needs: &mut Needs) {
        if matches!(self.side.as_ref().map(|side| &side.kind), Some(Kind::Compose)) {
            needs.files.splice(0..0, self.community.draft.files.iter().cloned());
        }
    }

    pub(super) fn press_file(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let index = id.strip_prefix(FILE).and_then(|index| index.parse::<usize>().ok());
        let Some((index, shell)) = index.zip(self.shell.upgrade()) else {
            return false;
        };
        let s = shell.read(cx);
        let Some(shot) = s.community.gallery.screenshots.as_ref().and_then(|all| all.get(index))
        else {
            return false;
        };
        let of_steam = |app: &String| {
            let game = s.games.iter().find(|game| game.info.app_id.as_ref() == Some(app))?;
            Some(game.info.name.clone())
        };
        let game = shot.steam_app.as_ref().and_then(of_steam);
        let draft = &mut self.community.draft;
        // One that has no place is not kept, and the panel shows the ones that are.
        add_files(&mut draft.files, [shot.path.clone()]);
        draft.game = game.or(draft.game.take());
        self.show_view(View::Posts, cx);
        self.open_side(Kind::Compose, cx);
        true
    }

    pub(super) fn picking_page(
        &self,
        s: &Shell,
        page: &mut Page,
        needs: &mut Needs,
        metrics: &Metrics,
        cx: &App,
    ) {
        let Some(shots) = &s.community.gallery.screenshots else {
            page.message("looking_for_pictures", None, self, metrics, cx);
            return;
        };
        if shots.is_empty() {
            page.message("no_pictures", None, self, metrics, cx);
            return;
        }
        page.heading(self.text("choose_shot", cx), metrics);
        let areas = page.grid(shots.len(), COLUMNS, |width| width * 9. / 16., metrics);
        let scroll = -f32::from(self.community.roll.scroll.offset().y);
        let view = metrics.body_height();
        let colors = palette(cx);
        for (index, (shot, area)) in shots.iter().zip(areas).enumerate() {
            let height = f32::from(area.size.height);
            let top = f32::from(area.top());
            if top + height > scroll - height && top < scroll + view + height {
                needs.files.push(shot.path.clone());
            }
            let picture = s.community.gallery.thumbnail(&shot.path);
            // A picture says by itself what it is.
            let badge = kind_of(&shot.path).filter(|kind| *kind != MediaKind::Picture);
            let badge = badge.map(|kind| {
                div()
                    .absolute()
                    .right(metrics.px(8.))
                    .bottom(metrics.px(8.))
                    .p(metrics.px(6.))
                    .rounded(metrics.px(8.))
                    .bg(black().opacity(0.72))
                    .child(icon_colored(file_icon(kind), white()).size(metrics.px(22.)))
            });
            let face = div()
                .relative()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(metrics.px(RADIUS))
                .overflow_hidden()
                .bg(colors.card2)
                .map(|d| match picture {
                    Some(picture) => d.child(
                        img(picture)
                            .size_full()
                            .rounded(metrics.px(RADIUS))
                            .object_fit(ObjectFit::Cover),
                    ),
                    None => d.child(
                        icon_colored("interface-image", rgb(colors.muted)).size(metrics.px(32.)),
                    ),
                })
                .children(badge);
            page.put(format!("{FILE}{index}"), "pictures", area, RADIUS, face);
        }
    }

    pub(in super::super) fn compose_lines(&self, s: &Shell, cx: &App) -> Vec<Line> {
        let draft = &self.community.draft;
        let text = |key: &str| self.text(key, cx);
        let gallery = &s.community.gallery;
        let mut lines = vec![Line::Field {
            id: TEXT.into(),
            purpose: Purpose::Post,
            text: draft.text.clone(),
            busy: None,
        }];
        for (index, file) in draft.files.iter().enumerate() {
            lines.push(Line::Picture(gallery.thumbnail(file)));
            let id = format!("{REMOVE}{index}");
            lines.push(Line::Choice(choice(id, "close", text("remove_file"), cx)));
        }
        if draft.files.len() < POST_PICTURES {
            let add = if draft.files.is_empty() { "add_file" } else { "another_file" };
            lines.push(Line::Choice(choice(ADD, "plus", text(add), cx)));
        }
        let publish = choice(PUBLISH, "check", text("publish"), cx);
        lines.push(Line::Choice(match &gallery.posting {
            Some(posting) => Choice {
                label: posting.text(&s.preferences.language),
                note: text("cancel"),
                line: posting.line(),
                ..publish
            },
            None => Choice { busy: gallery.working(&Work::Post), ..publish },
        }));
        let notice = if draft.is_empty() { "empty_post" } else { "publish_notice" };
        lines.push(Line::Text(text(notice)));
        lines.push(Line::Heading(text("which_game")));
        let game = |id: String, icon, label: String, chosen| {
            Line::Choice(Choice { chosen, ..choice(id, icon, label, cx) })
        };
        let searching = self.search.writes(Purpose::Tag);
        let search = if searching { self.search.query(cx) } else { draft.search.clone() };
        let words = search.trim().to_lowercase();
        lines.push(Line::Field {
            id: SEARCH.into(),
            purpose: Purpose::Tag,
            text: search,
            busy: None,
        });
        let games = s.games_of_post(draft.files.first().map(PathBuf::as_path));
        lines.extend(games.into_iter().enumerate().filter_map(|(index, name)| {
            let chosen = draft.game.as_ref() == Some(&name);
            let found = chosen || name.to_lowercase().contains(&words);
            found.then(|| game(format!("{GAME}{index}"), "menu-gamepad", name, chosen))
        }));
        lines.push(game(NO_GAME.into(), "close", text("no_game"), draft.game.is_none()));
        lines
    }

    pub(in super::super) fn confirm_compose(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let Some(shell) = self.shell.upgrade() else {
            return false;
        };
        let draft = &mut self.community.draft;
        match id {
            TEXT => {
                let text = draft.text.clone();
                self.begin_writing(Purpose::Post, text, cx);
            }
            SEARCH => {
                let search = draft.search.clone();
                self.begin_writing(Purpose::Tag, search, cx);
            }
            ADD => {
                self.side = None;
                self.show_view(View::Picking, cx);
            }
            NO_GAME => draft.game = None,
            PUBLISH if shell.read(cx).community.gallery.posting.is_some() => {
                cx.emit(Event::Community(Ask::CancelPost));
            }
            PUBLISH if draft.is_empty() => {
                self.begin_writing(Purpose::Post, String::new(), cx);
            }
            PUBLISH => {
                let Draft { text, files, game, .. } = draft.clone();
                let change = GalleryChange::Post { text, files, game };
                cx.emit(Event::Community(Ask::Change(change)));
            }
            id if id.starts_with(REMOVE) => {
                let index = id[REMOVE.len()..].parse::<usize>().ok();
                if let Some(index) = index.filter(|index| *index < draft.files.len()) {
                    draft.files.remove(index);
                }
            }
            id => {
                let games = shell.read(cx).games_of_post(draft.files.first().map(PathBuf::as_path));
                let index = id.strip_prefix(GAME).and_then(|index| index.parse::<usize>().ok());
                let Some(name) = index.and_then(|index| games.get(index)) else {
                    return false;
                };
                draft.game = Some(name.clone());
            }
        }
        true
    }
}

fn file_icon(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Picture => "interface-image",
        MediaKind::Gif => "community-gif",
        MediaKind::Video => "community-video",
    }
}
