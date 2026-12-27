//! The steps of the tour: welcomeTour.ts without the pages of what is now an add-on. The Add-on
//! Hub has a single page, which names no add-on.
use crate::i18n::Translations;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Slide {
    /// Only while PeliGames runs from an AppImage that is not installed.
    AppImage,
    Welcome,
    Addons,
    Library,
    Storage,
    GameDetails,
    Themes,
    Community,
}

/// Where a button of the tour leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Destination {
    AddonHub,
    Install,
    Library,
    Storage,
    Interface,
    Connections,
    Matrix,
    AppImageSettings,
}

pub(crate) struct Content {
    pub eyebrow: String,
    pub title: String,
    pub description: String,
    pub points: [String; 3],
    pub action: Option<(String, Destination)>,
}

impl Slide {
    const ALL: [Self; 8] = [
        Self::AppImage,
        Self::Welcome,
        Self::Addons,
        Self::Library,
        Self::Storage,
        Self::GameDetails,
        Self::Themes,
        Self::Community,
    ];

    pub fn list(offers_install: bool) -> &'static [Self] {
        if offers_install {
            &Self::ALL
        } else {
            &Self::ALL[1..]
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::AppImage => "appimage",
            Self::Welcome => "welcome",
            Self::Addons => "addons",
            Self::Library => "library",
            Self::Storage => "storage",
            Self::GameDetails => "game-details",
            Self::Themes => "themes",
            Self::Community => "community",
        }
    }

    /// Screenshots, from the back to the front.
    pub fn screens(self) -> &'static [&'static str] {
        match self {
            Self::AppImage => &["welcome/appimage-settings.jpg"],
            Self::Welcome => &[
                "welcome/game-details.jpg",
                "welcome/themes.jpg",
                "welcome/library.jpg",
            ],
            Self::Addons => &["welcome/addon-hub.jpg"],
            Self::Library => &["welcome/library.jpg"],
            Self::Storage => &["welcome/storage.jpg"],
            Self::GameDetails => &["welcome/game-details.jpg"],
            Self::Themes => &["welcome/themes.jpg"],
            Self::Community => &["welcome/community.jpg"],
        }
    }

    pub fn content(self, i18n: &Translations) -> Content {
        let tour = |key: &str| i18n.section("welcomeTour", key);
        let hub = |key: &str| i18n.section("addons", key);
        let content = |title, description, points: [&str; 3], action: Option<(&str, Destination)>| {
            Content {
                eyebrow: match self {
                    Self::AppImage => "APPIMAGE / PELIGAMES".into(),
                    Self::Welcome => "PELICANUX / PELIGAMES".into(),
                    _ => i18n.section("ui-welcome-modal", "discover_peligames"),
                },
                title: tour(title),
                description: tour(description),
                points: points.map(tour),
                action: action.map(|(label, destination)| (tour(label), destination)),
            }
        };
        match self {
            Self::AppImage => content(
                "install_peligames",
                "you_are_using_the_appimage_integrate_peligames_with_your_system_to_launch_it_from_the_ap",
                [
                    "no_root_or_fuse_required_with_peligames_and_pelinstall_shortcuts_in_the_games_menu",
                    "the_peligames_terminal_command_becomes_available_the_appimage_file_is_removed_after_inst",
                    "maintenance_location",
                ],
                Some(("view_in_settings", Destination::AppImageSettings)),
            ),
            Self::Welcome => content(
                "welcome_to_peligames",
                "your_games_mods_and_linux_gaming_tools_together_in_one_place",
                [
                    "organize_your_library_and_install_or_add_games",
                    "set_up_drives_and_add_more_options",
                    "make_it_your_own_and_join_the_community",
                ],
                None,
            ),
            Self::Addons => Content {
                points: ["guide_choose", "guide_install", "guide_use"].map(hub),
                action: Some((hub("guide_open"), Destination::AddonHub)),
                ..content(
                    "more_options_with_add_ons",
                    "peligames_can_gain_many_extra_options",
                    [""; 3],
                    None,
                )
            },
            Self::Library => content(
                "a_home_for_your_games",
                "find_games_in_a_library_with_covers_favorites_and_categories_including_installations_dis",
                [
                    "install_windows_games_and_programs_with_proton",
                    "add_executables_already_on_your_computer",
                    "choose_a_proton_version_and_configure_each_game",
                ],
                Some(("install_or_add_a_game", Destination::Install)),
            ),
            Self::Storage => content(
                "make_room_to_play",
                "organize_your_hard_drives_and_ssds_from_the_automount_panel_with_controls_for_each_stora",
                [
                    "choose_the_name_and_mount_point",
                    "configure_mounting_at_system_startup",
                    "review_drives_and_access_mount_controls",
                ],
                Some(("view_automount", Destination::Storage)),
            ),
            Self::GameDetails => content(
                "find_each_game_s_settings",
                "open_a_cover_to_configure_a_game_tabs_stay_pinned_while_scrolling_and_can_be_scrolled_ho",
                [
                    "options_holds_proton_launch_and_advanced_settings",
                    "installed_add_ons_open_their_own_tabs",
                    "badges_below_the_name_summarize_enabled_options",
                ],
                Some(("open_library", Destination::Library)),
            ),
            Self::Themes => content(
                "make_it_your_own",
                "choose_the_look_of_peligames_and_adjust_the_details_to_suit_you",
                [
                    "light_or_dark_mode_and_your_accent_color",
                    "adjust_blur_and_cover_launch_effects",
                    "special_themes_depending_on_your_account_benefits",
                ],
                Some(("personalize_interface", Destination::Interface)),
            ),
            Self::Community => content(
                "join_the_community",
                "connect_your_matrix_account_to_chat_with_the_pelicanux_community_inside_peligames",
                [
                    "chat_channels_and_participant_activity",
                    "matrix_and_discord_connections",
                    "eligible_members_can_access_premium_matrix_support_and_exclusive_themes_after_account_ve",
                ],
                Some(("view_connections_and_benefits", Destination::Connections)),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_appimage_page_opens_the_tour_only_when_there_is_something_to_install() {
        let ids = |offers| Slide::list(offers).iter().map(|slide| slide.id()).collect::<Vec<_>>();
        let always = [
            "welcome",
            "addons",
            "library",
            "storage",
            "game-details",
            "themes",
            "community",
        ];
        assert_eq!(ids(false), always);
        assert_eq!(ids(true), [&["appimage"][..], &always[..]].concat());
    }

    #[test]
    fn every_text_exists_in_both_languages_and_names_no_add_on() {
        for language in ["pt-BR", "en"] {
            let i18n = Translations::new(language);
            for slide in Slide::list(true) {
                let content = slide.content(&i18n);
                let action = content.action.map(|(label, _)| label).unwrap_or_default();
                let texts = [&[content.eyebrow, content.title, content.description, action][..], &content.points]
                    .concat()
                    .join("\n");
                // A missing text shows its key.
                assert!(!texts.contains('_'), "{language} {}: {texts}", slide.id());
                for addon in ["Nexus", "MangoHUD", "DLSSNR", "MAKO", "AFMF", "Screen Recorder"] {
                    assert!(!texts.contains(addon), "{language} {}: {addon}", slide.id());
                }
            }
        }
    }

    #[test]
    fn the_hub_page_opens_the_hub() {
        let content = Slide::Addons.content(&Translations::new("pt-BR"));
        assert_eq!(content.title, "Mais opções com os add-ons");
        assert_eq!(
            content.action,
            Some(("Abrir Add-on Hub".into(), Destination::AddonHub))
        );
    }
}
