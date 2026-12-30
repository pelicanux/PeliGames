//! The look of the members: the one of the person, which is chosen here and shown to others, and
//! the ones of the others, which the core only gives with the proof of the service.
use crate::state::Shell;
use gpui::*;
use peligames_desktop::{
    connections::Service,
    matrix::{
        chat::{CardStyle, Cartridge, MemberCard, MemberKind, now_ms},
        is_person,
    },
};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    time::{Duration, Instant},
};

/// A look that was read before this is read again when it is shown.
const FRESH: Duration = Duration::from_secs(600);
/// The proof is worth for days; this is how often the launcher looks at it.
const RENEW: Duration = Duration::from_secs(12 * 3600);
/// Several choices in a row are sent once.
const SETTLE: Duration = Duration::from_millis(1200);

/// Whether the others see what was chosen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Shown {
    #[default]
    Unknown,
    Sending(Instant),
    ToAll,
    /// The service of the members does not give proofs yet.
    OnlyHere,
    Failed(String),
}

#[derive(Default)]
pub struct CardsState {
    known: HashMap<String, (Instant, Option<MemberCard>)>,
    asked: HashSet<String>,
    queue: VecDeque<String>,
    reading: Option<Task<()>>,
    pub shown: Shown,
    /// The look that is being tried by who cannot keep one.
    pub trial: Option<CardStyle>,
    sent: Option<Instant>,
    sending: Option<Task<()>>,
}

impl CardsState {
    #[cfg(all(test, feature = "ui-tests"))]
    pub fn know(&mut self, user: String, card: MemberCard) {
        self.known.insert(user, (Instant::now(), Some(card)));
    }
}

impl Shell {
    /// The look of `user`, while it is a member. The one of the person needs no proof here.
    pub fn member_card(&self, user: &str) -> Option<MemberCard> {
        if self.community.session.user_id.as_deref() == Some(user) {
            return self.preferences.matrix.card.and_then(|style| self.own_card(style));
        }
        let (_, card) = self.community.cards.known.get(user)?;
        card.filter(|card| card.until_ms > now_ms().max(0) as u64)
    }

    /// How the person appears with `style`, or nothing when it is not a member.
    pub fn own_card(&self, style: CardStyle) -> Option<MemberCard> {
        let account = &self.connections.cards[Service::Discord.index()];
        let (kind, cartridge) = match account.benefit.as_deref() {
            Some("owner") => (MemberKind::Creator, Some(Cartridge::OLDEST)),
            Some("youtube") => {
                (MemberKind::Member, account.channel_level.and_then(Cartridge::of_channel))
            }
            _ => (MemberKind::Member, account.member_days.map(Cartridge::after)),
        };
        let card = MemberCard { style, kind, cartridge, until_ms: u64::MAX };
        self.discord_entitled().then_some(card)
    }

    pub fn choose_card(&mut self, style: CardStyle, cx: &mut Context<Self>) {
        if self.discord_entitled() {
            self.preferences.matrix.card = Some(style);
            self.save_preferences(cx);
            self.send_card(cx);
        }
    }

    /// Keeps the proof of a chosen look from ending.
    pub fn renew_card(&mut self, cx: &mut Context<Self>) {
        if self.community.cards.sent.is_none_or(|sent| sent.elapsed() > RENEW) {
            self.send_card(cx);
        }
    }

    pub fn send_card(&mut self, cx: &mut Context<Self>) {
        let chosen = self.preferences.matrix.card.is_some() && self.discord_entitled();
        let cards = &mut self.community.cards;
        if !chosen || !self.community.session.ready || cards.sending.is_some() {
            return;
        }
        cards.shown = Shown::Sending(Instant::now());
        cx.notify();
        if cfg!(test) {
            cards.shown = Shown::ToAll;
            return;
        }
        let host = self.services.clone();
        cards.sending = Some(cx.spawn(async move |this, cx| {
            // Until what was sent is still what is chosen.
            loop {
                cx.background_executor().timer(SETTLE).await;
                let style = this.read_with(cx, |shell, _| shell.preferences.matrix.card);
                let Ok(Some(style)) = style else {
                    return;
                };
                let host = host.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move { host.matrix_publish_member_card(style) })
                    .await;
                let done = this.update(cx, |shell, cx| {
                    if shell.preferences.matrix.card != Some(style) {
                        return false;
                    }
                    let cards = &mut shell.community.cards;
                    cards.sending = None;
                    cards.sent = Some(Instant::now());
                    cards.shown = match result {
                        Ok(true) => Shown::ToAll,
                        Ok(false) => Shown::OnlyHere,
                        Err(error) => Shown::Failed(error),
                    };
                    cx.notify();
                    true
                });
                if done.unwrap_or(true) {
                    return;
                }
            }
        }));
    }

    /// Reads the looks of `users`, one at a time, that are not known or were read long ago.
    pub fn fetch_member_cards(&mut self, users: &[String], cx: &mut Context<Self>) {
        let (cards, me) = (&mut self.community.cards, &self.community.session.user_id);
        for user in users {
            let fresh = cards.known.get(user).is_some_and(|(read, _)| read.elapsed() < FRESH);
            if !fresh && me.as_ref() != Some(user) && is_person(user) && !cfg!(test) {
                if cards.asked.insert(user.clone()) {
                    cards.queue.push_back(user.clone());
                }
            }
        }
        if cards.queue.is_empty() || cards.reading.is_some() {
            return;
        }
        let host = self.services.clone();
        cards.reading = Some(cx.spawn(async move |this, cx| {
            loop {
                let next = this.update(cx, |shell, _| {
                    let cards = &mut shell.community.cards;
                    let next = cards.queue.pop_front();
                    if next.is_none() {
                        cards.reading = None;
                    }
                    next
                });
                let Ok(Some(user)) = next else {
                    return;
                };
                let (host, asked) = (host.clone(), user.clone());
                let read = cx
                    .background_executor()
                    .spawn(async move { host.matrix_member_card(&asked) })
                    .await;
                let _ = this.update(cx, |shell, cx| {
                    let cards = &mut shell.community.cards;
                    cards.asked.remove(&user);
                    // Without an answer, what was known stays until the next time.
                    let before = cards.known.get(&user).and_then(|(_, card)| *card);
                    let card = read.unwrap_or(before);
                    cards.known.insert(user, (Instant::now(), card));
                    if card != before {
                        cx.notify();
                    }
                });
            }
        }));
    }
}
