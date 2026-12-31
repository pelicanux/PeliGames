//! The conversations of the panel.
use super::*;
use crate::screens::community::{
    direct::{Piece, TalkChange},
    friends::FriendChange,
};

fn ana(change: TalkChange) -> Option<Event> {
    Some(Event::Talk(made_up::user("ana"), change))
}

pub(super) fn open(window: &mut Window) {
    window.click("social");
    window.click("social-around");
    window.click("social-tab-friends");
    window.click("social-talk-@ana:example.org");
}

#[gpui::test]
fn a_message_goes_with_enter_and_with_its_files(cx: &mut TestAppContext) {
    let mut window = window("chat-send", cx);
    open(&mut window);
    window.cx.simulate_input("Bora jogar?");
    window.press("shift-enter");
    window.cx.simulate_input("Agora");
    window.press("enter");
    let text = Piece::Text("Bora jogar?\nAgora".into());
    assert_eq!(window.last(), ana(TalkChange::Say(vec![text])));
    let empty = |s: &mut Social, cx: &mut Context<Social>| s.chat.field.read(cx).content.is_empty();
    assert!(window.social(empty), "it was sent");

    let asked = window.asked.borrow().len();
    window.press("enter");
    assert_eq!(window.asked.borrow().len(), asked, "there is nothing to send");

    let [log, save] = ["/tmp/jogo.log", "/tmp/save.zip"].map(PathBuf::from);
    window.social(|s, cx| {
        s.add_chat_files(vec![log.clone(), save.clone(), log.clone()]);
        cx.notify();
    });
    window.click("social-chat-remove-0");
    window.click("social-chat-send");
    assert_eq!(window.last(), ana(TalkChange::Say(vec![Piece::File(save)])));
    assert!(!window.shows("social-chat-remove-0"));

    window.click("social-chat-emoji");
    assert!(window.shows("social-chat-write"), "the field stays in sight");
    window.press("escape");
    assert!(window.shows("social-talk-@ana:example.org"), "it goes back to the list");
}

#[gpui::test]
fn what_is_written_to_someone_does_not_go_to_someone_else(cx: &mut TestAppContext) {
    let mut window = window("chat-other", cx);
    open(&mut window);
    window.cx.simulate_input("Segredo");
    window.click("social-back");
    window.click("social-talk-@ana:example.org");
    let written = |s: &mut Social, cx: &mut Context<Social>| s.chat.field.read(cx).content.clone();
    assert_eq!(window.social(written), "Segredo", "it waits for the same person");
    window.click("social-back");
    window.click("social-talk-@bruno:example.org");
    assert_eq!(window.social(written), "");
}

#[gpui::test]
fn an_own_message_is_erased_and_a_file_is_saved(cx: &mut TestAppContext) {
    let mut window = window("chat-menu", cx);
    window.shell.update(window.cx, |shell, _| {
        made_up::say(shell, "ana", "ana", "save.zip", Some("m.file"));
        made_up::say(shell, "ana", "jogador", "Valeu!", None);
    });
    window.click("social");
    assert!(window.shows("social-news"), "a message waits");
    window.click("social-close");
    open(&mut window);
    window.click("social-said-menu-$said0");
    assert!(!window.shows("social-erase-$said0"), "it is of someone else");
    window.press("escape");

    window.click("social-said-menu-$said1");
    window.click("social-erase-$said1");
    assert!(window.shows("social-said-$said1"), "it asks first");
    window.click("social-erase-$said1");
    assert_eq!(window.last(), ana(TalkChange::Erase("$said1".into())));
    assert!(!window.shows("social-said-$said1"));
    assert!(window.shows("social-save-$said0"));
}

#[gpui::test]
fn who_asks_to_talk_is_answered_in_the_conversation(cx: &mut TestAppContext) {
    let mut window = window("chat-door", cx);
    window.click("social");
    window.social(|s, cx| s.visit(made_up::user("davi"), cx));
    assert!(!window.shows("social-chat-write"));
    window.click("social-chat-accept");
    let accepted = FriendChange::Accept { room: "!amizade-davi:example.org".into() };
    assert_eq!(window.last(), Some(Event::Friend(made_up::user("davi"), accepted)));
    assert!(window.shows("social-chat-write"));

    window.click("social-chat-menu");
    window.click("social-end-chat");
    window.click("social-end-chat");
    assert!(window.shows("social-chat-begin") && !window.shows("social-chat-write"));
}

#[gpui::test]
fn a_new_message_is_told_and_opens_the_conversation(cx: &mut TestAppContext) {
    let mut window = window("chat-notice", cx);
    let room = "!amizade-ana:example.org";
    window.shell.update(window.cx, |shell, cx| {
        let said = made_up::say(shell, "ana", "ana", "Oi!", None);
        shell.tell_message(room, &said, cx);
        shell.tell_message(room, &said, cx);
        let notices: Vec<_> = shell.chrome_ui.store.items.iter().collect();
        assert_eq!(notices.len(), 1, "it is told once");
        assert_eq!(notices[0].source.as_deref(), Some("Ana"));
        assert_eq!(notices[0].message.as_deref(), Some("Oi!"));
        shell.open_talk_of(room, cx);
    });
    window.cx.run_until_parked();
    assert!(window.shows("social-chat") && window.shows("social-said-$said0"));
}

#[gpui::test]
fn a_long_message_is_read_to_its_end(cx: &mut TestAppContext) {
    let mut window = window("chat-long", cx);
    let text =
        "Vi sim, ficou bem mais leve aqui. Quer jogar mais tarde? Depois te chamo. ".repeat(3);
    window.shell.update(window.cx, |shell, _| {
        made_up::say(shell, "ana", "jogador", &text, None);
    });
    open(&mut window);
    let [bubble, words] =
        ["social-said-$said0", "social-words"].map(|id| window.cx.debug_bounds(id).unwrap());
    assert!(words.size.height > px(60.), "it takes many lines");
    assert!(bubble.bottom() >= words.bottom() && bubble.right() >= words.right());
    let panel = window.cx.debug_bounds("social-chat").unwrap();
    assert!(panel.right() - bubble.right() < px(30.), "an own one is on the right");
}
