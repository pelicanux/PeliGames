//! The members always in sight, on the side of the window without the dock.
use super::{
    members::{Circle, Member, members},
    *,
};
use peligames_desktop::matrix::{Friend, MatrixPresence};

const BAR: f32 = 264.;
/// A window with less than this for the page does not show them.
const PAGE_ROOM: f32 = 620.;
/// Everything in it is a little smaller than in the panel.
const SMALLER: f32 = 0.92;
/// How many people have their pictures asked for.
const PICTURES: usize = 80;

pub(crate) struct MembersBar {
    shell: WeakEntity<Shell>,
    scroll: ScrollbarState,
    /// Whether who is not around is shown too.
    away: bool,
    /// Whose pictures were asked for.
    asked: Vec<String>,
}

impl Shell {
    /// How wide the members are in a window of this size, or 0 when they are not there.
    pub(crate) fn members_width(&self, window: &Window) -> f32 {
        let connected = self.community.session.user_id.is_some();
        let pinned = self.preferences.matrix.members_pinned && connected;
        let width = BAR * self.preferences.scale;
        if pinned && self.members_fit(window) { width } else { 0. }
    }

    fn members_fit(&self, window: &Window) -> bool {
        let view = f32::from(window.viewport_size().width);
        view - self.sidebar_frame.slot - BAR * self.preferences.scale >= PAGE_ROOM
    }

    /// The members under the button of the community, which leaves the bar of the library.
    pub(crate) fn members_column(&self, cx: &mut Context<Self>) -> Div {
        let colors = palette(cx);
        let on_left = self.dock_position() == Position::Right;
        div()
            .debug_selector(|| "members-bar".into())
            .flex_shrink_0()
            .w(px(self.members_slot))
            .h_full()
            .flex()
            .flex_col()
            .map(|d| if on_left { d.border_r_1() } else { d.border_l_1() })
            .border_color(colors.line)
            .bg(Hsla::from(rgb(colors.background)).opacity(0.84))
            .text_color(rgb(colors.text))
            .child(div().px(px(10.)).pt(px(18.)).pb(px(6.)).child(self.social_button(None, cx).w_full()))
            .child(div().flex_1().min_h_0().child(self.members_bar.clone()))
    }

    /// What the dock and the members take from the width of the page.
    pub(crate) fn sides(&self) -> f32 {
        self.sidebar_frame.slot + self.members_slot
    }

    pub(crate) fn pin_members(&mut self, window: &Window, cx: &mut Context<Self>) {
        let pinned = !self.preferences.matrix.members_pinned;
        self.preferences.matrix.members_pinned = pinned;
        self.save_preferences(cx);
        if pinned {
            self.ensure_matrix_active(cx);
            self.meet_community(cx);
            if !self.members_fit(window) {
                let message = self.i18n.section("social", "members_no_room");
                self.push_notice("info", None, message, None, cx);
            }
        }
        cx.notify();
    }

    /// Opens the panel where `user` can be talked with.
    fn meet_member(&mut self, user: String, cx: &mut Context<Self>) {
        let friend = self.matrix_friends().iter().any(|friend| friend.user == user);
        if !self.social.read(cx).is_open() {
            self.toggle_social(cx);
        }
        self.social.update(cx, |social, cx| {
            if friend {
                return social.open_chat(user, Circle::Friends, cx);
            }
            // Talking with someone new sends an invitation, which has its own button there.
            social.person.update(cx, |field, cx| field.set_content(user, cx));
            social.show(View::Members(Circle::Everyone), cx);
        });
    }
}

impl MembersBar {
    pub fn new(shell: WeakEntity<Shell>) -> Self {
        Self { shell, scroll: ScrollbarState::new(), away: false, asked: vec![] }
    }

