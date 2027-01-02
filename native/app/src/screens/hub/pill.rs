//! The foot of a card: what the add-on needs next, said on the left and done by the pill.
use super::*;
use super::queue::Job;
use crate::widgets::{icons::loading_ring, typography};

/// One at a time, in the order in which they matter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// Downloading or waiting for it, which can be given up.
    Queued(Job),
    /// Any other operation.
    Working,
    Update { from: String, to: String },
    Enable,
    Configure,
    /// In use, with nothing to set up here.
    Ready,
    Install { bytes: u64 },
    Unavailable,
}

impl Step {
    pub fn of(status: &Status, work: Option<Self>) -> Self {
        if let Some(work) = work {
            return work;
        }
        match (&status.installed, &status.update, status.download_bytes) {
            (Some(from), Some(to), _) => Self::Update {
                from: from.clone(),
                to: to.clone(),
            },
            (Some(_), None, _) if !status.enabled => Self::Enable,
            (Some(_), None, _) if status.configurable => Self::Configure,
            (Some(_), None, _) => Self::Ready,
            (None, _, Some(bytes)) => Self::Install { bytes },
            (None, _, None) => Self::Unavailable,
        }
    }
}

const GAP: f32 = 10.;
const STATE_TEXT: f32 = 11.;

/// The narrowest pill, which is also the one of the shortest labels.
fn pill_width(featured: bool) -> f32 {
    if featured { 104. } else { 92. }
}

#[derive(Clone, Copy)]
enum Fill {
    /// The step the store recommends.
    Solid,
    Tonal,
    Neutral,
    Outline,
}

impl State {
    /// Whether the card fades while an operation runs. The one of the operation has to stay legible.
    pub(super) fn fades(&self, id: &str) -> bool {
        self.busy_id.as_deref() != Some(id)
    }

    /// What is being done to the add-on. Turning it on or off is shown by its switch, not as work.
    pub(super) fn work(&self, id: &str) -> Option<Step> {
        let other = self.busy_id.as_deref() == Some(id) && self.switching.is_none();
        self.queue.job(id).map(Step::Queued).or_else(|| other.then_some(Step::Working))
    }
}

impl Shell {
    pub(super) fn hub_card_foot(
        &mut self,
        id: &str,
        step: Step,
        status: &Status,
        featured: bool,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        // Where the installed add-ons are managed, the state of each one is its switch.
        let switch = self.hub.view == View::Installed && !matches!(step, Step::Queued(_) | Step::Working);
        let state = if switch {
            self.hub_card_switch(id, &step, status.enabled, cx).into_any_element()
        } else {
            let width = width - pill_width(featured) - GAP;
            self.hub_card_state(&step, status.enabled, width, cx).into_any_element()
        };
        let install = if featured { Fill::Solid } else { Fill::Tonal };
        // The update takes the pill, and what is on can still be set up.
        let settings = (switch
            && matches!(step, Step::Update { .. })
            && status.enabled
            && status.configurable)
            .then(|| self.hub_card_settings(id, cx));
        let pill = match step {
            Step::Update { .. } => Some(("update", Fill::Solid, Action::Install(vec![id.into()]))),
            Step::Enable if switch => None,
            Step::Enable => Some(("enable", Fill::Outline, Action::Enable(id.into(), true))),
            Step::Configure => Some(("configure", Fill::Neutral, Action::Configure(id.into()))),
            Step::Install { .. } => Some(("install", install, Action::Install(vec![id.into()]))),
            Step::Queued(_) | Step::Working | Step::Ready | Step::Unavailable => None,
        };
        let pill = pill.map(|(label, fill, action)| self.hub_pill(id, label, fill, featured, action, cx));
        let progress = match step {
            Step::Queued(job) => {
                let button = self.hub_job_button(format!("hub-card-job-{id}"), id, job, cx);
                Some(button.into_any_element())
            }
            Step::Working => Some(self.hub_card_working(id, cx).into_any_element()),
            _ => None,
        };
        div()
            .w_full()
            .min_h(px(32.))
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_between()
            .gap(px(GAP))
            .child(state)
            .children(settings)
            .children(pill)
            .children(progress)
    }

    fn hub_card_switch(
        &mut self,
        id: &str,
        step: &Step,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let now = self.animation_epoch.elapsed().as_secs_f64();
        let reduced = self.preferences.reduce_motion;
        let progress = self.hub.switches.sample(id, enabled, now, reduced);
        let update = match step {
            // The version in use is in the head of the card.
            Step::Update { to, .. } => Some(format!("→ v{to}")),
            _ => None,
        };
        let color = if update.is_some() { p.accent } else { p.muted };
        let text = update.unwrap_or_else(|| self.ht(if enabled { "enabled" } else { "disabled" }));
        let rail = SharedString::from(format!("hub-card-rail-{id}"));
        self.hub_base_control(
            format!("hub-card-enable-{id}"),
            String::new(),
            Action::Enable(id.into(), !enabled),
            false,
            cx,
        )
        .h(px(32.))
        .flex_1()
        .min_w_0()
        .px(px(4.))
        .ml(px(-5.))
        .justify_start()
        .border_color(transparent_black())
        .bg(transparent_black())
        .text_size(px(11.))
        .text_color(rgb(color))
        .child(toggle::moving_rail(cx, rail, progress, false))
        .child(div().flex_1().min_w_0().truncate().child(text))
    }

