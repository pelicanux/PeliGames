use crate::widgets::palette;
use crate::{i18n::Translations, navigation::*, widgets::input::TextInput};
use gpui::*;
use peligames_desktop::{DesktopServices, library::LibraryGame, preferences::Preferences};
use std::path::PathBuf;

pub struct Shell {
    pub chrome_ui: crate::screens::chrome::State,
    pub details_runtime: crate::screens::details::State,
    pub cover_flight: Option<crate::screens::details::cover_flight::CoverFlight>,
    pub cover_hold: Option<crate::screens::library::cover_launch::CoverHold>,
    pub launch_teleport: Option<crate::screens::library::cover_launch::LaunchTeleport>,
    pub launch_effect_generation: u64,
    pub suppress_hold_click: Option<usize>,
    pub discord_panel_open: bool,
    pub discord_panel_focus: FocusHandle,
    pub services: DesktopServices,
    pub isolated_home: PathBuf,
    pub library_sources: peligames_desktop::library::Sources,
    pub games: Vec<LibraryGame>,
    pub library_runtime: crate::screens::library::State,
    pub library_execution: crate::screens::library::execution::State,
    pub library_uninstall: crate::screens::library::uninstall::State,
    pub library_copy: crate::screens::library::copy_dialog::State,
    pub hub: crate::screens::hub::State,
    pub preferences: Preferences,
    pub i18n: Translations,
    pub route: Route,
    pub tab: GameTab,
    pub settings_page: SettingsPage,
    pub maintenance: crate::screens::maintenance::State,
    pub(crate) window_size: crate::screens::window_size::State,
    pub connections: crate::screens::connections::backend::Runtime,
    pub community: crate::screens::community::CommunityState,
    pub covers: crate::screens::covers::State,
    pub disks: crate::screens::disks::State,
    pub protons: Entity<crate::screens::protons::Manager>,
    pub(crate) steam_library: Entity<crate::screens::interface::steam::SteamLibrary>,
    pub(crate) appimage: Entity<crate::screens::appimage::Integration>,
    pub(crate) welcome: Entity<crate::screens::welcome::Tour>,
    pub(crate) full_screen: Entity<crate::screens::full_screen::FullScreen>,
    pub(crate) trophies: crate::screens::trophies::State,
    pub(crate) social: Entity<crate::screens::social::Social>,
    pub(crate) members_bar: Entity<crate::screens::social::MembersBar>,
    /// What the bar of the members takes from the page.
    pub(crate) members_slot: f32,
    pub(crate) game_suggestions: Entity<crate::screens::game_suggestions::GameSuggestions>,
    pub(crate) battle_net: Entity<crate::screens::battle_net::BattleNet>,
    pub(crate) launcher_updates: Entity<crate::screens::chrome::updates::Updater>,
    pub interface_runtime: crate::screens::interface::backend::Runtime,
    pub interface_samples: crate::widgets::theme_sample::Samples,
    pub interface_tab: crate::screens::interface::InterfaceTab,
    pub interface_focus: [FocusHandle; crate::screens::interface::InterfaceTab::ALL.len()],
    pub query: Entity<TextInput>,
    pub game_name: Entity<TextInput>,
    pub game_path: Entity<TextInput>,
    pub game_directory: Entity<TextInput>,
    pub installation_layout: crate::screens::installation::Layout,
    pub installation_program: crate::screens::installation::Program,
    pub installation_guard: crate::screens::installation_guard::State,
    pub installation_artwork: crate::screens::installation_artwork::State,
    pub installation_runners: Vec<peligames_desktop::installation::InstalledProton>,
    pub installation_proton: String,
    pub installation_busy: bool,
    pub installation_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub installation_proton_open: bool,
    pub(crate) installation_folder: crate::screens::installation_folder::State,
    pub(crate) installed_launchers: crate::screens::launcher_wizard::InstalledLaunchers,
    pub launcher_wizard: Option<crate::screens::launcher_wizard::LauncherWizardState>,
    pub drop_import: Option<crate::screens::library::drop_import::DropImportState>,
    pub message: Option<String>,
    pub library_filter: String,
    pub library_popup: Option<crate::screens::library_toolbar::Popup>,
    pub library_scanning: bool,
    pub library_last_rescan: Option<std::time::Instant>,
    pub library_search_width: std::rc::Rc<std::cell::Cell<f32>>,
    pub sidebar_motion: peligames_desktop::sidebar_motion::SidebarMotion,
    pub sidebar_frame: peligames_desktop::sidebar_motion::Frame,
    pub(crate) dock: crate::screens::dock::Runtime,
    pub animation_epoch: std::time::Instant,
    pub nav_focus: std::collections::HashMap<NavDestination, FocusHandle>,
    pub hints: crate::widgets::hint::Hints,
    pub nav_hover: Option<NavDestination>,
    pub toggle_hover: bool,
    pub nav_motion: std::cell::RefCell<peligames_desktop::nav_hover::NavHover>,
    pub sidebar_hover: bool,
    pub sidebar_focus: FocusHandle,
    pub sidebar_toggle_focus: FocusHandle,
    pub keyboard_navigation: bool,
    pub chrome_hover: Option<&'static str>,
    pub retired_images: Vec<std::sync::Arc<RenderImage>>,
    pub workspace_background: std::sync::Arc<RenderImage>,
    pub theme_effects: Entity<crate::theme_effects::ThemeEffects>,
    pub scene: crate::scene_bridge::CoverSceneState,
    pub addon_nav_guard: Option<crate::addon_nav::NavSocketGuard>,
    pub(crate) open_requests: crate::open_requests::State,
    pub _subscriptions: Vec<Subscription>,
}
impl Shell {
    pub fn new(
        services: DesktopServices,
        isolated_home: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut errors = Vec::new();
        let preferences = services.preferences().unwrap_or_else(|e| {
            errors.push(e);
            Preferences::default()
        });
        crate::widgets::theme::install(&preferences, cx);
        crate::screens::library::artwork::set_cache_dir(
            services.artwork_thumbnail_cache_dir(),
        );
        let games = services.library().unwrap_or_else(|e| {
            errors.push(e);
            vec![]
        });
        let init_slot = peligames_desktop::sidebar::Mode::for_width(
            1200.,
            preferences.sidebar_collapsed,
        )
        .slot_width();
        let init_width = (1200. - init_slot - 48.).max(1.);
        let init_section = (init_width - 32.).max(1.);
        let (recent_w, recent_h) = crate::screens::library::initial_recent_artwork_size(
            init_section,
            init_width + 48.,
            preferences.scale,
        );
        crate::screens::library::artwork::prewarm(&games, &preferences.language, recent_w, recent_h);
        let host = services.clone();
        cx.background_executor().spawn(async move { host.prune_artwork_thumbnails() }).detach();
        let query = cx.new(|cx| {
            let mut input = TextInput::new(
                Translations::new(&preferences.language).modern("searchLibrary"),
                cx,
            );
            input.compact_chrome = true;
            input.compact_font_family = crate::widgets::typography::BODY.into();
            input.compact_font_size = 14. * preferences.scale;
            input.compact_line_height = Some(21. * preferences.scale);
            input
        });
        let game_name = cx.new(|cx| {
            let mut input = TextInput::new(
                Translations::new(&preferences.language).section("gameModes", "namePlaceholder"),
                cx,
            );
            input.compact_chrome = true;
            input.compact_font_size = 13. * preferences.scale;
            input.enable_tab_stop();
            input
        });
        let game_path = cx.new(|cx| {
            let mut input = TextInput::new(
                Translations::new(&preferences.language)
                    .section("gameModes", "executablePlaceholder"),
                cx,
            );
            input.compact_chrome = true;
            input.compact_font_size = 13. * preferences.scale;
            input.enable_tab_stop();
            input
        });
        let game_directory = cx.new(|cx| {
            let mut input = TextInput::new("", cx);
            input.compact_chrome = true;
            input.compact_font_size = 13. * preferences.scale;
            input.enable_tab_stop();
            input
        });
        let mut subscriptions = vec![
            cx.observe(&query, |_, _, cx| cx.notify()),
            cx.observe(&game_name, |s, _, cx| {
                s.refresh_installation_artwork(cx);
                s.follow_game_name(cx);
                cx.notify();
            }),
            cx.observe(&game_path, |s, _, cx| {
                s.read_installation_program(cx);
                cx.notify();
            }),
            cx.observe(&game_directory, |s, _, cx| {
                s.follow_game_name(cx);
                cx.notify();
            }),
        ];
        let nav_focus: std::collections::HashMap<_, _> = [
            Route::Library,
            Route::Install,
            Route::AddonHub,
            Route::Community,
            Route::Discord,
            Route::Donate,
            Route::Membership,
            Route::Settings,
            Route::Trophies,
        ]
        .into_iter()
        .map(NavDestination::Page)
        .chain(SettingsPage::ALL.into_iter().map(NavDestination::Settings))
        .map(|target| (target, cx.focus_handle()))
        .collect();
        for (&target, handle) in &nav_focus {
            subscriptions.push(cx.on_focus(handle, window, move |s, _, cx| {
                if s.keyboard_navigation {
                    s.begin_hint(&format!("{target:?}"), true, cx);
                }
                cx.notify();
            }));
            subscriptions.push(cx.on_focus_out(handle, window, move |s, _, _, cx| {
                s.hints.leave(&format!("{target:?}"));
                cx.notify();
            }));
        }
        let sidebar_toggle_focus = cx.focus_handle();
        subscriptions.push(cx.on_focus(&sidebar_toggle_focus, window, |s, _, cx| {
            if s.keyboard_navigation {
                s.begin_hint("sidebar-toggle", true, cx);
            }
        }));
        subscriptions.push(
            cx.on_focus_out(&sidebar_toggle_focus, window, |s, _, _, cx| {
                s.hints.leave("sidebar-toggle");
                cx.notify();
            }),
        );
        let library_sources = peligames_desktop::library::Sources {
            home: isolated_home.clone(),
            peligames_config: services.root().into(),
        };
        let covers = crate::screens::covers::State::new(&services, cx);
        let i18n = Translations::new(&preferences.language);
        crate::widgets::input::name_menu(&i18n, cx);
        let community = crate::screens::community::CommunityState::new(cx, &preferences, &i18n);
        crate::screens::community::chat::receive_pasted(&community, cx);
        let protons = crate::screens::protons::attach(&services, cx);
        let steam_library = crate::screens::interface::steam::attach(&services, &isolated_home, cx);
        let appimage = crate::screens::appimage::attach(&services, &isolated_home, window, cx);
        let welcome = crate::screens::welcome::attach(&appimage, window, cx);
        let full_screen = crate::screens::full_screen::attach(window, cx);
        let social = crate::screens::social::attach(cx);
        let shell = cx.weak_entity();
        let members_bar = cx.new(|_| crate::screens::social::MembersBar::new(shell));
        let trophies = crate::screens::trophies::State::read(services.root()).unwrap_or_else(|error| {
            errors.push(error);
            Default::default()
        });
        let game_suggestions = crate::screens::game_suggestions::attach(&services, &game_name, &game_path, cx);
        let battle_net = crate::screens::battle_net::attach(&services, cx);
        let launcher_updates = crate::screens::chrome::updates::attach(&services, window, cx);
        let mut shell = Self {
            services,
            isolated_home,
            library_sources,
            games,
            library_runtime: Default::default(),
            library_execution: Default::default(),
            library_uninstall: Default::default(),
            library_copy: Default::default(),
            hub: crate::screens::hub::State::new(cx),
            i18n,
            preferences,
            route: Route::Library,
            tab: GameTab::Overview,
            details_runtime: Default::default(),
            cover_flight: None,
            cover_hold: None,
            launch_teleport: None,
            launch_effect_generation: 0,
            suppress_hold_click: None,
            discord_panel_open: false,
            discord_panel_focus: cx.focus_handle(),
            chrome_ui: Default::default(),
            settings_page: SettingsPage::Interface,
            maintenance: Default::default(),
            window_size: Default::default(),
            connections: crate::screens::connections::backend::Runtime::new(),
            community,
            covers,
            protons,
            steam_library,
            appimage,
            welcome,
            full_screen,
            social,
            members_bar,
            members_slot: 0.,
            trophies,
            game_suggestions,
            battle_net,
            launcher_updates,
            disks: crate::screens::disks::State::new(cx),
            interface_runtime: crate::screens::interface::backend::Runtime::new(cx),
            interface_samples: Default::default(),
            interface_tab: Default::default(),
            interface_focus: std::array::from_fn(|_| cx.focus_handle()),
            query,
            game_name,
            game_path,
            game_directory,
            installation_layout: Default::default(),
            installation_program: Default::default(),
            installation_guard: Default::default(),
            installation_artwork: Default::default(),
            installation_runners: vec![],
            installation_proton: String::new(),
            installation_busy: false,
            installation_cancel: None,
            installation_proton_open: false,
            installation_folder: Default::default(),
            installed_launchers: Default::default(),
            launcher_wizard: None,
            drop_import: None,
            message: if errors.is_empty() {
                None
            } else {
                Some(errors.join("; "))
            },
            library_filter: "all".into(),
            library_popup: None,
            library_scanning: false,
            library_last_rescan: None,
            library_search_width: std::rc::Rc::new(std::cell::Cell::new(f32::INFINITY)),
            retired_images: vec![],
            workspace_background: crate::widgets::background::standard(palette(cx)),
            theme_effects: cx.new(|_| crate::theme_effects::ThemeEffects::new()),
            scene: Default::default(),
            chrome_hover: None,
            nav_focus,
            hints: Default::default(),
            nav_hover: None,
            toggle_hover: false,
            nav_motion: Default::default(),
            sidebar_hover: false,
            sidebar_focus: cx.focus_handle(),
            sidebar_toggle_focus,
            keyboard_navigation: false,
            sidebar_motion: Default::default(),
            sidebar_frame: Default::default(),
            dock: crate::screens::dock::Runtime::new(),
            animation_epoch: std::time::Instant::now(),
            addon_nav_guard: None,
            open_requests: Default::default(),
            _subscriptions: subscriptions,
        };
        if let Some((rx, guard)) = crate::addon_nav::start_listener() {
            shell.addon_nav_guard = Some(guard);
            let window_handle = window.window_handle();
            cx.spawn(async move |this, cx| {
                let mut navigation = std::collections::VecDeque::new();
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(250))
                        .await;
                    let mut browser_urls = Vec::new();
                    let mut disconnected = false;
                    loop {
                        match rx.try_recv() {
                            Ok(crate::addon_nav::Request::Navigate(req)) => navigation.push_back(req),
                            Ok(crate::addon_nav::Request::OpenBrowser(url)) => browser_urls.push(url),
                            Err(std::sync::mpsc::TryRecvError::Empty) => break,
                            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                                disconnected = true;
                                break;
                            }
                        }
                    }
                    if (!navigation.is_empty() || !browser_urls.is_empty())
                        && this.update(cx, |s, cx| {
                            if !navigation.is_empty() && !s.library_runtime.loaded {
                                s.library_runtime.loaded = true;
                                s.rescan_library(cx);
                            }
                            if !s.library_scanning && s.launch_teleport.is_none() {
                                for req in navigation.drain(..) {
                                    s.handle_addon_nav_request(req, Some(window_handle), cx);
                                }
                            }
                            for url in browser_urls {
                                cx.open_url(&url);
                            }
                        }).is_err()
                    {
                        break;
                    }
                    if disconnected {
                        break;
                    }
                }
            })
            .detach();
        }
        let port = shell.preferences.interface.openrgb.port.to_string();
        shell
            .interface_runtime
            .port
            .update(cx, |i, cx| i.set_content(port, cx));
        shell.interface_runtime.picture.path =
            shell.services.kept_picture(peligames_desktop::kept_picture::Place::Window);
        shell.watch_color_code(cx);
        let port_focus = shell.interface_runtime.port.focus_handle(cx);
        shell
            ._subscriptions
            .push(cx.on_blur(&port_focus, window, |s, _, cx| s.save_rgb_port(cx)));
        if shell.preferences.interface.openrgb.enabled {
            shell.start_openrgb(cx);
        }
        shell
            ._subscriptions
            .push(cx.observe(&shell.hub.search, |_, _, cx| cx.notify()));
        shell
            ._subscriptions
            .push(cx.observe(&shell.covers.key_input, |s, _, cx| {
                s.sync_cover_api_key(cx);
            }));
        shell.ensure_disks_input_observers(cx);
        shell.refresh_discord_benefits_on_startup(cx);
        shell.ensure_matrix_active(cx);
        shell
    }
    /// Whether an operation keeps the current page open; `navigate` does nothing meanwhile.
    pub(crate) fn navigation_blocked(&self, cx: &App) -> bool {
        (self.route == Route::Install && self.installation_busy) || self.operation_running(cx)
    }
    fn operation_running(&self, cx: &App) -> bool {
        self.launch_teleport.is_some()
            || self.hub.native_panel.as_ref().is_some_and(|(_,p)|p.read(cx).busy())
            || self.hub.navigation_blocked
            || self.hub.inspecting
            || self.protons.read(cx).blocks()
            || self.disks.blocks_navigation()
    }
    pub fn navigate(&mut self, route: Route, cx: &mut Context<Self>) {
        if self.navigation_blocked(cx) {
            return;
        }
        if route == Route::Install && self.route == route && !self.installation_panel_closing() {
            return;
        }
        if self.guard_installation_exit(NavDestination::Page(route), cx) {
            return;
        }
        if self.route == Route::Install && route == Route::Library {
            self.leave_installation_panel(cx, |shell, cx| shell.navigate(Route::Library, cx));
            return;
        }
        self.dismiss_library_context();
        self.social.update(cx, |social, _| social.leave_sent());
        self.installation_proton_open = false;
        self.hints.close();
        self.library_popup = None;
        self.clear_cover();
        self.cover_hold = None;
        self.suppress_hold_click = None;
        if self.route == Route::AddonHub && route != Route::AddonHub {
            self.hub.leave();
        }
        if route == Route::AddonHub {
            self.hub.enter();
        }
        if route == Route::Install {
            let action = self.installation_layout.action_to_resume();
            self.open_installation_panel(action);
            self.refresh_installation_runners(cx);
        }
        self.route = route;
        if route == Route::Settings
            && self.settings_page == SettingsPage::Protons
            && !self.protons.read(cx).loaded
        {
            self.protons.update(cx, |manager, cx| manager.refresh_protons(cx));
        }
        if route == Route::Settings
            && self.settings_page == SettingsPage::Connections
            && !self.connections.loaded
        {
            self.load_connections(cx);
        }
        if route == Route::Settings && self.settings_page == SettingsPage::Tools {
            self.maintenance.enter(self.services.experimental_updates());
        }
        if route == Route::Settings
            && self.settings_page == SettingsPage::Storage
            && !self.disks.loaded
        {
            self.refresh_disks(cx);
        }
        if route == Route::Community {
            self.community.trigger_power_on();
            self.ensure_matrix_active(cx);
            self.read_temporary_rooms(true, cx);
        }
        self.message = None;
        self.achieve_page(cx);
        cx.notify();
    }
    pub fn activate_navigation(&mut self, target: NavDestination, cx: &mut Context<Self>) {
        if target == NavDestination::Social {
            self.toggle_social(cx);
            return;
        }
        if self.operation_running(cx) {
            return;
        }
        if matches!(target, NavDestination::Settings(_)) && self.guard_installation_exit(target, cx) {
            return;
        }
        match target {
            NavDestination::Settings(page) => {
                self.settings_page = page;
                self.navigate(Route::Settings, cx);
            }
            NavDestination::Page(Route::Donate) => cx.open_url("https://livepix.gg/thepelicano"),
            NavDestination::Page(Route::Membership) => {
                cx.open_url("https://www.youtube.com/channel/UCFIlXC40NGGN1LTNtqXS_xw/join")
            }
            NavDestination::Page(Route::Discord) => self.open_discord_panel(cx),
            NavDestination::Page(route) => self.navigate(route, cx),
            NavDestination::Social => {}
        }
    }
    pub fn save_preferences(&mut self, cx: &mut Context<Self>) {
        if let Err(e) = self.services.save_preferences(&self.preferences) {
            self.message = Some(e);
        }
        self.refresh_preferences_ui(cx);
    }

    pub(crate) fn refresh_preferences_ui(&mut self, cx: &mut Context<Self>) {
        self.apply_interface_palette(cx);
        self.i18n = Translations::new(&self.preferences.language);
        crate::widgets::input::name_menu(&self.i18n, cx);
        self.sync_matrix_game_activity(cx);
        let placeholder = self.i18n.modern("searchLibrary");
        let scale = self.preferences.scale;
        self.query.update(cx, |input, cx| {
            input.compact_font_size = 14. * scale;
            input.compact_line_height = Some(21. * scale);
            input.set_placeholder(placeholder, cx);
        });
        let field_size = 13. * self.preferences.scale;
        for field in [&self.game_name, &self.game_path, &self.game_directory] {
            field.update(cx, |input, cx| {
                input.compact_font_size = field_size;
                cx.notify();
            });
        }
        cx.notify();
    }
    pub fn pending(&mut self, feature: &str, cx: &mut Context<Self>) {
        self.message = Some(format!(
            "{feature}: a integração nativa ainda não foi migrada. Nenhuma alteração foi aplicada."
        ));
        cx.notify();
    }

    pub(crate) fn handle_addon_nav_request(
        &mut self,
        req: crate::addon_nav::AddonNavRequest,
        window_handle: Option<gpui::AnyWindowHandle>,
        cx: &mut Context<Self>,
    ) {
        if let Some(index) = matching_nav_game_index(&self.games, &req) {
            self.open_game_addon_tab(index, req.addon_id, req.category, cx);
        } else {
            self.message = Some(format!(
                "Solicitação externa recebida para o add-on '{}', mas o jogo correspondente não foi encontrado na biblioteca.",
                req.addon_id
            ));
            cx.notify();
            return;
        }
        if let Some(wh) = window_handle {
            let _ = wh.update(cx, |_, window, cx| {
                cx.activate(true);
                window.activate_window();
            });
        }
    }
}

