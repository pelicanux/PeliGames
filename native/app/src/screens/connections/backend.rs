use super::*;
use peligames_desktop::connections::{AccountStatus, Action, Browser};
use std::{
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
const DISCORD_BENEFITS_REFRESH: Duration = Duration::from_secs(6 * 3600);

pub struct Runtime {
    pub widget: super::discord_panel::CommunityWidget,
    pub volume_dragging: bool,
    pub volume_bounds: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    pub loaded: bool,
    /// The account whose menu is open.
    pub menu: Option<Service>,
    pub cards: [AccountView; 2],
    pub task: Option<Task<()>>,
    pub benefit_task: Option<Task<()>>,
    pub last_discord_refresh: Option<Instant>,
    /// Whether the saved benefit was read since the launcher opened.
    pub benefits_checked: bool,
    pub window_active: bool,
    pub presence: Option<peligames_desktop::connections::Presence>,
}
#[derive(Default)]
pub struct AccountView {
    pub busy: bool,
    /// Since when it is busy.
    pub since: Option<Instant>,
    /// The person asked to check it again, and it was not answered yet.
    pub(super) asked: bool,
    /// When it was answered.
    pub checked: Option<Instant>,
    pub pending: bool,
    pub connected: bool,
    pub temporary: bool,
    pub in_use: bool,
    pub name: Option<String>,
    pub detail: Option<String>,
    pub error: Option<String>,
    pub offline: bool,
    pub in_server: bool,
    pub benefit: Option<String>,
    dock_customization: bool,
    /// How long the person has boosted the server.
    pub member_days: Option<u32>,
    /// The level in the channel, from one.
    pub channel_level: Option<u32>,
    pub expires: Option<u64>,
    pub pending_since: Option<Instant>,
}
impl Runtime {
    pub fn new() -> Self {
        Self {
            widget: Default::default(),
            volume_bounds: Default::default(),
            volume_dragging: false,
            loaded: false,
            menu: None,
            cards: std::array::from_fn(|_| AccountView::default()),
            task: None,
            benefit_task: None,
            last_discord_refresh: None,
            benefits_checked: false,
            window_active: true,
            presence: None,
        }
    }
}
impl Shell {
    pub(crate) fn can_customize_dock(&self) -> bool {
        let card = &self.connections.cards[Service::Discord.index()];
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        card.expires.is_some_and(|exp| exp > now)
            && match card.benefit.as_deref() {
                Some("owner") => true,
                Some("youtube") => card.dock_customization,
                _ => false,
            }
    }

    pub(crate) fn discord_entitled(&self) -> bool {
        let card = &self.connections.cards[Service::Discord.index()];
        if card.benefit.is_none() {
            return false;
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        card.expires.is_none_or(|exp| exp > now)
    }

    pub(crate) fn expire_connection_benefits(&mut self, cx: &mut Context<Self>) -> bool {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let mut changed = false;
        for card in &mut self.connections.cards {
            if card.expires.is_some_and(|exp| exp <= now) {
                card.benefit = None;
                card.dock_customization = false;
                card.member_days = None;
                card.channel_level = None;
                card.expires = None;
                changed = true;
            }
        }
        if changed {
            self.apply_interface_palette(cx);
            cx.notify();
        }
        changed
    }

    fn finish_benefits_check(&mut self, cx: &mut Context<Self>) {
        self.connections.benefits_checked = true;
        self.apply_interface_palette(cx);
    }

    pub(crate) fn refresh_discord_benefits_on_startup(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) {
            self.finish_benefits_check(cx);
            return;
        }
        let host = self.services.clone();
        cx.spawn(async move |this, cx| {
            let cached = cx
                .background_executor()
                .spawn({
                    let host = host.clone();
                    async move { host.cached_discord_connection() }
                })
                .await;
            let should_refresh = this
                .update(cx, |s, cx| {
                    let mut has_account = false;
                    if let Ok(summary) = cached {
                        has_account = matches!(
                            &summary.status,
                            AccountStatus::Discord(st) if st.account.is_some() || st.pending
                        );
                        s.apply_connection_summary(Service::Discord, summary, cx);
                    }
                    s.finish_benefits_check(cx);
                    has_account
                })
                .unwrap_or(false);
            if !should_refresh {
                return;
            }
            let live = cx
                .background_executor()
                .spawn(async move { host.connection(Service::Discord) })
                .await;
            if let Ok(summary) = live {
                let _ = this.update(cx, |s, cx| {
                    s.apply_connection_summary(Service::Discord, summary, cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(crate) fn refresh_discord_benefits_on_focus(
        &mut self,
        active: bool,
        cx: &mut Context<Self>,
    ) {
        let was_active = self.connections.window_active;
        self.connections.window_active = active;
        if cfg!(test) || !active || was_active {
            return;
        }
        self.expire_connection_benefits(cx);
        let card = &self.connections.cards[Service::Discord.index()];
        let stale = self
            .connections
            .last_discord_refresh
            .is_none_or(|at| at.elapsed() >= DISCORD_BENEFITS_REFRESH);
        if (card.connected || card.pending) && stale {
            self.refresh_discord_live(cx);
        }
    }

    fn refresh_discord_live(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        self.connections.last_discord_refresh = Some(Instant::now());
        let host = self.services.clone();
        cx.spawn(async move |this, cx| {
            let live = cx
                .background_executor()
                .spawn(async move { host.connection(Service::Discord) })
                .await;
            if let Ok(summary) = live {
                let _ = this.update(cx, |s, cx| {
                    s.apply_connection_summary(Service::Discord, summary, cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn schedule_discord_benefit_lifecycle(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        let card = &self.connections.cards[Service::Discord.index()];
        if !card.connected && !card.pending && card.benefit.is_none() {
            self.connections.benefit_task = None;
            return;
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let wait = card
            .expires
            .map(|exp| Duration::from_millis(exp.saturating_sub(now)).max(Duration::from_secs(1)))
            .unwrap_or(DISCORD_BENEFITS_REFRESH)
            .min(DISCORD_BENEFITS_REFRESH);
        self.connections.benefit_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |s, cx| {
                s.expire_connection_benefits(cx);
                let card = &s.connections.cards[Service::Discord.index()];
                let stale = s
                    .connections
                    .last_discord_refresh
                    .is_none_or(|at| at.elapsed() >= DISCORD_BENEFITS_REFRESH);
                if (card.connected || card.pending) && stale {
                    s.refresh_discord_live(cx);
                } else {
                    s.schedule_discord_benefit_lifecycle(cx);
                }
            });
        }));
    }

    pub(crate) fn apply_connection_summary(
        &mut self,
        service: Service,
        summary: peligames_desktop::connections::Summary,
        cx: &mut Context<Self>,
    ) {
        let was_entitled = self.discord_entitled();
        let card = &mut self.connections.cards[service.index()];
        card.temporary = summary.storage.temporary;
        card.in_use = summary.storage.in_use;
        card.benefit = None;
        card.dock_customization = false;
        card.member_days = None;
        card.channel_level = None;
        card.expires = None;
        card.offline = false;
        match summary.status {
            AccountStatus::Discord(status) => {
                card.benefit = peligames_desktop::connections::verified_benefit(&status).map(|c| {
                    card.expires = Some(c.exp);
                    card.dock_customization = c.dock_customization;
                    card.member_days = c.member_days;
                    card.channel_level = c.channel_level;
                    c.benefit
                });
                card.pending = status.pending;
                card.offline = status.offline;
                card.in_server = status.account.as_ref().is_some_and(|a| a.in_server);
                card.connected = status.account.is_some();
                card.name = status.account.as_ref().map(|a| a.name.clone());
                card.detail = status.account.map(|a| a.id);
            }
            AccountStatus::Matrix {
                user,
                pending,
                error,
            } => {
                card.pending = pending;
                card.connected = user.is_some();
                card.name = user.clone();
                card.detail = user;
                card.error = error;
            }
        }
        if !card.pending {
            card.pending_since = None;
        }
        if service == Service::Discord {
            self.connections.last_discord_refresh = Some(Instant::now());
            if self.discord_entitled() != was_entitled {
                self.apply_interface_palette(cx);
            }
            self.schedule_discord_benefit_lifecycle(cx);
            self.renew_card(cx);
        } else if service == Service::Matrix {
            self.on_matrix_connection_changed(cx);
        }
        self.review_achievements(cx);
    }

    pub fn load_connections(&mut self, cx: &mut Context<Self>) {
        self.connections.loaded = true;
        if self.connections.presence.is_none() {
            match self.services.create_presence() {
                Ok(service) => self.connections.presence = Some(service),
                Err(e) => self.message = Some(e),
            }
        }
        for service in Service::ALL {
            self.connection_operation(service, Action::Refresh, cx);
        }
        self.connections.task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(3)).await;
                if this
                    .update(cx, |s, cx| {
                        s.expire_connection_benefits(cx);
                        for service in Service::ALL {
                            let card = &mut s.connections.cards[service.index()];
                            if card.pending && !card.busy {
                                if service == Service::Discord
                                    && card
                                        .pending_since
                                        .is_some_and(|at| at.elapsed() > Duration::from_secs(600))
                                {
                                    card.pending = false;
                                    card.error = Some(s.i18n.section("connections", "expired"));
                                    cx.notify();
                                } else {
                                    s.connection_operation(service, Action::Refresh, cx);
                                }
                            }
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
        cx.notify();
    }
    /// The same as when the screen opens, but it says that it was done.
    pub(super) fn check_connection_again(&mut self, service: Service, cx: &mut Context<Self>) {
        let card = &mut self.connections.cards[service.index()];
        card.asked = !card.busy;
        self.connection_operation(service, Action::Refresh, cx);
    }

    pub fn connection_operation(
        &mut self,
        service: Service,
        action: Action,
        cx: &mut Context<Self>,
    ) {
        let card = &mut self.connections.cards[service.index()];
        if card.busy {
            return;
        }
        if matches!(action, Action::Storage(_)) && (card.connected || card.pending || card.in_use) {
            return;
        }
        card.busy = true;
        card.since = Some(Instant::now());
        card.checked = None;
        card.error = None;
        if matches!(action, Action::Connect) {
            card.pending = true;
            card.pending_since = Some(Instant::now());
        }
        let service_host = self.services.clone();
        let language = self.preferences.language.clone();
        let (tx, rx) = mpsc::channel::<Event>();
        let browser_tx = tx.clone();
        let browser: Browser = Arc::new(move |url| {
            browser_tx
                .send(Event::Browser(url))
                .map_err(|_| "A janela de autorização foi encerrada.".into())
        });
        cx.background_executor()
            .spawn(async move {
                let result = service_host
                    .connection_action(service, action, language, browser)
                    .and_then(|_| service_host.connection(service));
                let _ = tx.send(Event::Done(result));
            })
            .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let mut events = Vec::new();
                loop {
                    match rx.try_recv() {
                        Ok(event) => events.push(event),
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => {
                            if !events.iter().any(|e| matches!(e, Event::Done(_))) {
                                events.push(Event::Done(Err(
                                    "Não foi possível concluir a autorização. Tente novamente."
                                        .into(),
                                )));
                            }
                            break;
                        }
                    }
                }
                if events.is_empty() {
                    continue;
                }
                let done = events.iter().any(|e| matches!(e, Event::Done(_)));
                if this
                    .update(cx, |s, cx| {
                        for event in events {
                            match event {
                                Event::Browser(url) => cx.open_url(&url),
                                Event::Done(result) => match result {
                                    Err(e) => {
                                        let card = &mut s.connections.cards[service.index()];
                                        card.busy = false;
                                        card.pending = false;
                                        card.asked = false;
                                        card.error = Some(e);
                                    }
                                    Ok(summary) => {
                                        let card = &mut s.connections.cards[service.index()];
                                        card.busy = false;
                                        let asked = std::mem::take(&mut card.asked);
                                        card.checked = asked.then(Instant::now);
                                        s.apply_connection_summary(service, summary, cx);
                                    }
                                },
                            }
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
                if done {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }
    pub(crate) fn set_connection_preference(&mut self, key: &'static str, cx: &mut Context<Self>) {
        let mut next = self.preferences.clone();
        match key {
            "sharing" => next.connections.matrix_sharing = !next.connections.matrix_sharing,
            "covers" => next.connections.matrix_covers = !next.connections.matrix_covers,
            "sound" => next.connections.sound_enabled = !next.connections.sound_enabled,
            _ => return,
        }
        match self.services.save_preferences(&next) {
            Ok(()) => {
                self.preferences = next;
                if key == "sharing" {
                    self.sync_matrix_game_activity(cx);
                }
            }
            Err(e) => self.message = Some(e),
        }
        cx.notify();
    }
    /// Shows the volume under the pointer; it is saved when the button is released.
    pub(super) fn drag_sound_volume(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let bounds = self.connections.volume_bounds.get();
        if bounds.size.width > px(0.) {
            let share = ((position.x - bounds.origin.x) / bounds.size.width).clamp(0., 1.);
            self.preferences.connections.sound_volume = (share * 100.).round() as u8;
            cx.notify();
        }
    }
    pub(super) fn finish_sound_volume(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.connections.volume_dragging) {
            self.set_sound_volume(self.preferences.connections.sound_volume, cx);
        }
    }
    pub(super) fn set_sound_volume(&mut self, volume: u8, cx: &mut Context<Self>) {
        let mut next = self.preferences.clone();
        next.connections.sound_volume = volume.min(100);
        match self.services.save_preferences(&next) {
            Ok(()) => self.preferences = next,
            Err(e) => self.message = Some(e),
        }
        cx.notify();
    }
    pub(super) fn toggle_discord_presence(&mut self, cx: &mut Context<Self>) {
        if let Some(service) = &self.connections.presence {
            let enabled = !service.status().preferences.enabled;
            if let Err(e) =
                service.preferences(peligames_desktop::connections::PresencePreferences { enabled })
            {
                self.message = Some(e);
            }
            cx.notify();
        }
    }
    pub(super) fn test_notification_sound(&mut self, cx: &mut Context<Self>) {
        let host = self.services.clone();
        let volume = self.preferences.connections.sound_volume;
        cx.background_executor()
            .spawn(async move {
                let _ = host.notification_sound(volume, true);
            })
            .detach();
    }
}
enum Event {
    Browser(String),
    Done(Result<peligames_desktop::connections::Summary, String>),
}
