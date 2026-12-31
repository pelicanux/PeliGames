//! Independent cover rendering. GUI types and application services stay outside.
pub mod digital_rain;
pub mod game_pad;
mod generic;
pub mod member_art;
pub mod neon_wave;
mod paint;
pub mod pixel_valley;
mod renderer;
pub mod retro_stripes;
pub use generic::{CoverLabel, GenericArt, LABEL_INSET};
pub use renderer::{CoverAppearance, CoverArt, CoverFinish, CoverOverlay, CoverPlatform, CoverRenderer, Frame};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};

type CoverCacheMap = HashMap<PathBuf, (u32, u32, Arc<Vec<u8>>)>;

fn cover_cache() -> &'static Mutex<CoverCacheMap> {
    static CACHE: OnceLock<Mutex<CoverCacheMap>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Shares pre-cropped RGBA cover bytes from the 2D library loader so 3D hover
/// never has to re-open, decode, or resize the image from disk on the CPU.
pub fn store_cached_cover(path: PathBuf, width: u32, height: u32, rgba: Vec<u8>) {
    if let Ok(mut cache) = cover_cache().lock() {
        if cache.len() >= 64 && !cache.contains_key(&path) {
            cache.clear();
        }
        cache.insert(path, (width, height, Arc::new(rgba)));
    }
}

pub(crate) fn load_cached_cover(path: &Path) -> Option<(u32, u32, Arc<Vec<u8>>)> {
    cover_cache().lock().ok()?.get(path).cloned()
}

/// Fraction of the card dimensions added on each side of the rendered canvas so
/// the 1.04x scaled, 3D-tilted card and its accent glow never clip or inset.
pub const BLEED_MARGIN: f32 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverPose {
    pub horizontal: f32,
    pub vertical: f32,
    pub scale: f32,
    pub hover: f32,
}
impl Default for CoverPose {
    fn default() -> Self {
        Self {
            horizontal: 0.,
            vertical: 0.,
            scale: 1.,
            hover: 0.,
        }
    }
}
impl CoverPose {
    pub fn from_pointer(x: f32, y: f32) -> Self {
        if !x.is_finite() || !y.is_finite() {
            return Self::default();
        }
        Self {
            horizontal: x.clamp(-1., 1.) * 6_f32.to_radians(),
            vertical: y.clamp(-1., 1.) * 6_f32.to_radians(),
            scale: 1.04,
            hover: 1.,
        }
    }
    pub fn step_towards(self, target: Self, factor: f32) -> Self {
        let t = factor.clamp(0., 1.);
        Self {
            horizontal: self.horizontal + (target.horizontal - self.horizontal) * t,
            vertical: self.vertical + (target.vertical - self.vertical) * t,
            scale: self.scale + (target.scale - self.scale) * t,
            hover: self.hover + (target.hover - self.hover) * t,
        }
    }
    pub fn step_with_dt(self, target: Self, dt: f32, hovered: bool) -> Self {
        let dt = dt.clamp(0.004, 0.050);
        let (tilt_speed, zoom_speed) = if hovered { (15.0, 11.5) } else { (9.5, 8.5) };
        let tilt_alpha = 1.0 - (-dt * tilt_speed).exp();
        let zoom_alpha = 1.0 - (-dt * zoom_speed).exp();
        Self {
            horizontal: self.horizontal + (target.horizontal - self.horizontal) * tilt_alpha,
            vertical: self.vertical + (target.vertical - self.vertical) * tilt_alpha,
            scale: self.scale + (target.scale - self.scale) * zoom_alpha,
            hover: self.hover + (target.hover - self.hover) * zoom_alpha,
        }
    }
    pub fn is_near(self, target: Self) -> bool {
        (self.horizontal - target.horizontal).abs() < 0.0018
            && (self.vertical - target.vertical).abs() < 0.0018
            && (self.scale - target.scale).abs() < 0.0008
            && (self.hover - target.hover).abs() < 0.015
    }
    pub fn is_at_rest(self) -> bool {
        self.is_near(Self::default())
    }
    /// Screen-space displacement (dx, dy) of a card point (x_offset, y_offset)
    /// relative to the card center under the same 900px perspective and tilt.
    pub fn project_offset(self, x_offset: f32, y_offset: f32) -> (f32, f32) {
        let sx = (-self.vertical).sin();
        let cx = (-self.vertical).cos();
        let sy = self.horizontal.sin();
        let cy = self.horizontal.cos();
        let u = x_offset * self.scale;
        let v = y_offset * self.scale;
        let wx = u * cy + v * sy * sx;
        let wy = v * cx;
        let wz = -u * sy + v * cy * sx;
        let k = 900. / (900. - wz).max(1.);
        (wx * k - x_offset, wy * k - y_offset)
    }
}
// Radius is relative to the displayed cover, not to the fixed readback size.
fn corner_radius_pixels(fraction: f32, width: f32) -> f32 {
    if !fraction.is_finite() || !width.is_finite() || width <= 0. {
        return 0.;
    }
    fraction.clamp(0., 0.5) * width
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_pointer_does_not_poison_gpu_uniforms() {
        let p = CoverPose::from_pointer(f32::NAN, 1.);
        assert_eq!(p.horizontal, 0.);
        assert_eq!(p.vertical, 0.);
        assert_eq!(p.scale, 1.);
        assert_eq!(p.hover, 0.);
    }
    #[test]
    fn pointer_is_bounded_before_camera_rotation() {
        let p = CoverPose::from_pointer(100., -100.);
        assert_eq!(p.horizontal, 6_f32.to_radians());
        assert_eq!(p.vertical, -6_f32.to_radians());
        assert_eq!(p.scale, 1.04);
        assert_eq!(p.hover, 1.);
    }
    #[test]
    fn rest_pose_projects_zero_badge_offset_and_hover_scales_outward() {
        assert_eq!(CoverPose::default().project_offset(60., 90.), (0., 0.));
        let hovered = CoverPose {
            horizontal: 0.,
            vertical: 0.,
            scale: 1.04,
            hover: 1.,
        };
        let (dx, dy) = hovered.project_offset(50., 100.);
        assert!((dx - 2.).abs() < 0.001 && (dy - 4.).abs() < 0.001);
    }
    #[test]
    fn rounding_preserves_displayed_radius_across_readback_sizes() {
        for (width, scale) in [(150., 1.), (230., 1.5), (120., 0.75)] {
            let radius = 16. * scale - 1.;
            let fraction = radius / width;
            for target in [256., 512.] {
                let rendered = corner_radius_pixels(fraction, target);
                assert!((rendered * width / target - radius).abs() < 0.0001);
            }
        }
        assert_eq!(corner_radius_pixels(f32::NAN, 256.), 0.);
        assert_eq!(corner_radius_pixels(-1., 256.), 0.);
    }
    #[test]
    fn shader_is_valid() {
        let source = include_str!("cover.wgsl");
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
    }
}
