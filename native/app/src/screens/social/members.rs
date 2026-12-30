//! Who is of the community and who is around.
use super::*;
use crate::{screens::community::crt::presence_color, widgets::member_card};
use peligames_desktop::matrix::{
    MatrixPresence, ROOM,
    chat::{Backdrop, Frame, MemberCard, parse_game_activity_name},
    is_person,
};

/// How many pictures the line over the posts has room for.
const FACES: usize = 7;

pub(crate) struct Member {
    pub user: String,
    pub name: String,
    pub presence: MatrixPresence,
    pub game: Option<String>,
}

/// Who plays, who is around and then the others. A friend tells more than the server does.
fn members(s: &Shell) -> Vec<Member> {
    let session = &s.community.session;
    let me = session.user_id.as_deref();
    let friends = s.matrix_friends();
    let room = s.community.channels.rooms.get(ROOM);
    let users = room.into_iter().flat_map(|room| &room.members).map(String::as_str);
    let mut users: Vec<_> = users.chain(me).collect();
    users.sort_unstable();
    users.dedup();
    users.retain(|user| is_person(user) && !session.ignored.iter().any(|other| other == user));
    let mut members: Vec<_> = users
        .into_iter()
        .map(|user| {
            let friend = friends.iter().find(|friend| friend.user == user);
            let known = session.presence.get(user).copied().unwrap_or_default();
            let said = session.presence_msg.get(user);
            let game = || said.and_then(|said| parse_game_activity_name(said));
            let presence = match friend.map(|friend| friend.presence) {
                Some(presence) if presence != MatrixPresence::Offline => presence,
                _ if Some(user) == me => s.matrix_presence_choice(),
                _ => known,
            };
            let game = friend.and_then(|friend| friend.game.clone()).or_else(game);
            Member {
                user: user.to_owned(),
                name: s.community.short_name(user),
                game: game.filter(|_| presence != MatrixPresence::Offline),
                presence,
            }
        })
        .collect();
    members.sort_by_cached_key(|member| {
        let away = member.presence == MatrixPresence::Offline;
        (away, member.game.is_none(), member.name.to_lowercase())
    });
    members
}

/// The picture of a member with how the person is.
fn face(member: &Member, picture: Div, side: f32, look: Look) -> Div {
    div().relative().flex_shrink_0().child(picture).child(
        div()
            .absolute()
            .right_0()
            .bottom_0()
            .size(look.px(side * 0.32))
            .rounded_full()
            .border_2()
            .border_color(look.surface)
            .bg(rgb(presence_color(member.presence))),
    )
}

/// A line of the list, with the look that `card` gives.
pub(crate) fn row(
    s: &Shell,
    member: Member,
    card: Option<MemberCard>,
    look: Look,
    cx: &App,
) -> Div {
    let selector = format!("social-member-{}", member.user);
    dressed(look.row(13.), card, look.px(12.), None)
        .debug_selector(move || selector)
        .min_h(look.px(52.))
        .px(look.px(10.))
        .py(look.px(8.))
        .child(who(s, member, card, look, cx))
}

fn backdrop_of(card: Option<MemberCard>) -> Backdrop {
    card.map_or(Backdrop::None, |card| card.style.backdrop)
}

/// The backdrop of a member under `element`, with the letters that are read over it.
fn dressed(element: Div, card: Option<MemberCard>, round: Pixels, taken: Option<Pixels>) -> Div {
    let backdrop = backdrop_of(card);
    element
        .relative()
        .rounded(round)
        .children(member_card::backdrop_beside(backdrop, Corners::all(round), taken))
        .when_some(member_card::ink(backdrop), |d, [ink, _]| d.text_color(ink))
}

/// The picture of a member with its name and what it plays.
fn who(s: &Shell, member: Member, card: Option<MemberCard>, look: Look, cx: &App) -> Div {
    let backdrop = backdrop_of(card);
    let frame = card.map_or(Frame::None, |card| card.style.frame);
    let quiet = member_card::ink(backdrop).map_or(look.accent, |[_, quiet]| quiet);
    let playing = member.game.as_ref();
    let doing = playing.map(|game| look.shared(s, "playing").replace("{name}", game));
    let picture = look.picture(s, &member.user, 34., frame);
    look.row(13.).flex_1().min_w_0().child(face(&member, picture, 34., look)).child(
        div().flex_1().min_w_0().flex().child(
            member_card::label(backdrop, look.scale)
                .child(look.name(s, member.name, card, cx))
                .children(doing.map(|doing| look.note(doing).truncate().text_color(quiet))),
        ),
    )
}

