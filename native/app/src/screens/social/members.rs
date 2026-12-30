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
    let style = card.map(|card| card.style);
    let backdrop = style.map_or(Backdrop::None, |style| style.backdrop);
    let frame = style.map_or(Frame::None, |style| style.frame);
    let quiet = member_card::ink(backdrop).map_or(look.accent, |[_, quiet]| quiet);
    let playing = member.game.as_ref();
    let doing = playing.map(|game| look.shared(s, "playing").replace("{name}", game));
    let picture = look.picture(s, &member.user, 34., frame);
    let selector = format!("social-member-{}", member.user);
    look.row(13.)
        .debug_selector(move || selector)
        .relative()
        .min_h(look.px(52.))
        .px(look.px(10.))
        .py(look.px(8.))
        .rounded(look.px(12.))
        .children(member_card::backdrop(backdrop, Corners::all(look.px(12.))))
        .when_some(member_card::ink(backdrop), |d, [ink, _]| d.text_color(ink))
        .child(face(&member, picture, 34., look))
        .child(
            div().flex_1().min_w_0().flex().child(
                member_card::label(backdrop, look.scale)
                    .child(look.name(s, member.name, card, cx))
                    .children(doing.map(|doing| look.note(doing).truncate().text_color(quiet))),
            ),
        )
}

impl Social {
    /// How the person appears to the others, which leads to where it is changed.
    pub(super) fn profile(
        &self,
        s: &Shell,
        look: Look,
        needs: &mut Needs,
        cx: &Context<Self>,
    ) -> Option<Stateful<Div>> {
        let user = s.community.session.user_id.clone()?;
        needs.people.push(user.clone());
        let member = members(s).into_iter().find(|member| member.user == user);
        let member = member.unwrap_or_else(|| Member {
            name: s.community.short_name(&user),
            presence: MatrixPresence::Offline,
            game: None,
            user: user.clone(),
        });
        let card = s.member_card(&user);
        let backdrop = card.map_or(Backdrop::None, |card| card.style.backdrop);
        let edit =
            look.icon_button("social-edit-profile", "library-edit", look.text(s, "edit_profile"));
        let accent = look.accent;
        Some(
            row(s, member, card, look, cx)
                .id("social-profile")
                .debug_selector(|| "social-profile".into())
                .border_1()
                .border_color(look.border)
                .cursor_pointer()
                .hover(move |d| d.border_color(accent.opacity(0.6)))
                .child(member_card::solid(backdrop, look.px(8.), cx).flex_shrink_0().child(edit))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::Profile))),
        )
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
