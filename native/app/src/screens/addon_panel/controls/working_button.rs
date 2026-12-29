//! The button of a running job. It shows how the job goes in the place of its label, with the
//! progress as a line around it, and stops the job when the add-on can do it.
use super::{buttons::{ButtonStyle, is_primary}, *};
use crate::{
    screens::addon_panel::{job::Stop, transfer::{self, Report}},
    widgets::progress_outline::{Progress, progress_outline},
};

/// The focus of the button of the running job, in `control_focus`.
pub(in crate::screens::addon_panel) const JOB_FOCUS: &str = "job";

/// Where the person is pointing. The mouse is still over a button that was just pressed: it only
/// turns into "Cancel" when the mouse comes back, so that a double click does not cancel.
#[derive(Default)]
pub(in crate::screens::addon_panel) struct Pointer {
    over: Option<String>,
    just_pressed: bool,
    /// The button of the job has the focus of the keyboard.
    pub(in crate::screens::addon_panel) focused: bool,
}

impl Pointer {
    pub(in crate::screens::addon_panel) fn request_started(&mut self, id: Option<&str>) {
        self.just_pressed = id.is_some() && self.over.as_deref() == id;
    }

    fn moved(&mut self, id: &str, over: bool) {
        if over {
            self.over = Some(id.into());
        } else if self.over.as_deref() == Some(id) {
            self.over = None;
            self.just_pressed = false;
        }
    }

    fn at(&self, id: &str) -> bool {
        self.focused || (!self.just_pressed && self.over.as_deref() == Some(id))
    }
}

pub(super) struct Working {
    text: String,
    line: Progress,
    /// It would stop the job if pressed now.
    stops: bool,
    running: bool,
}

