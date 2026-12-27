use super::*;
use crate::widgets::dialog::confirm::{self, Confirm};

impl Manager {
    pub fn confirmation_layer(
        &self,
        page: Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let confirmation = self.confirmation.as_ref()?;
        let text = |section, key| page.i18n.section(section, key);
        let (title, message, cancel, accept) = match confirmation {
            Confirmation::Steam => (
                text("preferences", "steamConfirmTitle"),
                text("preferences", "steamConfirmMessage"),
                text("preferences", "steamConfirmCancel"),
                text("preferences", "steamConfirmEnable"),
            ),
            Confirmation::Remove { family, version } => (
                text("runners", "uninstall"),
                text("runners", "uninstallConfirm")
                    .replace("{name}", proton_display_name(*family))
                    .replace("{version}", version),
                text("confirm", "cancel"),
                text("runners", "uninstall"),
            ),
        };
        let danger = matches!(confirmation, Confirmation::Remove { .. });
        Some(confirm::layer(
            Confirm {
                id: "proton-confirmation",
                title,
                message,
                cancel,
                accept,
                tone: if danger { 0xef4444 } else { palette(cx).accent },
                busy: self.removing,
                scale: page.scale,
                focus: &self.focus,
                material: &self.material,
            },
            window,
            cx,
            Self::cancel_confirmation,
            Self::accept_confirmation,
        ))
    }
    fn cancel_confirmation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.removing {
            self.confirmation = None;
            self.steam_focus.focus(window);
            cx.notify();
        }
    }
    fn accept_confirmation(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        match self.confirmation.clone() {
            Some(Confirmation::Steam) => {
                cx.emit(Event::ScanSteam(true));
                self.confirmation = None;
            }
            Some(Confirmation::Remove { family, version }) => {
                self.remove_proton(family, version, cx)
            }
            None => {}
        }
        cx.notify();
    }
}
