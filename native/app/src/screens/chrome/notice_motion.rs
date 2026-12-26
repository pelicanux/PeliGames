use super::{Duration, Instant, Notice};

pub(super) const PANEL_TIME: Duration = Duration::from_millis(240);
pub(super) const TOAST_TIME: Duration = Duration::from_millis(270);
const ROW_TIME: Duration = Duration::from_millis(200);

pub(super) fn progress(start: Instant, now: Instant, duration: Duration) -> f32 {
    (now.saturating_duration_since(start).as_secs_f32() / duration.as_secs_f32()).min(1.)
}

pub(super) fn ease_out(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}

#[derive(Default)]
pub(super) struct Motion {
    open: bool,
    panel: Option<(Instant, f32)>,
    pub(super) toast_enter: Option<(String, Instant)>,
    pub(super) toast_exit: Option<(Notice, Instant)>,
    pub(super) rows: Vec<LeavingRow>,
    pub(super) swipe: Option<Swipe>,
}

impl Motion {
    pub(super) fn panel_frame(&mut self, open: bool, reduced: bool, now: Instant) -> (f32, bool) {
        let sample = |goal, motion: Option<(Instant, f32)>| {
            motion.map_or((goal, false), |(start, from)| {
                let t = progress(start, now, PANEL_TIME);
                (from + (goal - from) * ease_out(t), t < 1.)
            })
        };
        if reduced {
            self.panel = None;
        } else if open != self.open {
            let (current, _) = sample(u8::from(self.open) as f32, self.panel);
            self.panel = Some((now, current));
        }
        self.open = open;
        let frame = sample(u8::from(open) as f32, self.panel);
        if !frame.1 {
            self.panel = None;
        }
        frame
    }
}

pub(super) struct LeavingRow {
    pub(super) notice: Notice,
    pub(super) index: usize,
    pub(super) start: Instant,
    pub(super) initial_x: f32,
    pub(super) direction: f32,
}

impl LeavingRow {
    pub(super) fn fraction(&self, now: Instant) -> f32 {
        progress(self.start, now, ROW_TIME)
    }
}

pub(super) struct Swipe {
    pub(super) id: String,
    pub(super) start: f32,
    pub(super) offset: f32,
}