impl Panel {
    pub(super) fn pointer_listener(
        &self,
        id: &str,
        cx: &Context<Self>,
    ) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
        let id = id.to_owned();
        cx.listener(move |s, over: &bool, _, cx| {
            s.pointer.moved(&id, *over);
            let job = s.request.as_ref().is_some_and(|request| request.job && request.id.as_ref() == Some(&id));
            if job || s.transfers.contains_key(&id) {
                cx.notify();
            }
        })
    }

    /// `None` for a button that has nothing to do with the running job.
    pub(super) fn working_button(&mut self, id: &str) -> Option<Working> {
        let request = self.request.as_ref().filter(|request| request.job)?;
        let unknown = Progress::Unknown { since: request.started };
        if request.id.as_deref() != Some(id) {
            let waits = self.queued_actions.iter().any(|queued| queued.action.id == id);
            return waits.then(|| Working {
                text: self.label("Na fila", "Waiting"),
                line: unknown,
                stops: false,
                running: false,
            });
        }
        if self.has_own_progress() {
            return None;
        }
        self.progress_in_button = true;
        let portuguese = self.context.language.starts_with("pt");
        let stops = matches!(self.stop, Stop::Possible(_)) && self.pointer.at(id);
        let text = if self.stop.asked() {
            self.label("Cancelando…", "Cancelling…")
        } else if stops {
            self.label("Cancelar", "Cancel")
        } else {
            match &self.progress {
                Some(progress) => progress.text(portuguese),
                None => transfer::phase("", portuguese).into(),
            }
        };
        let line = self.progress.as_ref().and_then(|progress| progress.line());
        Some(Working { text, line: line.unwrap_or(unknown), stops, running: true })
    }

    #[cfg(test)]
    pub(in crate::screens::addon_panel) fn working_text(&mut self, id: &str) -> String {
        self.working_button(id).map(|working| working.text).unwrap_or_default()
    }

    /// `label` and `style` are of the button when nothing is running, which is never narrower.
    pub(super) fn render_working_button(
        &mut self,
        id: String,
        label: String,
        style: ButtonStyle,
        working: Working,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let stoppable = working.running && matches!(self.stop, Stop::Possible(_));
        let mut button = self.progress_button(&id, label, &style, working, cx);
        if stoppable {
            let focus = self.control_focus.entry(JOB_FOCUS.into());
            let focus = focus.or_insert_with(|| cx.focus_handle().tab_index(0).tab_stop(true)).clone();
            button = button
                .track_focus(&focus)
                .cursor_pointer()
                // Only the keyboard gives it the focus: a second click is not a wish to cancel.
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(cx.listener(move |s, _, _, cx| {
                    if s.pointer.at(&id) {
                        s.stop_job(cx);
                    }
                }));
        }
        div()
            .py(px(4.))
            .max_w_full()
            .when(style.stretch, |d| d.w_full())
            .flex()
            .child(button)
            .into_any_element()
    }

    /// What a button shows while something it started, or stops, is going on.
    fn progress_button(
        &self,
        id: &str,
        label: String,
        style: &ButtonStyle,
        working: Working,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let still = self.reduce_motion || p.performance;
        let selector = format!("native-progress-{id}");
        let color = if working.stops { rgb(if p.light { 0xb91c1c } else { 0xf19d9d }) } else { rgb(p.text) };
        // These have no height and only keep the width while the text changes.
        let width = |content: Div| content.h(px(0.)).overflow_hidden().whitespace_nowrap();
        let idle = div().flex().gap(px(7.));
        let idle = idle.when(is_primary(id), |d| d.font_weight(FontWeight::SEMIBOLD));
        let idle = idle.when(!style.icon.is_empty(), |d| d.child(div().w(px(15.)))).child(label);
        let numbers = || tabular(div().font_weight(FontWeight::SEMIBOLD));
        button_frame(cx, SharedString::from(format!("native-action-{id}")))
            .debug_selector(move || selector)
            .relative()
            .flex_shrink_0()
            .bg(accent.opacity(0.1))
            .border_color(accent.opacity(0.22))
            .text_color(color)
            .cursor_default()
            .when(style.stretch, |d| d.w_full().h(px(36.)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(width(idle))
                    .child(width(numbers()).child(transfer::WIDEST))
                    .child(numbers().max_w(px(260.)).truncate().child(working.text)),
            )
            .child(progress_outline(working.line, rems(0.5), accent, still))
            .on_hover(self.pointer_listener(id, cx))
    }

    /// The button that stops a transfer of a list, which goes on without a job of this panel.
    /// `text` says how it goes; `None` in `stop` is a transfer that cannot be stopped now.
    pub(super) fn render_transfer_button(
        &mut self,
        stop: Option<(String, String)>,
        text: String,
        (current, total): (u64, u64),
        key: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (id, label) = stop.clone().unwrap_or((key, String::new()));
        let report = Report { phase: String::new(), done: current, total: (total > 0).then_some(total) };
        let transfer = self.transfers.entry(id.clone()).or_default();
        transfer.update(report, std::time::Instant::now());
        let line = transfer.line().unwrap_or(Progress::Unknown { since: self.nav_epoch });
        let asked = self.action_pending(&id);
        let stops = stop.is_some() && !asked && self.pointer.over.as_deref() == Some(id.as_str());
        let text = if asked {
            self.label("Cancelando…", "Cancelling…")
        } else if stops {
            label.clone()
        } else if text.is_empty() {
            transfer::phase("", self.context.language.starts_with("pt")).into()
        } else {
            text
        };
        let working = Working { text, line, stops, running: true };
        let button = self.progress_button(&id, label, &ButtonStyle::default(), working, cx);
        let button = button.when(stop.is_some() && !asked, |button| {
            button.cursor_pointer().on_click(cx.listener(move |s, _, _, cx| {
                if s.action_enabled(&id) {
                    s.load(Some(Action { id: id.clone(), value: None }), cx);
                }
            }))
        });
        div().py(px(4.)).max_w_full().flex().child(button).into_any_element()
    }
}
