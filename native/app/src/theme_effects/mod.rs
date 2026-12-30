//! Animated surfaces of the exclusive themes in one window: the background behind the interface,
//! the retro screen above it and the reveal of a newly chosen theme.
//!
//! Each animation frame replaces the pixels of an image that is already on screen, so the interface
//! is neither laid out nor painted again. See `Window::update_image`.
mod animation;
mod crt;
mod reveal;
#[cfg(all(test, feature = "ui-tests"))]
mod tests;

use crate::widgets::palette;
use animation::{Animation, Frame};
use gpui::{prelude::*, *};
use peligames_desktop::{
    interface::{self, InterfaceTheme},
    neon_wave::{Session, Status},
};
use peligames_scene::{digital_rain::Glyph, neon_wave};
use std::{
    cell::Cell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

pub use crt::Screen as RetroScreen;

/// Without a frame for this long, the window is minimized or covered.
const HIDDEN_AFTER: Duration = Duration::from_secs(1);
const HIDDEN_CHECK: Duration = Duration::from_millis(250);

/// How Neon Wave reacts: the saved preferences and the color of the synced lights.
#[derive(Clone, Default, PartialEq)]
pub struct Reaction {
    pub preferences: interface::NeonWave,
    pub lights: Option<[u8; 3]>,
}

/// What Neon Wave is doing with the sound of the computer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Audio {
    #[default]
    Off,
    Paused,
    Connecting,
    Listening,
    Unavailable(String),
}

/// What the window has to show; a change restarts the animation.
#[derive(Clone, Copy, PartialEq)]
struct Scene {
    theme: InterfaceTheme,
    /// Reduced motion: a single still image.
    still: bool,
}

pub struct ThemeEffects {
    scene: Scene,
    reaction: Reaction,
    background: Option<Arc<RenderImage>>,
    /// Absent while the background thread is drawing the next frame.
    animation: Option<Animation>,
    last_frame: Instant,
    glyphs: Arc<[Glyph]>,
    /// The image stays as it is, for a game to have the computer for itself.
    paused: bool,
    visibility: Visibility,
    task: Option<Task<()>>,
    session: Option<Session>,
    audio: Audio,
    crt: RetroScreen,
    reveal: Option<reveal::Reveal>,
}

/// Compositors stop asking for frames while a window cannot be seen.
#[derive(Clone)]
struct Visibility {
    waiting: Rc<Cell<bool>>,
    last_frame: Rc<Cell<Instant>>,
}

impl Visibility {
    fn new() -> Self {
        Self {
            waiting: Rc::new(Cell::new(false)),
            last_frame: Rc::new(Cell::new(Instant::now())),
        }
    }

    fn check(&self, window: &Window) -> bool {
        if self.waiting.get() {
            return self.last_frame.get().elapsed() < HIDDEN_AFTER;
        }
        self.waiting.set(true);
        self.last_frame.set(Instant::now());
        let Self {
            waiting,
            last_frame,
        } = self.clone();
        window.on_next_frame(move |_, _| {
            waiting.set(false);
            last_frame.set(Instant::now());
        });
        true
    }
}

impl ThemeEffects {
    pub fn new() -> Self {
        Self {
            scene: Scene {
                theme: InterfaceTheme::Standard,
                still: false,
            },
            reaction: Reaction::default(),
            background: None,
            animation: None,
            last_frame: Instant::now(),
            glyphs: Arc::from([]),
            paused: false,
            visibility: Visibility::new(),
            task: None,
            session: None,
            audio: Audio::Off,
            crt: RetroScreen::default(),
            reveal: None,
        }
    }

    /// Follows the active palette and the window size. Call it whenever the window renders.
    pub fn sync(
        &mut self,
        reaction: Reaction,
        paused: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.paused = paused;
        self.finish_reveal(window);
        self.crt.prepare(window, cx);
        let colors = palette(cx);
        let scene = Scene {
            theme: colors.theme,
            still: colors.performance,
        };
        let viewport = viewport(window);
        let outdated = scene.still
            && (reaction != self.reaction
                || self.animation.as_ref().is_some_and(|animation| {
                    animation::image_size(scene.theme, viewport) != Some(animation.size())
                }));
        let audio_chosen = reaction.preferences.audio != self.reaction.preferences.audio;
        self.reaction = reaction;
        if scene == self.scene && !outdated {
            if audio_chosen {
                self.follow_audio(true);
            }
            return;
        }
        let kept = scene.theme == self.scene.theme;
        self.scene = scene;
        self.task = None;
        if !kept {
            self.animation = None;
            if let Some(image) = self.background.take() {
                let _ = window.drop_image(image);
            }
        }
        self.follow_audio(true);
        if scene.theme != InterfaceTheme::Standard {
            self.start(window, cx);
        }
    }

