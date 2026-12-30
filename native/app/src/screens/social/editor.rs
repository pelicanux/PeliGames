//! Where a member chooses how to appear. Who is not one can try everything, only here.
use super::*;
use crate::{screens::community::cards::Shown, widgets::member_card};
use peligames_desktop::matrix::chat::{
    Backdrop, CardStyle, Frame, MatrixPresence, MemberCard, MemberKind, NameStyle,
};

impl Social {
    /// What is chosen now: the saved look of a member or what the others are trying.
    fn style(&self, s: &Shell) -> CardStyle {
        let kept = s.discord_entitled().then_some(s.preferences.matrix.card).flatten();
        kept.or(self.trial).unwrap_or_default()
    }

    fn choose(&mut self, style: CardStyle, cx: &mut Context<Self>) {
        self.trial = Some(style);
        cx.emit(Event::Card(style));
        cx.notify();
    }

    /// Something to choose, drawn as it will be seen.
    fn option(
        &self,
        id: String,
        chosen: bool,
        style: CardStyle,
        look: Look,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let (selector, accent) = (id.clone(), look.accent);
        div()
            .id(SharedString::from(id))
            .debug_selector(move || selector)
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .rounded(look.px(10.))
            .border_1()
            .border_color(if chosen { accent } else { look.border })
            .bg(if chosen { accent.opacity(0.18) } else { look.surface })
            .cursor_pointer()
            .hover(move |d| d.border_color(accent))
            .on_click(cx.listener(move |s, _, _, cx| s.choose(style, cx)))
    }

    pub(super) fn card_editor(
        &self,
        s: &Shell,
        needs: &mut Needs,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let me = s.community.session.user_id.clone().unwrap_or_default();
        needs.people.push(me.clone());
        let style = self.style(s);
        let member = s.discord_entitled();
        let card = s.own_card(style).unwrap_or(MemberCard {
            style,
            kind: MemberKind::Member,
            until_ms: u64::MAX,
        });
        let still = s.preferences.reduce_motion;
        let title = |key: &str| look.note(look.text(s, key)).font_weight(FontWeight::SEMIBOLD);
        let options = || div().flex().flex_wrap().gap(look.px(7.));
        let names = NameStyle::ALL.into_iter().map(|name| {
            let key = name.key();
            let label = look.text(s, &format!("name_{key}"));
            let next = CardStyle { name, ..style };
            self.option(format!("social-name-{key}"), style.name == name, next, look, cx)
                .h(look.px(34.))
                .px(look.px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(member_card::name(label, name, look.px(14.), still, cx))
        });
        let frames = Frame::ALL.into_iter().map(|frame| {
            let key = frame.key();
            let next = CardStyle { frame, ..style };
            self.option(format!("social-frame-{key}"), style.frame == frame, next, look, cx)
                .size(look.px(56.))
                .child(look.picture(s, &me, 32., frame))
        });
        let corners = Corners::all(look.px(9.));
        let backdrops = Backdrop::ALL.into_iter().map(|backdrop| {
            let key = backdrop.key();
            let next = CardStyle { backdrop, ..style };
            let ink = member_card::ink(backdrop).map_or(look.muted, |[ink, _]| ink);
            let chosen = style.backdrop == backdrop;
            self.option(format!("social-backdrop-{key}"), chosen, next, look, cx)
                .w(look.px(122.))
                .h(look.px(50.))
                .children(member_card::backdrop(backdrop, corners))
                .child(
                    div()
                        .relative()
                        .text_color(ink)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(look.text(s, &format!("backdrop_{key}"))),
                )
        });
        let next = CardStyle { seal: !style.seal, ..style };
        let seal = self
            .option("social-seal".into(), style.seal, next, look, cx)
            .h(look.px(36.))
            .px(look.px(12.))
            .gap(look.px(9.))
            .child(look.seal(s, card.kind))
            .child(look.text(s, if style.seal { "seal_on" } else { "seal_off" }));
        let preview = members::Member {
            name: s.community.short_name(&me),
            user: me.clone(),
            presence: MatrixPresence::Online,
            game: Some(look.text(s, "card_game")),
        };
        div()
            .flex()
            .flex_col()
            .gap(look.px(10.))
            .child(members::row(s, preview, Some(card), look, cx))
            .child(self.card_state(s, member, look, cx).mb(look.px(6.)))
            .child(title("card_name"))
            .child(options().children(names))
            .child(title("card_frame"))
            .child(options().children(frames))
            .child(title("card_backdrop"))
            .child(options().children(backdrops))
            .child(title("card_seal"))
            .child(options().child(seal))
    }

    /// Whether the others see the card, with what to do when they do not.
    fn card_state(&self, s: &Shell, member: bool, look: Look, cx: &Context<Self>) -> Div {
        if !member {
            let button = |id: &str, icon: &str, key: &str, primary, event: Event| {
                look.button(id.to_owned(), icon, look.text(s, key), primary)
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
            };
            return div()
                .flex()
                .flex_col()
                .gap(look.px(9.))
                .child(look.note(look.text(s, "card_exclusive")))
                .child(
                    look.row(8.)
                        .child(button("social-join", "youtube", "card_join", true, Event::Join))
                        .child(button(
                            "social-discord",
                            "discord",
                            "card_connect",
                            false,
                            Event::Discord,
                        )),
                );
        }
        let line = |text: String| look.row(8.).relative().child(look.note(text).min_w_0());
        match &s.community.cards.shown {
            Shown::Sending(since) => line(look.text(s, "card_sending"))
                .px(look.px(10.))
                .py(look.px(5.))
                .children(look.working(Some(*since), 8., s.preferences.reduce_motion)),
            Shown::ToAll => line(look.text(s, "card_to_all")),
            Shown::OnlyHere => line(look.text(s, "card_only_here")),
            Shown::Unknown => line(look.text(s, "card_choose")),
            Shown::Failed(error) => line(error.clone()).child(
                look.button("social-card-again", "update", look.text(s, "card_again"), false)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::SendCard))),
            ),
        }
    }
}