    fn line(
        &self,
        s: &Shell,
        member: Member,
        friends: &[Friend],
        look: Look,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let user = member.user.clone();
        let card = s.member_card(&user);
        let friend = friends.iter().find(|friend| friend.user == user);
        let unread = friend.map_or(0, |friend| s.unread_of(friend));
        let (accent, id) = (look.accent, format!("members-bar-{user}"));
        let selector = id.clone();
        div()
            .id(SharedString::from(id))
            .debug_selector(move || selector)
            .rounded(look.px(12.))
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .hover(move |d| d.border_color(accent.opacity(0.7)))
            .child(
                member_row(s, member, card, look)
                    .children((unread > 0).then(|| look.count(unread))),
            )
            .on_click(cx.listener(move |s, _, _, cx| {
                let user = user.clone();
                let _ = s.shell.update(cx, |shell, cx| shell.meet_member(user, cx));
            }))
    }

    /// Asks for the pictures of who was not here before.
    fn bring(&mut self, mut people: Vec<String>, cx: &mut Context<Self>) {
        people.truncate(PICTURES);
        if self.asked == people {
            return;
        }
        self.asked.clone_from(&people);
        let shell = self.shell.clone();
        cx.defer(move |cx| {
            let _ = shell.update(cx, |shell, cx| {
                shell.fetch_member_cards(&people, cx);
                shell.fetch_matrix_avatars(people, cx);
            });
        });
    }
}

impl Render for MembersBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(shell) = self.shell.upgrade() else {
            return div();
        };
        let reduced = shell.read(cx).preferences.reduce_motion;
        let bar = vertical_scrollbar(
            "members-bar-scroll",
            &self.scroll,
            2.,
            |s: &mut Self, hover, _| s.scroll.hover = hover,
            |s, y, _| s.scroll.start_thumb_drag(y),
            reduced,
            cx,
        );
        let s = shell.read(cx);
        let look = Look::of(s.preferences.scale * SMALLER, cx);
        let friends = s.matrix_friends();
        let everyone = members(s, &friends, Circle::Everyone);
        let (here, away): (Vec<_>, Vec<_>) =
            everyone.into_iter().partition(|member| member.presence != MatrixPresence::Offline);
        let seen = here.iter().chain(away.iter().filter(|_| self.away));
        let people: Vec<_> = seen.map(|member| member.user.clone()).collect();
        let (playing, here): (Vec<_>, Vec<_>) =
            here.into_iter().partition(|member| member.game.is_some());
        let title = |key: &str, count: usize| {
            look.note(format!("{} · {count}", look.text(s, key))).font_weight(FontWeight::SEMIBOLD)
        };
        let lines = |people: Vec<Member>| {
            let lines = people.into_iter().map(|one| self.line(s, one, &friends, look, cx));
            div().flex().flex_col().gap(look.px(3.)).children(lines)
        };
        let group = |key: &str, people: Vec<Member>| {
            (!people.is_empty()).then(|| {
                let title = title(key, people.len()).px(look.px(6.));
                div().flex().flex_col().gap(look.px(6.)).child(title).child(lines(people))
            })
        };
        let offline = (!away.is_empty()).then(|| {
            let arrow = if self.away { "chevronUp" } else { "chevronDown" };
            let toggle = look
                .row(6.)
                .id("members-bar-away")
                .debug_selector(|| "members-bar-away".into())
                .px(look.px(6.))
                .cursor_pointer()
                .hover(|d| d.opacity(0.75))
                .child(title("offline", away.len()).flex_1())
                .child(icon_colored(arrow, look.muted).size(look.px(13.)))
                .on_click(cx.listener(|s, _, _, cx| {
                    s.away = !s.away;
                    cx.notify();
                }));
            let shown = self.away.then(|| lines(away).opacity(0.7));
            div().flex().flex_col().gap(look.px(6.)).child(toggle).children(shown)
        });
        let list = div()
            .id("members-bar-list")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll.scroll)
            .p(look.px(10.))
            .flex()
            .flex_col()
            .gap(look.px(16.))
            .children(group("playing_now", playing))
            .children(group("online", here))
            .children(offline);
        let view = div()
            .relative()
            .size_full()
            .text_size(look.px(13.))
            .line_height(look.px(19.))
            .child(list)
            .children(bar);
        let view = drags_thumb(view, |s: &mut Self| &mut s.scroll, cx);
        self.bring(people, cx);
        view
    }
}