    /// Connects or disconnects the audio monitor. Returns whether its state changed.
    fn follow_audio(&mut self, visible: bool) -> bool {
        let Scene { theme, still } = self.scene;
        let paused = still || !visible;
        let wanted = theme == InterfaceTheme::NeonWave && self.reaction.preferences.audio;
        if !wanted || paused {
            self.session = None;
        } else if self.session.is_none() && !cfg!(test) {
            self.session = Some(Session::start());
        }
        let audio = if theme == InterfaceTheme::NeonWave && paused {
            Audio::Paused
        } else if !wanted {
            Audio::Off
        } else {
            match self.session.as_ref().map(Session::status) {
                None | Some(Status::Connecting) => Audio::Connecting,
                Some(Status::Listening) => Audio::Listening,
                Some(Status::Unavailable(error)) => Audio::Unavailable(error),
            }
        };
        let changed = audio != self.audio;
        self.audio = audio;
        changed
    }

    pub fn audio(&self) -> &Audio {
        &self.audio
    }

    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.task = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                let started = Instant::now();
                let Ok(frame) = this.update_in(cx, |this, window, cx| this.next_frame(window, cx))
                else {
                    break;
                };
                let pause = if let Some((frame, previous)) = frame {
                    let animation = cx
                        .background_executor()
                        .spawn(async move { frame.draw(previous) })
                        .await;
                    let Ok(Some(interval)) = this.update_in(cx, |this, window, cx| {
                        this.show(animation, window, cx);
                        (!this.scene.still).then(|| animation::interval(this.scene.theme))
                    }) else {
                        break;
                    };
                    interval.saturating_sub(started.elapsed())
                } else {
                    HIDDEN_CHECK
                };
                cx.background_executor().timer(pause).await;
            }
        }));
    }

    /// The next frame and the image it continues, or `None` while nobody can see it.
    fn next_frame(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(Frame, Option<Animation>)> {
        // The first image is drawn even with a game open.
        let paused = self.paused && self.background.is_some();
        let visible = !paused && self.visibility.check(window);
        if self.follow_audio(visible) {
            cx.notify();
        }
        if !visible {
            return None;
        }
        let Scene { theme, still } = self.scene;
        if theme == InterfaceTheme::Hackerman && self.glyphs.is_empty() {
            self.glyphs = animation::rain_glyphs(window);
        }
        let elapsed = self.last_frame.elapsed();
        self.last_frame = Instant::now();
        let Reaction {
            preferences,
            lights,
        } = &self.reaction;
        let frame = Frame {
            theme,
            viewport: viewport(window),
            elapsed,
            still,
            wave: neon_wave::Input {
                intensity: preferences.intensity as f32 / 100.,
                reaction: preferences.reaction as f32 / 100.,
                levels: self.session.as_ref().map_or([0.; 3], Session::levels),
                tint: lights.map(interface::display_rgb),
            },
            glyphs: self.glyphs.clone(),
            hour: crate::widgets::clock::hour(),
        };
        Some((frame, self.animation.take()))
    }

    fn show(&mut self, animation: Option<Animation>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(animation) = animation else {
            return;
        };
        let (width, height) = animation.size();
        let shown = self.background.as_ref().is_some_and(|image| {
            image.size(0) == size(width.into(), height.into())
                && (!animation.changed() || window.update_image(image, 0, animation.pixels()))
        });
        if !shown {
            let image = image::RgbaImage::from_raw(width, height, animation.pixels().to_vec())
                .map(|pixels| Arc::new(RenderImage::new([image::Frame::new(pixels)])));
            if let Some(old) = std::mem::replace(&mut self.background, image) {
                let _ = window.drop_image(old);
            }
            cx.notify();
        }
        self.animation = Some(animation);
    }

    /// The animated image under the veil that keeps the interface legible.
    /// `None` when the theme has no background of its own.
    pub fn background(&self, radius: f32, cx: &App) -> Option<impl IntoElement + use<>> {
        let veil = palette(cx).veil?;
        let corners = Corners::all(cx.limit_corner(px(radius)));
        let image = self.background.clone();
        Some(
            div()
                .debug_selector(|| "theme-background".into())
                .absolute()
                .inset_0()
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            if let Some(image) = image {
                                let _ = window.paint_image(bounds, corners, image, 0, false);
                            }
                            window.paint_quad(fill(bounds, veil).corner_radii(corners));
                        },
                    )
                    .size_full(),
                ),
        )
    }

    /// The retro screen of Hackerman. It takes no pointer events.
    pub fn screen(&self, scanlines: bool) -> Option<impl IntoElement + use<>> {
        self.crt.layer(scanlines)
    }
}

fn viewport(window: &Window) -> (f32, f32) {
    let size = window.viewport_size();
    (size.width.into(), size.height.into())
}
