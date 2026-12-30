//! The friends, who is asking to be one, and looking for others.
use super::*;
use crate::{
    screens::{community::crt::presence_color, full_screen::side::Kind},
    widgets::progress_outline::{Progress, progress_outline},
};
use peligames_desktop::{
    matrix::{Friend, MatrixPresence, Stage, is_person},
    monitoring::normalize_search,
};
use std::time::Instant;

const YOU: &str = "full-screen-you";
const FRIEND: &str = "full-screen-friend-";
const PERSON: &str = "full-screen-person-";
const COLUMNS: usize = 3;
const CARD: f32 = 88.;
/// The button that invites someone, and the room at its sides.
const ADD: f32 = 52.;
const ADD_ROOM: f32 = 18.;
/// People shown while looking for one.
const MOST: usize = 30;

/// Someone in a card.
struct Face {
    user: String,
    name: String,
    line: String,
    presence: Option<MatrixPresence>,
    /// It waits for the person.
    calls: bool,
    since: Option<Instant>,
}

pub(super) fn presence_name(presence: MatrixPresence) -> &'static str {
    match presence {
        MatrixPresence::Online => "online",
        MatrixPresence::Idle => "away",
        MatrixPresence::Dnd => "busy_person",
        MatrixPresence::Offline => "offline",
    }
}

/// What a friend is doing, in one line, and whether it waits for an answer.
pub(super) fn doing(s: &Shell, friend: &Friend) -> (String, bool) {
    let text = |key: &str| s.i18n.section("full-screen", key);
    if friend.stage == Stage::Received {
        return (text("wants_friendship"), true);
    }
    if friend.stage == Stage::Asked {
        return (text("invite_sent"), false);
    }
    if s.friend_is_calling(friend) {
        return (text("is_calling"), true);
    }
    if let Some((_, channel)) = s.call_invitation(&friend.user) {
        return (text("calls_to").replace("{name}", &channel), true);
    }
    match &friend.game {
        Some(game) => (text("playing").replace("{name}", game), false),
        None => (text(presence_name(friend.presence)), false),
    }
}

impl FullScreen {
    /// Whether the focus is where someone is invited.
    pub(in super::super) fn on_person_to_add(&self) -> bool {
        self.library.nav.current().is_some_and(|target| target.id.starts_with(PERSON))
    }

    pub(super) fn press_person(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        if id == YOU {
            self.open_side(Kind::Status, cx);
        } else if let Some(user) = id.strip_prefix(FRIEND) {
            self.open_side(Kind::Person(user.to_owned()), cx);
        } else if let Some(user) = id.strip_prefix(PERSON) {
            let change = crate::screens::community::friends::FriendChange::Add;
            cx.emit(Event::Community(Ask::Friend(user.to_owned(), change)));
        } else {
            return false;
        }
        true
    }

    pub(super) fn friends_page(
        &self,
        s: &Shell,
        page: &mut Page,
        needs: &mut Needs,
        metrics: &Metrics,
        cx: &App,
    ) -> Option<(&'static str, &'static str)> {
        self.call_strip(s, page, metrics, cx);
        let me = s.community.session.user_id.clone()?;
        let status = s.matrix_presence_choice();
        let line = match &s.community.session.last_published_game {
            // An invisible person says nothing.
            Some(game) if status != MatrixPresence::Offline => {
                self.text("playing", cx).replace("{name}", game)
            }
            _ if status == MatrixPresence::Offline => self.text("invisible", cx),
            _ => self.text(presence_name(status), cx),
        };
        let you = Face {
            name: format!("{} · {}", s.community.short_name(&me), self.text("you", cx)),
            user: me,
            line: format!("{line} · {}", self.text("change_status", cx)),
            presence: Some(status),
            calls: false,
            since: None,
        };
        self.cards(s, page, vec![(YOU.into(), you)], needs, metrics, cx);
        if !s.community.session.ready {
            page.message("community_loading", None, self, metrics, cx);
            return None;
        }

        let friends = s.matrix_friends();
        if friends.is_empty() {
            let button = (NEW, "community-add", self.text("add_friend", cx));
            page.message("no_friends", Some(button), self, metrics, cx);
            return None;
        }
        let around = |friend: &Friend| {
            friend.stage == Stage::Friends && friend.presence != MatrixPresence::Offline
        };
        let sections: [(&str, &dyn Fn(&Friend) -> bool); 4] = [
            ("requests", &|friend| friend.stage == Stage::Received),
            ("online", &around),
            ("offline", &|friend| friend.stage == Stage::Friends && !around(friend)),
            ("invites", &|friend| friend.stage == Stage::Asked),
        ];
        for (label, belongs) in sections {
            let cards: Vec<_> = friends
                .iter()
                .filter(|friend| belongs(friend))
                .map(|friend| {
                    let (line, calls) = doing(s, friend);
                    let face = Face {
                        user: friend.user.clone(),
                        name: s.community.short_name(&friend.user),
                        line,
                        presence: (friend.stage == Stage::Friends).then_some(friend.presence),
                        calls,
                        since: s.community.friends.waiting_since(&friend.user),
                    };
                    (format!("{FRIEND}{}", friend.user).into(), face)
                })
                .collect();
            if !cards.is_empty() {
                page.heading(format!("{} · {}", self.text(label, cx), cards.len()), metrics);
                self.cards(s, page, cards, needs, metrics, cx);
            }
        }
        Some(("community-add", "add_friend"))
    }

