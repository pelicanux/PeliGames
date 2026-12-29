use super::*;

/// What a card says about something that goes on by itself: `label` and `detail`, how much is
/// done and of how much, and the button that stops it.
struct Going {
    label: String,
    detail: String,
    amount: (u64, u64),
    stop: Option<(String, String)>,
}

/// A card with only a progress shows it in the button that stops it, as every other job does.
fn going(body: &mut Vec<Control>, actions: &mut Vec<Control>) -> Option<Going> {
    let [Control::Progress { label, detail, current, total }] = body.as_mut_slice() else {
        return None;
    };
    let (label, detail, amount) = (std::mem::take(label), std::mem::take(detail), (*current, *total));
    body.clear();
    let stops = |action: &Control| {
        matches!(action, Control::Button { enabled: true, danger: true, confirmation: None, .. })
    };
    let stop = actions.iter().position(stops).and_then(|at| match actions.remove(at) {
        Control::Button { id, label, .. } => Some((id, label)),
        _ => None,
    });
    Some(Going { label, detail, amount, stop })
}

impl Panel {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_status_card(
        &mut self,
        icon_name: String,
        tone: ui::StatusTone,
        title: String,
        subtitle: String,
        mut body: Vec<Control>,
        mut actions: Vec<Control>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let going = going(&mut body, &mut actions);
        // With nothing else to say, the actions stay beside the text.
        let single_row = body.is_empty();
        let subtitle = match &going {
            Some(going) if !going.label.is_empty() => format!("{subtitle} · {}", going.label),
            _ => subtitle,
        };
        let mut beside = Vec::new();
        if single_row {
            for action in std::mem::take(&mut actions) {
                beside.push(self.control(action, cx));
            }
        }
        if let Some(Going { detail, amount, stop, .. }) = going {
            beside.push(self.render_transfer_button(stop, detail, amount, format!("card:{title}"), cx));
        }
        let p = palette(cx);
        let color = Hsla::from(rgb(match tone {
            ui::StatusTone::Accent => p.accent,
            ui::StatusTone::Success => {
                if p.light {
                    0x047857
                } else {
                    0x24c894
                }
            }
            ui::StatusTone::Danger => {
                if p.light {
                    0xb91c1c
                } else {
                    0xef8585
                }
            }
            ui::StatusTone::Muted => p.muted,
        }));
        let mut copy = div()
            .flex_1()
            .min_w(px(if beside.is_empty() { 0. } else { 180. }))
            .flex()
            .flex_col()
            .gap(px(if single_row { 1. } else { 4. }))
            .when(!title.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
            })
            .when(!subtitle.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(p.muted))
                        .child(subtitle),
                )
            });
        for control in body {
            copy = copy.child(match control {
                // The state has the color of the card.
                Control::StatusStrip { badge, detail, success, actions } => {
                    self.render_status_strip(badge, detail, success, Some(color), actions, cx)
                }
                control => self.control(control, cx),
            });
        }
        if !actions.is_empty() {
            copy = copy.child(div().pt(px(4.)).child(self.render_inline(actions, cx)));
        }
        div()
            .w_full()
            .min_w_0()
            .my(px(4.))
            .px(px(12.))
            .py(px(if single_row { 5. } else { 10. }))
            .rounded(px(15.))
            .border_1()
            .border_color(p.line)
            .bg(p.card)
            .flex()
            .when(single_row, |d| d.flex_wrap().items_center())
            .when(!single_row, |d| d.items_start())
            .gap(px(12.))
            .child(
                div()
                    .size(px(36.))
                    .flex_shrink_0()
                    .rounded(px(11.))
                    .bg(color.opacity(0.12))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::widgets::icons::icon_colored(&icon_name, color)),
            )
            .child(copy)
            .when(!beside.is_empty(), |d| {
                d.child(div().max_w_full().flex().flex_wrap().items_center().gap(px(8.)).children(beside))
            })
            .into_any_element()
    }
}
