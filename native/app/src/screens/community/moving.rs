//! A file that goes to the server or comes from it, as the person sees it. Letting go of it
//! cancels it.
use super::CommunityState;
use crate::{
    state::Shell,
    widgets::{
        progress_outline::Progress,
        transfer::{Report, Transfer as Meter},
    },
};
use gpui::{Context, Task};
use peligames_desktop::matrix::chat::Transfer;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const TICK: Duration = Duration::from_millis(150);

pub struct Moving {
    transfer: Arc<Transfer>,
    meter: Meter,
    /// What is said while there are no numbers.
    phase: String,
    _ticks: Task<()>,
}

impl Moving {
    /// `find` says where it is kept, to be measured from time to time.
    pub fn begin(
        phase: String,
        find: fn(&mut CommunityState) -> Option<&mut Moving>,
        cx: &mut Context<Shell>,
    ) -> Self {
        let ticks = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let going = this.update(cx, |shell, cx| {
                    let moving = find(&mut shell.community);
                    let going = moving.is_some();
                    if moving.is_some_and(Moving::measure) {
                        cx.notify();
                    }
                    going
                });
                if !going.unwrap_or(false) {
                    break;
                }
            }
        });
        let mut moving =
            Self { transfer: Arc::default(), meter: Meter::default(), phase, _ticks: ticks };
        moving.measure();
        moving
    }

    pub fn transfer(&self) -> Arc<Transfer> {
        self.transfer.clone()
    }

    fn measure(&mut self) -> bool {
        let (done, total) = (self.transfer.done(), self.transfer.total());
        let report = Report { phase: self.phase.clone(), done, total };
        self.meter.update(report, Instant::now())
    }

    pub fn line(&self) -> Option<Progress> {
        self.meter.line()
    }

    pub fn percent(&self) -> Option<u64> {
        self.meter.percent()
    }

    pub fn text(&self, language: &str) -> String {
        self.meter.text(language.starts_with("pt"))
    }
}

impl Drop for Moving {
    fn drop(&mut self) {
        self.transfer.cancel();
    }
}
