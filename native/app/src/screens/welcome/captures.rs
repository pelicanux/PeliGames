//! Writes the pictures of the tour: the real screens over a private profile with made-up games,
//! disks and people. It needs a GPU, no display server, and runs only when asked for:
//! `cargo test -p peligames-native --features ui-tests write_the_pictures -- --ignored`
use crate::{
    navigation::{NavDestination, Route, SettingsPage},
    screens::appimage::tests::{Computer, Profile, click, on},
    startup,
    state::Shell,
    widgets::{icons::Assets, input},
};
use gpui::{
    AppContext, Bounds, Context, Entity, Point, Rgba, TestAppContext, VisualTestContext,
    WindowBounds, WindowOptions, hsla, px, size,
};
use image::{ImageEncoder, Rgb, RgbImage, codecs::jpeg::JpegEncoder, imageops};
use peligames_desktop::{
    DesktopServices, GameInfo,
    connections::Service,
    library::LibraryGame,
    matrix::{ChatMessage, MatrixPresence, ROOM, RoomSyncDelta, SyncResult, TimelineItem},
    storage::Volume,
};
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const SIZE: (u32, u32) = (1280, 720);

pub(crate) struct Studio {
    pub(crate) cx: VisualTestContext,
    pub(crate) shell: Entity<Shell>,
    _profile: Profile,
}

impl Studio {
    /// `copies` is how many times each made-up game is in the library.
    pub(crate) fn new(copies: usize) -> Self {
        let profile = Profile::new("captures");
        let root = profile.path().to_path_buf();
        let services = DesktopServices::open(root.join("config")).unwrap();
        for game in (0..copies).flat_map(|copy| games(&root, copy)) {
            services.add_library_entry(game).unwrap();
        }
        let overview = services.addon_overview().unwrap();
        let mut app = TestAppContext::rendering(Assets);
        app.update(|cx| {
            input::init(cx);
            startup::load_fonts(cx);
        });
        let bounds = Bounds::new(Point::default(), size(px(SIZE.0 as f32), px(SIZE.1 as f32)));
        let (window, shell) = app.update(|cx| {
            let mut shell = None;
            let window = cx
                .open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                        ..Default::default()
                    },
                    |window, cx| {
                        let view = cx.new(|cx| Shell::new(services, root.join("home"), window, cx));
                        shell = Some(view.clone());
                        view
                    },
                )
                .unwrap();
            (window, shell.unwrap())
        });
        let mut cx = VisualTestContext::from_window(window.into(), &app);
        shell.update(&mut cx, |shell, cx| {
            shell.library_runtime.loaded = true;
            shell.hub.loaded = true;
            shell.hub.overview = Some(overview);
            shell.connections.loaded = true;
            shell.disks.loaded = true;
            shell.disks.volumes = volumes();
            shell.select_language("pt-BR", cx);
            on(shell, Computer { appimage: true, ..Default::default() }, cx);
        });
        cx.simulate_resize(bounds.size);
        cx.update(|window, _| window.activate_window());
        Self {
            cx,
            shell,
            _profile: profile,
        }
    }

    pub(crate) fn change(&mut self, change: impl FnOnce(&mut Shell, &mut Context<Shell>)) {
        self.shell.update(&mut self.cx, |shell, cx| {
            change(shell, cx);
            cx.notify();
        });
    }

    /// Lets images load and transitions end.
    pub(crate) fn settle(&mut self) {
        for _ in 0..60 {
            std::thread::sleep(Duration::from_millis(25));
            self.cx.executor().advance_clock(Duration::from_millis(25));
            self.change(|_, _| {});
            self.cx.run_until_parked();
        }
    }

    /// Writes what the window shows.
    fn capture(&mut self, name: &str) {
        self.settle();
        let picture = self
            .cx
            .update(|window, _| window.capture())
            .expect("a GPU to draw with");
        let physical = picture.size(0);
        let bytes = picture.as_bytes(0).unwrap();
        let picture = RgbImage::from_fn(
            physical.width.0 as u32,
            physical.height.0 as u32,
            |x, y| {
                let start = (y as usize * physical.width.0 as usize + x as usize) * 4;
                Rgb([bytes[start + 2], bytes[start + 1], bytes[start]])
            },
        );
        let picture = imageops::resize(&picture, SIZE.0, SIZE.1, imageops::FilterType::Lanczos3);
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets/welcome")
            .join(name)
            .with_extension("jpg");
        let mut encoded = Vec::new();
        JpegEncoder::new_with_quality(&mut encoded, 88)
            .write_image(&picture, SIZE.0, SIZE.1, image::ExtendedColorType::Rgb8)
            .unwrap();
        std::fs::write(path, encoded).unwrap();
    }
}

