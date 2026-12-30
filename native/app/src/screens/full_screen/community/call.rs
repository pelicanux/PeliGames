//! The call where the person is, over the friends: with whom, the microphone and the way out.
use super::{super::metrics::CONTROL, *};
use crate::screens::community::call::VoicePhase;

const MICROPHONE: &str = "full-screen-call-microphone";
const LEAVE: &str = "full-screen-call-leave";

impl FullScreen {
    pub(super) fn press_in_call(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let ask = match id {
            MICROPHONE => Ask::Microphone,
            LEAVE => Ask::LeaveCall,
            _ => return false,
        };
        cx.emit(Event::Community(ask));
        true
    }

    pub(super) fn call_strip(&self, s: &Shell, page: &mut Page, metrics: &Metrics, cx: &App) {
        let call = &s.community.call;
        let text = match call.voice_phase {
            VoicePhase::Idle => return,
            VoicePhase::Joining => self.text("call_joining", cx),
            VoicePhase::Reconnecting => self.text("call_reconnecting", cx),
            VoicePhase::Leaving => self.text("call_leaving", cx),
            VoicePhase::Connected => {
                let room =
                    call.voice_room.as_ref().and_then(|id| s.community.channels.rooms.get(id));
                let name = room.map(|room| room.info.name.clone()).unwrap_or_default();
                self.text("in_call", cx).replace("{name}", &name)
            }
        };
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let (left, width) = (metrics.of(MARGIN), metrics.content_width());
        let strip = div()
            .debug_selector(|| "full-screen-call".into())
            .absolute()
            .left(px(left))
            .top(px(page.height))
            .w(px(width))
            .h(metrics.px(CONTROL + 16.))
            .px(metrics.px(20.))
            .flex()
            .items_center()
            .gap(metrics.px(12.))
            .rounded(metrics.px(RADIUS))
            .border_1()
            .border_color(accent)
            .bg(accent.opacity(0.12))
            .font_weight(FontWeight::SEMIBOLD)
            .child(icon_colored("matrix-headphones", accent).size(metrics.px(22.)))
            .child(text);
        page.still(strip);
        let muted = s.preferences.matrix.muted || s.preferences.matrix.deafened;
        let microphone =
            if muted { ("matrix-mic-off", "mic_off") } else { ("matrix-mic", "mic_on") };
        let buttons = [(MICROPHONE, microphone), (LEAVE, ("matrix-leave", "call_leave"))];
        for (index, (id, (icon, label))) in buttons.into_iter().enumerate() {
            let button = metrics.of(230.);
            let from_right = (2 - index) as f32 * (button + metrics.of(8.));
            let area = Bounds::new(
                point(px(left + width - from_right), px(page.height) + metrics.px(8.)),
                size(px(button), metrics.px(CONTROL)),
            );
            let ink = if id == LEAVE { rgb(0xff8a90) } else { rgb(colors.text) };
            let face = plate(false, metrics, cx)
                .justify_center()
                .child(icon_colored(icon, ink).flex_shrink_0().size(metrics.px(20.)))
                .child(self.text(label, cx));
            page.put(id, "call", area, RADIUS, face);
        }
        page.height += metrics.of(CONTROL + 32.);
    }

    /// At the top of every screen of the mode, while others can hear the person.
    pub(in super::super) fn call_mark(&self, metrics: &Metrics, cx: &App) -> Option<Div> {
        let shell = self.shell.upgrade()?;
        let s = shell.read(cx);
        if s.community.call.voice_phase == VoicePhase::Idle {
            return None;
        }
        let muted = s.preferences.matrix.muted || s.preferences.matrix.deafened;
        let icon = if muted { "matrix-mic-off" } else { "matrix-mic" };
        let ink = rgb(palette(cx).accent);
        Some(
            div()
                .debug_selector(|| "full-screen-call-mark".into())
                .flex_shrink_0()
                .child(icon_colored(icon, ink).size(metrics.px(20.))),
        )
    }
}