    /// The people of the community with what was written and, when it is an account, that one.
    pub(super) fn adding_page(
        &self,
        s: &Shell,
        page: &mut Page,
        needs: &mut Needs,
        metrics: &Metrics,
        cx: &App,
    ) {
        let written = self.search.query(cx);
        let me = s.community.session.user_id.as_deref().unwrap_or_default();
        let friends = s.matrix_friends();
        let stage = |user: &str| friends.iter().find(|friend| friend.user == user).map(|f| f.stage);
        let query = normalize_search(written.trim());
        let names = &s.community.session.names;
        let fits = |user: &str| {
            user != me
                && is_person(user)
                && !s.community.session.ignored.iter().any(|ignored| ignored == user)
                && matches!(stage(user), None | Some(Stage::Asked))
        };
        let mut people: Vec<_> = names
            .iter()
            .filter(|(user, name)| {
                normalize_search(name).contains(&query) || normalize_search(user).contains(&query)
            })
            .filter(|(user, _)| fits(user))
            .map(|(user, _)| user.clone())
            .collect();
        people.sort_by_cached_key(|user| s.community.short_name(user).to_lowercase());
        people.truncate(MOST);
        if let Some(account) = account(&written)
            && !people.contains(&account)
            && fits(&account)
        {
            people.insert(0, account);
        }
        if people.is_empty() {
            page.message("nobody_found", None, self, metrics, cx);
            return;
        }
        page.heading(self.text("invite_someone", cx), metrics);
        page.text(self.text("only_matrix", cx), metrics, cx);
        let areas = page.grid(people.len(), COLUMNS, |_| metrics.of(CARD), metrics);
        for (user, area) in people.into_iter().zip(areas) {
            needs.people.push(user.clone());
            let invited = stage(&user).is_some();
            let face = Face {
                name: s.community.short_name(&user),
                line: if invited { self.text("invite_sent", cx) } else { user.clone() },
                presence: None,
                calls: false,
                since: None,
                user: user.clone(),
            };
            let card = self.person_card(s, face, metrics, cx);
            if invited {
                // It opens as the others that wait.
                page.put(format!("{FRIEND}{user}"), "people", area, RADIUS, card);
                continue;
            }
            // Only the button invites, for a press on the card not to do it by accident.
            let place = |area: Bounds<Pixels>, element: Div| {
                let place = div().absolute().left(area.left()).top(area.top());
                place.w(area.size.width).h(area.size.height).child(element)
            };
            page.still(place(area, card.pr(metrics.px(ADD + 2. * ADD_ROOM))));
            let side = metrics.px(ADD);
            let button = Bounds::new(
                point(
                    area.right() - side - metrics.px(ADD_ROOM),
                    area.top() + (area.size.height - side) / 2.,
                ),
                size(side, side),
            );
            let since = s.community.friends.waiting_since(&user);
            page.put(
                format!("{PERSON}{user}"),
                "people",
                button,
                12.,
                self.add_face(since, metrics, cx),
            );
        }
        // The letters of the controller cover the end of the list.
        page.height += metrics.of(420.);
    }