/// A made-up place: a sky, its sun or moon and hills. `hue` is the main color, in degrees.
fn landscape(hue: f32, seed: f32, width: u32, height: u32) -> RgbImage {
    let color = |hue: f32, saturation: f32, light: f32| {
        let color = Rgba::from(hsla(hue.rem_euclid(360.) / 360., saturation, light, 1.));
        [color.r, color.g, color.b]
    };
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| {
        std::array::from_fn::<f32, 3, _>(|i| a[i] + (b[i] - a[i]) * t.clamp(0., 1.))
    };
    let unit = width.min(height) as f32;
    RgbImage::from_fn(width, height, |x, y| {
        let (u, v) = (x as f32 / unit, y as f32 / height as f32);
        let mut pixel = mix(color(hue + 40., 0.55, 0.16), color(hue, 0.75, 0.62), v * 1.5);
        let sun = (u - width as f32 / unit * (0.3 + seed.fract() * 0.4))
            .hypot((v - 0.34) * height as f32 / unit);
        pixel = mix(pixel, color(hue + 25., 0.9, 0.82), ((0.17 - sun) * 90.).clamp(0., 1.));
        pixel = mix(pixel, color(hue + 25., 0.9, 0.75), 0.35 * (1. - sun / 0.6).max(0.));
        for layer in 0..5 {
            let depth = layer as f32 / 4.;
            let wave = |frequency: f32, shift: f32| ((u * frequency + shift) * 3.1).sin();
            let ridge = 0.5 + depth * 0.4
                - 0.055 * wave(1.3 + depth, seed * 3. + layer as f32 * 1.7)
                - 0.03 * wave(3.7, seed + layer as f32 * 2.3)
                - 0.012 * wave(11., seed * 5. + layer as f32);
            let hill = color(hue - 25. * depth, 0.5, 0.42 - depth * 0.35);
            pixel = mix(pixel, hill, (v - ridge) * height as f32);
        }
        Rgb(pixel.map(|channel| (channel * 255.) as u8))
    })
}

fn games(root: &Path, copy: usize) -> Vec<LibraryGame> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    [
        ("Vale de Âmbar", 28., 1840, true),
        ("Órbita Nove", 255., 612, false),
        ("Neve e Cinzas", 205., 95, false),
        ("Costa dos Ventos", 175., 2310, true),
        ("Cidade Submersa", 225., 430, false),
        ("Trilha do Lince", 95., 58, false),
        ("Relógio de Areia", 42., 1205, false),
        ("Faróis do Norte", 330., 305, true),
        ("Jardim de Vidro", 140., 77, false),
        ("Último Trem", 5., 940, false),
        ("Mar de Papel", 190., 20, false),
        ("Oficina dos Sonhos", 285., 156, false),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (name, hue, minutes, favorite))| {
        let name = if copy == 0 { name.to_owned() } else { format!("{name} {}", copy + 1) };
        let directory = root.join("games").join(&name);
        std::fs::create_dir_all(&directory).unwrap();
        let picture = |file: &str, width, height| {
            let path = directory.join(file);
            landscape(hue, index as f32 * 0.37 + 0.2, width, height)
                .save(&path)
                .unwrap();
            path.to_string_lossy().into_owned()
        };
        let executable = directory.join("game.exe");
        std::fs::write(&executable, b"MZ").unwrap();
        LibraryGame {
            minutes,
            favorite,
            last_played: now - (index as u64 * 3 + 1) * 86_400,
            banner_url: Some(picture("banner.png", 1920, 620)),
            executable: Some(executable.to_string_lossy().into_owned()),
            directory: Some(directory.to_string_lossy().into_owned()),
            platform: Some("proton".into()),
            ..LibraryGame::from_info(GameInfo {
                name,
                path: directory.to_string_lossy().into_owned(),
                app_id: None,
                cover_url: Some(picture("cover.png", 600, 900)),
                launcher: "PeliGames".into(),
            })
        }
    })
    .collect()
}

fn volumes() -> Vec<Volume> {
    const GIB: u64 = 1 << 30;
    [
        ("Jogos", "ext4", 1863, "nvme1n1p1", true),
        ("Biblioteca", "btrfs", 931, "sda1", true),
        ("Arquivos", "ntfs", 3726, "sdb1", false),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (label, filesystem, size, device, startup))| {
        let path = format!("/mnt/{label}");
        serde_json::from_value(serde_json::json!({
            "id": device,
            "uuid": format!("00000000-0000-4000-8000-00000000000{index}"),
            "device": format!("/dev/{device}"),
            "label": label,
            "partition_name": label,
            "filesystem": filesystem,
            "size": size * GIB,
            "mounts": if startup { vec![path.clone()] } else { vec![] },
            "mount_at_startup": startup,
            "configured_path": if startup { path } else { String::new() },
        }))
        .unwrap()
    })
    .collect()
}

