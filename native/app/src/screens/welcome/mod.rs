//! WelcomeModal.tsx: the tour shown the first time the launcher opens and again from Maintenance.
//! `Tour` owns its step, its language menu and its pictures; `host` is what the shell does.
mod art;
#[cfg(all(test, feature = "ui-tests", target_os = "linux"))]
pub(crate) mod captures;
mod host;
mod slides;
#[cfg(all(test, feature = "ui-tests"))]
mod tests;
mod view;

pub(crate) use host::attach;
pub(crate) use slides::{Destination, Slide};

use super::appimage::Integration;
use crate::widgets::dialog::modern::Controls;
use gpui::*;
use std::{cell::Cell, rc::Rc, time::Instant};

pub(crate) enum Event {
    /// Finished or skipped.
    Started,
    Left(Destination),
    Language(&'static str),
}

pub(crate) struct Tour {
    appimage: Entity<Integration>,
    open: bool,
    step: usize,
    /// When the current step appeared.
    shown: Instant,
    languages: bool,
    art: art::Gallery,
    controls: Controls,
    focus: FocusHandle,
    scroll: ScrollHandle,
    menu_anchor: Rc<Cell<Bounds<Pixels>>>,
}
impl EventEmitter<Event> for Tour {}

impl Tour {
    fn new(appimage: Entity<Integration>, cx: &mut Context<Self>) -> Self {
        cx.observe(&appimage, |_, _, cx| cx.notify()).detach();
        Self {
            appimage,
            open: false,
            step: 0,
            shown: Instant::now(),
            languages: false,
            art: Default::default(),
            controls: Default::default(),
            focus: cx.focus_handle(),
            scroll: Default::default(),
            menu_anchor: Default::default(),
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// Always from the first step, as the original component was mounted again.
    pub(crate) fn show(&mut self, cx: &mut Context<Self>) {
        self.open = true;
        self.go_to(0, cx);
    }

    fn slides(&self, cx: &App) -> &'static [Slide] {
        Slide::list(self.appimage.read(cx).offer().is_some())
    }

    fn slide(&self, cx: &App) -> Slide {
        let slides = self.slides(cx);
        slides[self.step.min(slides.len() - 1)]
    }

    fn go_to(&mut self, step: usize, cx: &mut Context<Self>) {
        self.step = step.min(self.slides(cx).len() - 1);
        self.shown = Instant::now();
        self.languages = false;
        self.scroll.set_offset(Point::default());
        cx.notify();
    }

    fn next(&mut self, cx: &mut Context<Self>) {
        if self.step + 1 < self.slides(cx).len() {
            self.go_to(self.step + 1, cx);
        } else {
            self.close(Event::Started, cx);
        }
    }

    /// Nothing leaves the tour while the AppImage is being installed.
    fn close(&mut self, event: Event, cx: &mut Context<Self>) {
        if self.appimage.read(cx).installing() {
            return;
        }
        self.dismiss(cx);
        cx.emit(event);
    }

    /// Gives way to a game asked for by a shortcut. The tour was not seen: it opens again next time.
    pub(crate) fn dismiss(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.open) {
            return;
        }
        self.art.clear();
        self.appimage.update(cx, |appimage, _| appimage.forget_error());
        cx.notify();
    }

    fn select_language(&mut self, language: &'static str, cx: &mut Context<Self>) {
        self.languages = false;
        cx.emit(Event::Language(language));
        cx.notify();
    }
}