    /// The button that invites someone, with the wait around it.
    fn add_face(&self, since: Option<Instant>, metrics: &Metrics, cx: &App) -> Div {
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        div()
            .relative()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .rounded(metrics.px(12.))
            .border_1()
            .border_color(accent.opacity(0.6))
            .bg(accent.opacity(0.16))
            .child(icon_colored("community-add", accent).size(metrics.px(24.)))
            .children(since.map(|since| {
                progress_outline(Progress::Unknown { since }, metrics.px(12.), accent, self.reduced)
            }))
    }

    fn cards(
        &self,
        s: &Shell,
        page: &mut Page,
        faces: Vec<(SharedString, Face)>,
        needs: &mut Needs,
        metrics: &Metrics,
        cx: &App,
    ) {
        let areas = page.grid(faces.len(), COLUMNS, |_| metrics.of(CARD), metrics);
        for ((id, face), area) in faces.into_iter().zip(areas) {
            needs.people.push(face.user.clone());
            page.put(id, "people", area, RADIUS, self.person_card(s, face, metrics, cx));
        }
    }

    fn person_card(&self, s: &Shell, face: Face, metrics: &Metrics, cx: &App) -> Div {
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let away = face.presence == Some(MatrixPresence::Offline);
        let card = s.member_card(&face.user);
        let picture = div()
            .relative()
            .flex_shrink_0()
            .child(avatar(s, &face.user, 54., metrics, cx).when(away, |d| d.opacity(0.5)))
            .children(face.presence.map(|presence| {
                div()
                    .absolute()
                    .right_0()
                    .bottom_0()
                    .size(metrics.px(16.))
                    .rounded_full()
                    .border(metrics.px(3.))
                    .border_color(rgb(colors.surface))
                    .bg(rgb(presence_color(presence)))
            }));
        let line = note(face.line, metrics, cx).when(face.calls, |d| d.text_color(accent));
        let backdrop = card.map_or(Backdrop::None, |card| card.style.backdrop);
        let ink = member_card::ink(backdrop);
        let line = line.when_some(ink, |d, [_, quiet]| d.text_color(quiet));
        div()
            .relative()
            .size_full()
            .px(metrics.px(16.))
            .flex()
            .items_center()
            .gap(metrics.px(14.))
            .rounded(metrics.px(RADIUS))
            .border_1()
            .border_color(if face.calls { accent } else { rgb(colors.border).into() })
            .bg(rgb(colors.surface))
            .children(member_card::backdrop(backdrop, Corners::all(metrics.px(RADIUS - 1.))))
            .when_some(ink, |d, [ink, _]| d.text_color(ink))
            .child(picture)
            .child(
                div().flex_1().min_w_0().flex().child(
                    member_card::label(backdrop, metrics.of(1.))
                        .child(styled_name(s, face.name, card, BODY, metrics, cx))
                        .child(line),
                ),
            )
            .children(face.since.map(|since| {
                progress_outline(
                    Progress::Unknown { since },
                    metrics.px(RADIUS),
                    accent,
                    self.reduced,
                )
            }))
    }
}

/// The account that was written, in the server of the community when it says none.
fn account(written: &str) -> Option<String> {
    let written = written.trim().trim_start_matches('@').to_lowercase();
    let (name, server) = written.split_once(':').unwrap_or((&written, "matrix.org"));
    let fits = |c: char| c.is_ascii_alphanumeric() || "._=-/+".contains(c);
    let whole = name.len() >= 2 && name.chars().all(fits) && server.contains('.');
    let server_fits = server.chars().all(|c| c.is_ascii_alphanumeric() || ".-:".contains(c));
    (whole && server_fits).then(|| format!("@{name}:{server}"))
}

#[cfg(test)]
mod tests {
    use super::account;

    #[test]
    fn an_account_is_understood_with_or_without_its_server() {
        assert_eq!(account(" Ana.B ").as_deref(), Some("@ana.b:matrix.org"));
        assert_eq!(account("@leo:casa.example").as_deref(), Some("@leo:casa.example"));
        for other in ["", "a", "ana maria", "ana:casa", "joão"] {
            assert_eq!(account(other), None, "{other}");
        }
    }
}