fn room(id: &str, name: &str, topic: &str, voice: bool) -> RoomSyncDelta {
    RoomSyncDelta {
        room_id: id.into(),
        name: Some(name.into()),
        topic: Some(topic.into()),
        room_type: Some(voice.then(|| "org.matrix.msc3417.call".into())),
        encrypted: false,
        space_children: HashMap::new(),
        power_levels: None,
        create_event: None,
        state_events: vec![],
        timeline_events: vec![],
        timeline_prev_batch: None,
        display_names: HashMap::new(),
        joined_users: vec![],
        left_users: vec![],
        call_members_updates: HashMap::new(),
        typing_users: None,
        unread_count: Some(0),
        highlight_count: Some(0),
        mention_alerts: vec![],
    }
}

pub(crate) fn conversation() -> SyncResult {
    let user = |name: &str| format!("@{name}:example.org");
    let people = [
        ("ana", "Ana", Some("Jogando Vale de Âmbar")),
        ("bruno", "Bruno", None),
        ("clara", "Clara", Some("Jogando Órbita Nove")),
        ("davi", "Davi", None),
        ("jogador", "Jogador", None),
    ];
    let messages = [
        ("ana", "Alguém já terminou o Vale de Âmbar?"),
        ("bruno", "Terminei ontem! Rodou liso com o Proton que você indicou."),
        ("clara", "Boa! Vou instalar hoje à noite."),
        ("davi", "Quem topa um cooperativo no sábado?"),
        ("jogador", "Eu topo. Pode ser depois das 20h?"),
        ("ana", "Fechado, criei o canal de voz para a gente."),
    ];
    let mut general = room(ROOM, "Pelicanux", "Conversa geral", false);
    general.display_names = people
        .iter()
        .map(|(id, name, _)| (user(id), name.to_string()))
        .collect();
    general.joined_users = people.iter().map(|(id, ..)| user(id)).collect();
    general.timeline_events = messages
        .iter()
        .enumerate()
        .map(|(index, (sender, body))| {
            TimelineItem::Message(ChatMessage {
                id: format!("$demo{index}"),
                sender: user(sender),
                ts: 1_790_000_000_000 + index as i64 * 240_000,
                msgtype: "m.text".into(),
                body: body.to_string(),
                edited: false,
                reply_to: None,
                url: None,
                thumbnail_url: None,
                mimetype: None,
                filename: None,
                size: None,
                game: None,
                more: vec![],
                reactions: BTreeMap::new(),
            })
        })
        .collect();
    SyncResult {
        next_batch: "demo".into(),
        filter_id: None,
        me: user("jogador"),
        presence: people
            .iter()
            .map(|(id, _, playing)| {
                (user(id), (MatrixPresence::Online, playing.map(str::to_owned)))
            })
            .collect(),
        ignored_users: Some(vec![]),
        joined: vec![
            general,
            room("!ajuda:example.org", "Ajuda", "Dúvidas sobre jogos no Linux", false),
            room("!capturas:example.org", "Capturas de tela", "", false),
            room("!voz:example.org", "Voz geral", "", true),
        ],
        friends: Default::default(),
        temporary: Default::default(),
        invited_rooms: vec![],
        left_rooms: vec![],
    }
}

/// Connects the made-up account to `conversation`.
pub(crate) fn converse(shell: &mut Shell, conversation: SyncResult) {
    let card = &mut shell.connections.cards[Service::Matrix.index()];
    card.connected = true;
    card.name = Some("@jogador:example.org".into());
    shell.community.apply_sync_result(conversation);
    if let Some(room) = shell.community.channels.rooms.get_mut(ROOM) {
        room.info.can_send = true;
    }
}

#[test]
#[ignore = "writes the pictures of the tour in assets/welcome"]
fn write_the_pictures() {
    let mut studio = Studio::new(1);
    studio.capture("library");

    studio.change(|shell, cx| shell.navigate(Route::AddonHub, cx));
    studio.capture("addon-hub");

    for (page, name) in [
        (SettingsPage::Storage, "storage"),
        (SettingsPage::Interface, "themes"),
    ] {
        studio.change(|shell, cx| shell.activate_navigation(NavDestination::Settings(page), cx));
        studio.capture(name);
    }

    studio.change(|shell, cx| {
        shell.activate_navigation(NavDestination::Settings(SettingsPage::Tools), cx);
        shell.maintenance.show_appimage();
    });
    studio.capture("appimage-settings");

    studio.change(|shell, _| {
        converse(shell, conversation());
        shell.route = Route::Community;
    });
    studio.capture("community");

    studio.change(|shell, cx| {
        shell.navigate(Route::Library, cx);
        shell.library_open(0, cx);
    });
    studio.settle();
    click(&mut studio.cx, "details-home-Options");
    studio.capture("game-details");
}
