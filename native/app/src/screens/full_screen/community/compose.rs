//! Posting a picture: it is chosen among the ones of this computer, and then the panel asks for
//! the caption and the game.
use super::{
    super::{
        line::{Choice, Line, choice},
        side::Kind,
    },
    *,
};
use crate::screens::{community::gallery::Work, library::model};

const PICTURE: &str = "full-screen-picture-";
const CAPTION: &str = "full-screen-caption";
const GAME: &str = "full-screen-post-game-";
const NO_GAME: &str = "full-screen-post-game-none";
const PUBLISH: &str = "full-screen-publish";
const COLUMNS: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Draft {
    pub picture: PathBuf,
    pub caption: String,
    /// The name of the game, when the person says which one it is.
    pub game: Option<String>,
}

impl FullScreen {
    pub(super) fn compose_needs(&self, needs: &mut Needs) {
        if matches!(self.side.as_ref().map(|side| &side.kind), Some(Kind::Compose))
            && let Some(draft) = &self.community.draft
        {
            needs.files.insert(0, draft.picture.clone());
        }
    }

    pub(super) fn press_picture(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let index = id.strip_prefix(PICTURE).and_then(|index| index.parse::<usize>().ok());
        let Some((index, shell)) = index.zip(self.shell.upgrade()) else {
            return false;
        };
        let s = shell.read(cx);
        let Some(shot) = s.community.gallery.screenshots.as_ref().and_then(|all| all.get(index))
        else {
            return false;
        };
        // What was written for the same picture is still there.
        if self.community.draft.as_ref().is_none_or(|draft| draft.picture != shot.path) {
            let of_steam = |app: &String| {
                let game = s.games.iter().find(|game| game.info.app_id.as_ref() == Some(app))?;
                Some(game.info.name.clone())
            };
            let game = shot.steam_app.as_ref().and_then(of_steam);
            let picture = shot.path.clone();
            self.community.draft = Some(Draft { picture, caption: String::new(), game });
        }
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
            let face = div()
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
                });
            page.put(format!("{PICTURE}{index}"), "pictures", area, RADIUS, face);
        }
    }

    pub(in super::super) fn compose_lines(&self, s: &Shell, cx: &App) -> Option<Vec<Line>> {
        let draft = self.community.draft.as_ref()?;
        let text = |key: &str| self.text(key, cx);
        let gallery = &s.community.gallery;
        let mut lines = vec![
            Line::Picture(gallery.thumbnail(&draft.picture)),
            Line::Field {
                id: CAPTION.into(),
                purpose: Purpose::Caption,
                text: draft.caption.clone(),
                busy: None,
            },
            Line::Choice(Choice {
                busy: gallery.working(&Work::Post),
                ..choice(PUBLISH, "matrix-people", text("publish"), cx)
            }),
            Line::Text(text("publish_notice")),
            Line::Heading(text("which_game")),
        ];
        let game = |id: String, icon, label: String, chosen| {
            Line::Choice(Choice { chosen, ..choice(id, icon, label, cx) })
        };
        lines.extend(self.games_to_say(s).into_iter().enumerate().map(|(index, name)| {
            let chosen = draft.game.as_ref() == Some(&name);
            game(format!("{GAME}{index}"), "menu-gamepad", name, chosen)
        }));
        lines.push(game(NO_GAME.into(), "close", text("no_game"), draft.game.is_none()));
        Some(lines)
    }

    /// The game of the picture, when it is known, and the ones that were played last.
    fn games_to_say(&self, s: &Shell) -> Vec<String> {
        let shot = self.community.draft.as_ref().and_then(|draft| {
            let shots = s.community.gallery.screenshots.as_ref()?;
            let shot = shots.iter().find(|shot| shot.path == draft.picture)?;
            let app = shot.steam_app.as_ref()?;
            s.games.iter().find(|game| game.info.app_id.as_ref() == Some(app))
        });
        let all: Vec<_> = (0..s.games.len()).collect();
        let recent = model::recent_from_filtered(&s.games, &all);
        let recent = recent.into_iter().map(|index| &s.games[index]);
        let mut names = vec![];
        for game in shot.into_iter().chain(recent) {
            if !names.contains(&game.info.name) {
                names.push(game.info.name.clone());
            }
        }
        names
    }

    pub(in super::super) fn confirm_compose(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let Some(shell) = self.shell.upgrade() else {
            return false;
        };
        let games = self.games_to_say(shell.read(cx));
        let Some(draft) = &mut self.community.draft else {
            return false;
        };
        match id {
            CAPTION => {
                let caption = draft.caption.clone();
                self.begin_writing(Purpose::Caption, caption, cx);
            }
            NO_GAME => draft.game = None,
            PUBLISH => {
                let Draft { picture, caption, game } = draft.clone();
                let change = GalleryChange::Post { picture, caption, game };
                cx.emit(Event::Community(Ask::Change(change)));
            }
            id => {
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