/// What the buttons take of the end of the profile.
const SIDE: f32 = 116.;

impl Social {
    /// The top of the panel: how the person appears to the others, which leads to where it is
    /// changed, with the buttons that
    /// `post` and `close` over it.
    pub(super) fn profile(
        &self,
        s: &Shell,
        post: Option<Stateful<Div>>,
        close: Stateful<Div>,
        look: Look,
        needs: &mut Needs,
        cx: &Context<Self>,
    ) -> Div {
        let user = s.community.session.user_id.clone().unwrap_or_default();
        needs.people.push(user.clone());
        let member = members(s).into_iter().find(|member| member.user == user);
        let member = member.unwrap_or_else(|| Member {
            name: s.community.short_name(&user),
            presence: MatrixPresence::Offline,
            game: None,
            user: user.clone(),
        });
        let card = s.member_card(&user);
        let solid = |button: Stateful<Div>| {
            member_card::solid(backdrop_of(card), look.px(8.), cx).flex_shrink_0().child(button)
        };
        let edit = look
            .icon_button("social-edit-profile", "library-edit", look.text(s, "edit_profile"))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::Profile)));
        let profile = div()
            .id("social-profile")
            .debug_selector(|| "social-profile".into())
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .cursor_pointer()
            .child(who(s, member, card, look, cx))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::Profile)));
        let side = div()
            .flex_shrink_0()
            .h_full()
            .py(look.px(11.))
            .flex()
            .flex_col()
            .items_end()
            .justify_between()
            .child(look.row(8.).child(solid(edit)).child(solid(close)))
            .children(post.map(solid));
        dressed(look.row(8.), card, px(0.), Some(look.px(SIDE))).child(profile).child(side)
    }

    /// The line over the posts with who is around, which opens the list.
    pub(super) fn around(
        &self,
        s: &Shell,
        look: Look,
        needs: &mut Needs,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut here = members(s);
        here.retain(|member| member.presence != MatrixPresence::Offline);
        needs.people.extend(here.iter().take(FACES).map(|member| member.user.clone()));
        let label = look.text(s, "online_count").replace("{n}", &here.len().to_string());
        let accent = look.accent;
        look.row(9.)
            .id("social-around")
            .debug_selector(|| "social-around".into())
            .px(look.px(12.))
            .py(look.px(9.))
            .rounded(look.px(14.))
            .border_1()
            .border_color(look.border)
            .bg(look.surface)
            .cursor_pointer()
            .hover(move |d| d.border_color(accent.opacity(0.6)))
            .children(
                here.iter()
                    .take(FACES)
                    .map(|member| face(member, look.avatar(s, &member.user, 28.), 28., look)),
            )
            .child(div().flex_1())
            .child(div().flex_shrink_0().font_weight(FontWeight::SEMIBOLD).child(label))
            .child(icon_colored("hub-right", look.muted).size(look.px(15.)))
            .on_click(cx.listener(|s, _, _, cx| s.show(View::Members, cx)))
    }

    pub(super) fn members(&self, s: &Shell, needs: &mut Needs, look: Look, cx: &App) -> Div {
        let (here, away): (Vec<_>, Vec<_>) =
            members(s).into_iter().partition(|m| m.presence != MatrixPresence::Offline);
        needs.people.extend(here.iter().chain(&away).take(60).map(|m| m.user.clone()));
        let group = |key: &str, members: Vec<Member>| {
            let title = format!("{} · {}", look.text(s, key), members.len());
            let away = key == "offline";
            div()
                .flex()
                .flex_col()
                .gap(look.px(4.))
                .child(look.note(title).pb(look.px(4.)).font_weight(FontWeight::SEMIBOLD))
                .children(members.into_iter().map(|member| {
                    let card = s.member_card(&member.user);
                    row(s, member, card, look, cx).when(away, |d| d.opacity(0.55))
                }))
        };
        let nobody = here.is_empty().then(|| look.note(look.text(s, "nobody")));
        div()
            .flex()
            .flex_col()
            .gap(look.px(20.))
            .child(group("online", here).children(nobody))
            .when(!away.is_empty(), |d| d.child(group("offline", away)))
    }
}
