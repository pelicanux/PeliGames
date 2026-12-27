//! Lets tests ask what a frame paints at a point without a GPU.
use super::*;

/// Whether the point is inside the rounded shape, ignoring antialiasing.
fn covers(
    bounds: &Bounds<ScaledPixels>,
    radii: &Corners<ScaledPixels>,
    position: Point<ScaledPixels>,
) -> bool {
    if !bounds.contains(&position) {
        return false;
    }
    let (x, y) = (
        (position.x - bounds.origin.x).0,
        (position.y - bounds.origin.y).0,
    );
    let (width, height) = (bounds.size.width.0, bounds.size.height.0);
    let radius = match (x < width / 2., y < height / 2.) {
        (true, true) => radii.top_left,
        (false, true) => radii.top_right,
        (false, false) => radii.bottom_right,
        (true, false) => radii.bottom_left,
    }
    .0;
    let from_center = |inset: f32| (radius - inset).max(0.);
    from_center(x.min(width - x)).hypot(from_center(y.min(height - y))) <= radius
}

fn clipped_in(
    mask: &ContentMask<ScaledPixels>,
    clip: &CornerClip<ScaledPixels>,
    position: Point<ScaledPixels>,
) -> bool {
    mask.bounds.contains(&position)
        && (clip.corner_radii == Corners::default()
            || covers(&clip.bounds, &clip.corner_radii, position))
}

impl Quad {
    fn paints(&self, position: Point<ScaledPixels>) -> bool {
        let Quad {
            bounds,
            border_widths: border,
            ..
        } = self;
        let on_border = !self.border_color.is_transparent()
            && (position.x < bounds.left() + border.left
                || position.x >= bounds.right() - border.right
                || position.y < bounds.top() + border.top
                || position.y >= bounds.bottom() - border.bottom);
        (on_border || !self.background.is_transparent())
            && covers(bounds, &self.corner_radii, position)
    }
}

impl Scene {
    pub(crate) fn painted_at(&self, position: Point<ScaledPixels>) -> Vec<&'static str> {
        let square = Corners::default();
        let mut painted = Vec::new();
        for quad in &self.quads {
            if clipped_in(&quad.content_mask, &quad.corner_clip, position) && quad.paints(position)
            {
                painted.push("quad");
            }
        }
        for blur in &self.backdrops {
            if clipped_in(&blur.content_mask, &blur.corner_clip, position)
                && covers(&blur.bounds, &blur.corner_radii, position)
            {
                painted.push("backdrop");
            }
        }
        for shadow in &self.shadows {
            let reach = shadow.bounds.dilate(shadow.blur_radius * 3.);
            if clipped_in(&shadow.content_mask, &shadow.corner_clip, position)
                && reach.contains(&position)
            {
                painted.push("shadow");
            }
        }
        for sprite in &self.polychrome_sprites {
            if clipped_in(&sprite.content_mask, &sprite.corner_clip, position)
                && sprite.bounds.contains(&position)
                && covers(&sprite.rounded_clip_bounds, &sprite.corner_radii, position)
            {
                painted.push("image");
            }
        }
        for sprite in &self.monochrome_sprites {
            if clipped_in(&sprite.content_mask, &sprite.corner_clip, position)
                && covers(&sprite.bounds, &square, position)
            {
                painted.push("glyph");
            }
        }
        for underline in &self.underlines {
            if clipped_in(&underline.content_mask, &underline.corner_clip, position)
                && covers(&underline.bounds, &square, position)
            {
                painted.push("underline");
            }
        }
        for path in &self.paths {
            if clipped_in(&path.content_mask, &path.corner_clip, position)
                && covers(&path.bounds, &square, position)
            {
                painted.push("path");
            }
        }
        painted
    }
}
