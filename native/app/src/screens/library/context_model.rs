//! Conditions and viewport bounds from CoverGameActions/GameCoverMenu.
use super::*;
use std::{cell::Cell, rc::Rc};
#[derive(Clone)]
pub(super) struct Menu {
    pub game: LibraryGame,
    pub cursor: Point<Pixels>,
    pub focus: FocusHandle,
    pub return_focus: FocusHandle,
    pub height: Rc<Cell<f32>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Start,
    Favorite,
    Duplicate,
    Details,
    Logs,
    ChangeCover,
    ResetCover,
    Scan,
    Remove,
    Uninstall,
    Configure,
}
impl Action {
    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Favorite => "favorite",
            Self::Duplicate => "duplicate",
            Self::Details => "details",
            Self::Logs => "logs",
            Self::ChangeCover => "change-cover",
            Self::ResetCover => "reset-cover",
            Self::Scan => "scan",
            Self::Remove => "remove",
            Self::Uninstall => "uninstall",
            Self::Configure => "configure",
        }
    }
}
#[derive(Clone, Copy)]
pub(super) struct Rules {
    pub start: bool,
    pub duplicate: bool,
    pub remove: bool,
    pub uninstall: bool,
}
impl Rules {
    pub fn for_game(game: &LibraryGame) -> Self {
        let own = game.info.launcher == "PeliGames";
        Self {
            start: game.is_launchable(),
            duplicate: own,
            remove: matches!(
                game.info.launcher.as_str(),
                "PeliGames" | "Manual" | "Custom"
            ),
            uninstall: own,
        }
    }
}
pub(super) fn position(
    cursor: Point<Pixels>,
    menu: Size<Pixels>,
    viewport: Size<Pixels>,
) -> Point<Pixels> {
    point(
        px(f32::from(cursor.x).clamp(8., (f32::from(viewport.width - menu.width) - 8.).max(8.))),
        px(f32::from(cursor.y).clamp(
            58.,
            (f32::from(viewport.height - menu.height) - 8.).max(58.),
        )),
    )
}
#[cfg(test)]
mod tests {
    use super::{Rules, position};
    use gpui::{point, px, size};
    #[test]
    fn context_menu_stays_inside_viewport() {
        assert_eq!(
            position(
                point(px(1198.), px(818.)),
                size(px(280.), px(480.)),
                size(px(1200.), px(820.))
            ),
            point(px(912.), px(332.))
        );
        assert_eq!(
            position(
                point(px(0.), px(0.)),
                size(px(280.), px(480.)),
                size(px(1200.), px(820.))
            ),
            point(px(8.), px(58.))
        );
    }
    #[test]
    fn rules_keep_steam_out_of_removal_and_own_only_actions() {
        let game = |launcher: &str, appid: Option<&str>| {
            peligames_desktop::library::LibraryGame::from_info(peligames_desktop::GameInfo {
                name: "Game".into(),
                path: "/fixture/game".into(),
                app_id: appid.map(str::to_owned),
                cover_url: None,
                launcher: launcher.into(),
            })
        };
        let steam = Rules::for_game(&game("Steam", Some("480")));
        assert!(steam.start);
        assert!(!steam.remove && !steam.duplicate && !steam.uninstall);
        assert!(!Rules::for_game(&game("Steam", None)).start);
        let own = Rules::for_game(&game("PeliGames", None));
        assert!(own.start && own.remove && own.duplicate && own.uninstall);
        let unready = Rules::for_game(&game("Heroic", None));
        assert!(!unready.start && !unready.remove && !unready.uninstall && !unready.duplicate);
        let mut heroic = game("Heroic", Some("1454587428"));
        heroic.external_store = Some("gog".into());
        let ready = Rules::for_game(&heroic);
        assert!(ready.start && !ready.remove && !ready.uninstall && !ready.duplicate);
        assert!(Rules::for_game(&game("Lutris", Some("42"))).start);
        assert!(Rules::for_game(&game("Faugus", Some("obliv-1"))).start);
        assert!(Rules::for_game(&game("Epic Games", Some("ns:item:art"))).start);
        let mut bottles = game("Bottles", Some("prog-1"));
        bottles.external_store = Some("Gaming".into());
        assert!(Rules::for_game(&bottles).start);
    }
}
