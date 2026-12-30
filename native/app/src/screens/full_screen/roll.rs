//! A list that scrolls only as much as it takes to show what is in focus.
use crate::widgets::focus_nav::Target;
use gpui::{ScrollHandle, SharedString, point, px};

#[derive(Default)]
pub(super) struct Roll {
    pub scroll: ScrollHandle,
    followed: Option<SharedString>,
}

impl Roll {
    /// Shows `target` in a list `view` high, leaving the wheel alone while the focus stays.
    pub fn follow(&mut self, target: Option<&Target>, view: f32) {
        let Some(target) = target.filter(|target| self.followed.as_ref() != Some(&target.id))
        else {
            return;
        };
        let (top, bottom) = (f32::from(target.area.top()), f32::from(target.area.bottom()));
        let height = f32::from(target.area.size.height);
        // Part of what is beside it, as long as all of it fits.
        let margin = (height / 2.).min((view - height) / 2.).max(0.);
        let offset = -f32::from(self.scroll.offset().y);
        let offset = offset.min(top - margin).max(bottom + margin - view).max(0.);
        self.scroll.set_offset(point(px(0.), px(-offset)));
        self.followed = Some(target.id.clone());
    }

    /// Takes the focus as shown where it is.
    pub fn leave(&mut self, target: &Target) {
        self.followed = Some(target.id.clone());
    }

    pub fn forget(&mut self) {
        self.followed = None;
    }
}
