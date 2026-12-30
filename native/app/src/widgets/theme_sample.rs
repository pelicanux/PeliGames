//! The pictures of the themes: their backgrounds, cached by their actual layout size, and what
//! is written over them.
use super::{artwork::artwork, palette, typography};
use gpui::{prelude::*, *};
use peligames_desktop::interface::InterfaceTheme;
use peligames_scene::{game_pad::GamePad, pixel_valley::PixelValley, retro_stripes::RetroStripes};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc, sync::Arc};
/// How many sizes of a theme are kept, as it may be shown in more than one place.
const SIZES: usize = 3;
type Key = (&'static str, u32, u32);
#[derive(Clone, Default)]
pub struct Samples(Rc<RefCell<BTreeMap<Key, Arc<RenderImage>>>>);
fn over(base: [f32; 3], color: [f32; 3], alpha: f32) -> [f32; 3] {
    std::array::from_fn(|i| base[i] * (1. - alpha) + color[i] * alpha)
}
fn ellipse(x: f32, y: f32, w: f32, h: f32, cx: f32, cy: f32) -> f32 {
    let rx = cx.max(1. - cx) * w * 2_f32.sqrt();
    let ry = cy.max(1. - cy).abs() * h * 2_f32.sqrt();
    ((x - cx * w) / rx).hypot((y - cy * h) / ry)
}
fn render(key: Key) -> Arc<RenderImage> {
    let (theme, w, h) = key;
    if theme == "pixel-valley" {
        return valley(w as f32, h as f32);
    }
    if theme == "cartridge" {
        let stripes = RetroStripes::new(w, h);
        return picture(w, h, stripes.pixels().to_vec());
    }
    if theme == "sixteen-bits" {
        return picture(w, h, GamePad::new(w, h).pixels().to_vec());
    }
    let mut pixels = image::RgbaImage::new(w, h);
    for (x, y, pixel) in pixels.enumerate_pixels_mut() {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let (width, height) = (w as f32, h as f32);
        let color = if theme == "hackerman" {
            let stripe = (height - y).rem_euclid(4.);
            let alpha = 0.06 * (stripe - 3.).clamp(0., 1.);
            let below = over([6., 15., 10.], [68., 181., 97.], alpha);
            over(
                below,
                [39., 126., 67.],
                0.2 * (1. - ellipse(x, y, width, height, 0.5, 1.2) / 0.75).clamp(0., 1.),
            )
        } else {
            let blue = (1. - ellipse(x, y, width, height, 0.8, 0.3) / 0.7).clamp(0., 1.);
            let pink = (1. - ellipse(x, y, width, height, 0.2, 0.7) / 0.65).clamp(0., 1.);
            over(
                over([20., 21., 47.], [20., 111., 136.], blue),
                [125., 32., 109.],
                pink,
            )
        };
        *pixel = image::Rgba([
            color[2].round() as u8,
            color[1].round() as u8,
            color[0].round() as u8,
            255,
        ]);
    }
    Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
        pixels
    )]))
}
/// The whole valley in the size of a card, in the middle of the morning.
fn valley(width: f32, height: f32) -> Arc<RenderImage> {
    let (width, height) = PixelValley::size_for(width * 2.5, height * 2.5);
    let pixels = PixelValley::new(width, height, 10.).pixels().to_vec();
    picture(width, height, pixels)
}
fn picture(width: u32, height: u32, pixels: Vec<u8>) -> Arc<RenderImage> {
    let frame = image::RgbaImage::from_raw(width, height, pixels).unwrap_or_default();
    Arc::new(RenderImage::new([image::Frame::new(frame)]))
}
/// The sizes of what is written over the picture of a theme.
#[derive(Clone, Copy)]
pub struct Lettering {
    /// For a small card.
    pub small: bool,
    pub scale: f32,
    pub logo: f32,
}

impl Samples {
    /// The background of a theme, filling its parent.
    pub fn scene(&self, theme: InterfaceTheme) -> AnyElement {
        let id = match theme {
            InterfaceTheme::Standard => {
                return div()
                    .absolute()
                    .inset_0()
                    .bg(linear_gradient(
                        125.,
                        linear_color_stop(rgb(0x0b101e), 0.),
                        linear_color_stop(rgb(0x182b48), 1.),
                    ))
                    .into_any_element();
            }
            InterfaceTheme::Hackerman => "hackerman",
            InterfaceTheme::NeonWave => "neon-wave",
            InterfaceTheme::PixelValley => "pixel-valley",
            InterfaceTheme::Cartridge => "cartridge",
            InterfaceTheme::SixteenBits => "sixteen-bits",
        };
        self.layer(id).into_any_element()
    }

    /// The card of a theme: its background with its name written in its own way.
    pub fn face(&self, theme: InterfaceTheme, lettering: Lettering, cx: &App) -> Div {
        let Lettering { small, scale, logo } = lettering;
        let face = div()
            .relative()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(self.scene(theme));
        match theme {
            InterfaceTheme::Standard => face
                .gap(px(8.))
                .child(artwork("peligames.svg").size(px(logo)))
                .child(
                    div()
                        .font_family(typography::RETRO)
                        .flex()
                        .text_size(px(if small { 24. } else { 30. } * scale))
                        .text_color(rgb(0xffffff))
                        .child("Peli")
                        .child(div().text_color(rgb(palette(cx).accent)).child("Games")),
                ),
            InterfaceTheme::Hackerman => {
                let (size, spacing) = if small { (20., 1.) } else { (24., 3.) };
                face.font_family(typography::RETRO)
                    .text_size(px(size * scale))
                    .text_color(rgb(0x81b993))
                    .child(typography::spaced(">_ HACKERMAN", spacing))
            }
            InterfaceTheme::NeonWave => {
                let (size, spacing, note) =
                    if small { (13., 0.08, 16.) } else { (17., 0.15, 24.) };
                face.gap(px(size * 0.4 * scale))
                    .text_color(rgb(0xf3dbff))
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(size * scale))
                    .child(typography::spaced("NEON WAVE", size * spacing * scale))
                    .child(
                        div()
                            .text_size(px(note * scale))
                            .text_color(rgb(0x79d8e9))
                            .child("♫"),
                    )
            }
            InterfaceTheme::PixelValley
            | InterfaceTheme::Cartridge
            | InterfaceTheme::SixteenBits => face,
        }
    }

    fn layer(&self, theme: &'static str) -> impl IntoElement {
        let cache = self.0.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let key = (
                    theme,
                    f32::from(bounds.size.width).ceil().max(1.) as u32,
                    f32::from(bounds.size.height).ceil().max(1.) as u32,
                );
                let mut cache = cache.borrow_mut();
                if !cache.contains_key(&key) {
                    let old: Vec<_> = cache.keys().filter(|key| key.0 == theme).copied().collect();
                    let crowded = old.len() >= SIZES;
                    for key in old.into_iter().take_while(|_| crowded) {
                        if let Some(image) = cache.remove(&key) {
                            let _ = window.drop_image(image);
                        }
                    }
                    cache.insert(key, render(key));
                }
                let _ = window.paint_image(
                    bounds,
                    Corners::all(px(10.)),
                    cache[&key].clone(),
                    0,
                    false,
                );
            },
        )
        .absolute()
        .size_full()
        .top_0()
        .left_0()
    }
}
