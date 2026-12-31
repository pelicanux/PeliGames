use super::*;
use std::time::{Duration, Instant};

const OPEN_DURATION: Duration = Duration::from_millis(260);
const CLOSE_DURATION: Duration = Duration::from_millis(450);

pub(super) enum Motion {
    Opening(Instant),
    Closing { started: Instant, from: f32 },
}

impl Motion {
    fn progress(&self) -> f32 {
        let (started, duration) = match self {
            Self::Opening(started) => (started, OPEN_DURATION),
            Self::Closing { started, .. } => (started, CLOSE_DURATION),
        };
        let t = (started.elapsed().as_secs_f32() / duration.as_secs_f32()).min(1.);
        match self {
            Self::Opening(_) => 1. - (1. - t).powi(3),
            Self::Closing { from, .. } => from * (1. - t * t * (3. - 2. * t)),
        }
    }
}

impl Shell {
    /// `action` is there when it was already chosen.
    pub(crate) fn open_installation_panel(&mut self, action: Option<Action>) {
        self.installation_layout.action = action;
        self.installation_layout.focus_requested = true;
        self.installation_layout.journey = Default::default();
        self.installation_layout.cover = Default::default();
        if !std::mem::take(&mut self.installation_layout.away) {
            self.installation_layout.shortcuts = Default::default();
        }
        self.installation_layout.panel_height.set(px(0.));
        self.installation_layout.motion =
            (!self.preferences.reduce_motion).then(|| Motion::Opening(Instant::now()));
        self.route = Route::Install;
    }

    pub(crate) fn installation_panel_closing(&self) -> bool {
        matches!(self.installation_layout.motion, Some(Motion::Closing { .. }))
    }

    pub(crate) fn leave_installation_panel(
        &mut self,
        cx: &mut Context<Self>,
        after: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        if self.installation_panel_closing() {
            return;
        }
        let from = self.installation_layout.motion.as_ref().map_or(1., Motion::progress);
        self.installation_proton_open = false;
        if self.preferences.reduce_motion || self.installation_layout.panel_height.get() <= px(0.) {
            self.installation_layout.motion = None;
            self.route = Route::Library;
            after(self, cx);
            return;
        }
        self.installation_layout.motion = Some(Motion::Closing { started: Instant::now(), from });
        cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(CLOSE_DURATION).await;
            let _ = shell.update(cx, |shell, cx| {
                shell.installation_layout.motion = None;
                shell.route = Route::Library;
                after(shell, cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn installation_reveal(
        &mut self,
        room: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let answers = self.installation_answers(cx);
        let still = self.preferences.reduce_motion;
        self.installation_layout.journey.answer(answers, still);
        if self.installation_layout.journey.is_moving() {
            window.request_animation_frame();
        }
        self.move_installation_cover(window, cx);
        let closing = self.installation_panel_closing();
        let progress = if self.preferences.reduce_motion {
            if closing { 0. } else { 1. }
        } else {
            self.installation_layout.motion.as_ref().map_or(1., Motion::progress)
        };
        let height = self.installation_layout.panel_height.clone();
        let entity = cx.entity_id();
        let animating = if closing { progress > 0. } else { progress < 1. };
        if !self.preferences.reduce_motion && animating {
            window.request_animation_frame();
        }
        if progress >= 1. && !closing {
            self.installation_layout.motion = None;
        }
        let panel = div()
            .relative()
            .top(px(24. * (1. - progress)))
            .w_full()
            .flex_shrink_0()
            .opacity(progress)
            .child(self.installation_panel(room, cx));

        div()
            .relative()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .mb(px(20. * progress))
            .when(progress < 1., |d| d.h(height.get() * progress).overflow_hidden())
            .on_children_prepainted(move |children, _, cx| {
                if let Some(bounds) = children.first()
                    && height.replace(bounds.size.height) != bounds.size.height
                {
                    cx.notify(entity);
                }
            })
            .id("installation-reveal")
            .child(panel)
            .when(closing, |d| {
                d.capture_key_down(|_, _, cx| cx.stop_propagation())
                    .child(div().absolute().inset_0().occlude())
            })
    }
}