    fn hub_card_state(&self, step: &Step, enabled: bool, width: f32, cx: &App) -> Div {
        let p = palette(cx);
        let text = match step {
            Step::Queued(Job::Waiting) => String::new(),
            Step::Queued(Job::Running) if self.hub.queue.downloading() => self.ht("downloading"),
            Step::Queued(Job::Running) | Step::Working => self.ht("installing"),
            Step::Update { from, to } if enabled => format!("v{from} → v{to}"),
            Step::Update { from, to } => {
                let text = format!("{} · v{from} → v{to}", self.ht("disabled"));
                let (width, size) = (px(width), px(STATE_TEXT));
                typography::clamp(&text, 1, width, size, FontWeight::SEMIBOLD, cx).concat()
            }
            Step::Enable => self.ht("disabled"),
            Step::Configure | Step::Ready => self.ht("installed_state"),
            Step::Install { bytes } => format_transfer_bytes(*bytes as f64),
            Step::Unavailable => self.ht("unavailable"),
        };
        let in_use = matches!(step, Step::Configure | Step::Ready);
        let update = matches!(step, Step::Update { .. });
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(STATE_TEXT))
            .text_color(rgb(if update { p.accent } else { p.muted }))
            .when(update, |d| d.font_weight(FontWeight::SEMIBOLD))
            .when(in_use, |d| {
                d.child(
                    div()
                        .size(px(6.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(rgb(if p.light { 0x16a34a } else { 0x4ade80 })),
                )
            })
            .child(div().flex_1().min_w_0().truncate().child(text))
    }

    fn hub_pill(
        &mut self,
        id: &str,
        label: &str,
        fill: Fill,
        featured: bool,
        action: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let text = Hsla::from(rgb(p.text));
        let solid = Hsla::from(rgb(p.tones.button));
        let (back, over, border, color) = match fill {
            Fill::Solid => (solid, solid.opacity(0.86), solid, rgb(p.tones.foreground).into()),
            Fill::Tonal => (accent.opacity(0.16), accent.opacity(0.26), accent.opacity(0.4), accent),
            Fill::Neutral => (text.opacity(0.08), text.opacity(0.14), transparent_black(), text),
            Fill::Outline => (transparent_black(), text.opacity(0.06), text.opacity(0.22), text),
        };
        self.hub_base_control(
            format!("hub-card-action-{id}"),
            self.ht(label),
            action,
            false,
            cx,
        )
        .flex_shrink_0()
        .h(px(if featured { 36. } else { 32. }))
        .min_w(px(pill_width(featured)))
        .px(px(16.))
        .rounded_full()
        .text_size(px(if featured { 13. } else { 12.5 }))
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .bg(back)
        .border_color(border)
        .text_color(color)
        .hover(move |d| d.bg(over))
        .focus(move |d| d.border_color(text))
    }

    /// The settings, while the pill has something more urgent to offer.
    fn hub_card_settings(&mut self, id: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        let text = Hsla::from(rgb(palette(cx).text));
        let label = self.ht("configure");
        self.hub_base_control(
            format!("hub-card-configure-{id}"),
            String::new(),
            Action::Configure(id.into()),
            false,
            cx,
        )
        .flex_shrink_0()
        .size(px(32.))
        .px_0()
        .rounded_full()
        .bg(text.opacity(0.08))
        .border_color(transparent_black())
        .hover(move |d| d.bg(text.opacity(0.14)))
        .focus(move |d| d.border_color(text))
        .tooltip(move |_, cx| cx.new(|_| controls::Tip(label.clone())).into())
        .child(icon(cx, "hub-settings").size(px(15.)))
    }

    fn hub_card_working(&self, id: &str, cx: &App) -> Div {
        let selector = format!("hub-card-progress-{id}");
        div()
            .debug_selector(move || selector)
            .flex_shrink_0()
            .child(loading_ring(cx, px(18.), self.preferences.reduce_motion))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed() -> Status {
        Status {
            installed: Some("0.1.8".into()),
            enabled: true,
            download_bytes: Some(8),
            ..Default::default()
        }
    }

    #[core::prelude::v1::test]
    fn each_situation_has_one_step() {
        let new = Status { download_bytes: Some(8), ..Default::default() };
        assert_eq!(Step::of(&new, None), Step::Install { bytes: 8 });
        assert_eq!(Step::of(&Status::default(), None), Step::Unavailable);
        assert_eq!(Step::of(&installed(), None), Step::Ready);
        let configurable = Status { configurable: true, ..installed() };
        assert_eq!(Step::of(&configurable, None), Step::Configure);
        let disabled = Status { enabled: false, ..configurable.clone() };
        assert_eq!(Step::of(&disabled, None), Step::Enable);
        let outdated = Status { update: Some("0.1.9".into()), ..disabled };
        let update = Step::Update { from: "0.1.8".into(), to: "0.1.9".into() };
        assert_eq!(Step::of(&outdated, None), update);
        let waiting = Step::Queued(Job::Waiting);
        assert_eq!(Step::of(&outdated, Some(waiting.clone())), waiting);
    }
}
