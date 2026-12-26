//! Placement from TooltipBubble.tsx, independent of a window/rendering engine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
pub fn position(
    anchor: Rect,
    hint: [f32; 2],
    viewport: [f32; 2],
    titlebar_bottom: f32,
) -> [f32; 2] {
    let margin = 8.;
    let min_top = titlebar_bottom + margin;
    let above = anchor.y - hint[1] - margin;
    [
        (anchor.x + anchor.width - hint[0])
            .min(viewport[0] - hint[0] - margin)
            .max(margin),
        (if above >= min_top {
            above
        } else {
            anchor.y + anchor.height + margin
        })
        .min(viewport[1] - hint[1] - margin)
        .max(min_top),
    ]
}
#[derive(Default)]
pub struct Visibility {
    pub key: Option<String>,
    pub visible: bool,
    dismissed: bool,
    revision: u64,
}
impl Visibility {
    pub fn enter(&mut self, key: &str, immediate: bool) -> Option<u64> {
        if self.key.as_deref() == Some(key) {
            return None;
        }
        self.revision = self.revision.wrapping_add(1);
        self.key = Some(key.into());
        self.dismissed = false;
        self.visible = immediate;
        Some(self.revision)
    }
    pub fn show(&mut self, revision: u64) {
        if revision == self.revision && self.key.is_some() && !self.dismissed {
            self.visible = true;
        }
    }
    pub fn dismiss(&mut self) {
        self.visible = false;
        self.dismissed = true;
    }
    pub fn close(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.key = None;
        self.visible = false;
        self.dismissed = false;
    }
    pub fn leave(&mut self, key: &str) {
        if self.key.as_deref() == Some(key) {
            self.close();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delayed_tooltip_cannot_return_after_dismissal_or_target_change() {
        let mut state = Visibility::default();
        let old = state.enter("library", false).unwrap();
        assert!(!state.visible);
        state.dismiss();
        state.show(old);
        assert!(!state.visible);
        assert_eq!(state.enter("library", false), None);
        let new = state.enter("install", false).unwrap();
        state.show(old);
        assert!(!state.visible);
        state.show(new);
        assert!(state.visible);
        state.leave("library");
        assert!(state.visible);
        state.leave("install");
        assert!(!state.visible);
    }
    #[test]
    fn keyboard_focus_is_immediate_and_close_cancels_pending_show() {
        let mut state = Visibility::default();
        state.enter("library", true);
        assert!(state.visible);
        let token = state.enter("install", false).unwrap();
        state.close();
        state.show(token);
        assert!(!state.visible);
    }
    #[test]
    fn positioning_uses_titlebar_safe_area_and_clamps_horizontal_edges() {
        let top = position(
            Rect {
                x: 12.,
                y: 46.,
                width: 51.,
                height: 55.,
            },
            [150., 40.],
            [800., 600.],
            44.,
        );
        assert_eq!(top, [8., 109.]);
        let bottom = position(
            Rect {
                x: 740.,
                y: 540.,
                width: 51.,
                height: 55.,
            },
            [100., 40.],
            [800., 600.],
            44.,
        );
        assert_eq!(bottom, [691., 492.]);
        let offscreen = position(
            Rect {
                x: 900.,
                y: 700.,
                width: 51.,
                height: 55.,
            },
            [150., 40.],
            [800., 600.],
            44.,
        );
        assert_eq!(offscreen, [642., 552.]);
    }
}