fn matching_nav_game_index(
    games: &[LibraryGame],
    req: &crate::addon_nav::AddonNavRequest,
) -> Option<usize> {
    let mut id_matches = games.iter().enumerate().filter(|(_, game)| {
        req.game_id.as_deref().is_some_and(|id| game.id() == id)
    });
    if let Some((index, _)) = id_matches.next()
        && id_matches.next().is_none()
    {
        return Some(index);
    }
    let dir = req.game_directory.as_deref()?;
    let canonical = |path: &str| {
        std::fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path))
    };
    let target = canonical(dir);
    let unique_match = |predicate: &dyn Fn(&LibraryGame) -> bool| {
        let mut matches = games.iter().enumerate().filter(|(_, g)| predicate(g));
        let (index, _) = matches.next()?;
        matches.next().is_none().then_some(index)
    };
    unique_match(&|game| game.directory.as_deref().is_some_and(|dir| canonical(dir) == target))
        .or_else(|| {
            unique_match(&|game| {
                game.executable.as_deref().is_some_and(|exe| canonical(exe).starts_with(&target))
                    || game.directory.as_deref().is_some_and(|dir| {
                        let dir = canonical(dir);
                        dir.ancestors().take(6).any(|path| path == target)
                            || target.ancestors().take(6).any(|path| path == dir)
                    })
            })
        })
}
