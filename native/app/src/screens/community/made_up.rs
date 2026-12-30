//! A community with made-up people, for the tests of the screens that show it.
use super::channels::CommunityRoom;
use crate::state::Shell;
use peligames_desktop::matrix::{
    CallMemberEntry, ChatMessage, FRIENDSHIP_ROOM_TYPE, FriendNews, MatrixPresence, Membership,
    RoomInfo, RoomNews, Signal,
    chat::{GALLERY_ROOM_TYPE, now_ms},
};

pub const GALLERY: &str = "!prints:example.org";
pub const VOICE: &str = "!voz:example.org";

pub fn user(name: &str) -> String {
    format!("@{name}:example.org")
}

fn friendship(name: &str) -> String {
    format!("!amizade-{name}:example.org")
}

/// Ana plays, Bruno is away, Clara is offline, Davi asks to be a friend and Elisa was asked.
/// Fábio is only of the community.
pub fn connect(shell: &mut Shell) {
    shell.preferences.connections.sound_enabled = false;
    let session = &mut shell.community.session;
    session.user_id = Some(user("jogador"));
    session.ready = true;
    for name in ["jogador", "Ana", "Bruno", "Clara", "Davi", "Elisa", "Fábio"] {
        let account = peligames_desktop::monitoring::normalize_search(name);
        session.names.insert(user(&account), name.into());
    }
    let joined = |name: &str| RoomNews {
        room: friendship(name),
        friendship: Some(true),
        inviter: None,
        members: vec![(user(name), Membership::Joined)],
    };
    let invited =
        |name| RoomNews { members: vec![(user(name), Membership::Invited)], ..joined(name) };
    let asks = |name| RoomNews { inviter: Some(user(name)), members: vec![], ..joined(name) };
    let status = |name, presence, game: Option<&str>| {
        let game = game.map(str::to_owned);
        (user(name), Signal { presence, game, sent_ms: now_ms(), ..Default::default() })
    };
    shell.community.friends.apply(FriendNews {
        rooms: vec![
            joined("ana"),
            joined("bruno"),
            joined("clara"),
            asks("davi"),
            invited("elisa"),
        ],
        left: vec![],
        signals: vec![
            status("ana", MatrixPresence::Online, Some("Game 01")),
            status("bruno", MatrixPresence::Idle, None),
        ],
    });
    for name in ["ana", "bruno", "clara"] {
        add_room(shell, &friendship(name), "", Some(FRIENDSHIP_ROOM_TYPE));
    }
    add_room(shell, VOICE, "Voz geral", Some("org.matrix.msc3417.call"));
}

fn add_room(shell: &mut Shell, id: &str, name: &str, kind: Option<&str>) {
    let info = RoomInfo {
        room_id: id.into(),
        name: name.into(),
        room_type: kind.map(str::to_owned),
        joined: true,
        ..Default::default()
    };
    let channels = &mut shell.community.channels;
    if kind != Some(FRIENDSHIP_ROOM_TYPE) {
        channels.room_list.push(info.clone());
    }
    channels.rooms.insert(id.into(), CommunityRoom { info, ..Default::default() });
}

fn message(id: &str, sender: &str, minutes: i64) -> ChatMessage {
    ChatMessage {
        id: id.into(),
        sender: user(sender),
        ts: now_ms() - minutes * 60_000,
        msgtype: "m.text".into(),
        body: String::new(),
        edited: false,
        reply_to: None,
        url: None,
        thumbnail_url: None,
        mimetype: None,
        filename: None,
        size: None,
        game: None,
        reactions: Default::default(),
    }
}

/// Opens the room of the posts, with one of each of `posts`: who, what and the game. The first is
/// the newest and has a like of Ana and a comment of Bruno.
pub fn open_gallery(shell: &mut Shell, posts: &[(&str, &str, Option<&str>)]) {
    add_room(shell, GALLERY, "Prints dos jogos", Some(GALLERY_ROOM_TYPE));
    let room = shell.community.channels.rooms.get_mut(GALLERY).unwrap();
    for (index, (sender, caption, game)) in posts.iter().enumerate() {
        let mut post = message(&format!("$post{index}"), sender, 5 + index as i64 * 95);
        post.msgtype = "m.image".into();
        post.body = (*caption).into();
        post.url = Some(format!("mxc://example.org/{index}"));
        post.game = game.map(str::to_owned);
        if index == 0 {
            post.reactions.insert("❤️".into(), vec![(user("ana"), "$like".into())]);
        }
        room.messages.push(post);
    }
    let mut comment = message("$comment", "bruno", 2);
    comment.body = "Que lugar lindo!".into();
    comment.reply_to = Some("$post0".into());
    room.messages.push(comment);
}

/// `name` is in the call of the friendship.
pub fn call_from(shell: &mut Shell, name: &str) {
    let room = shell.community.channels.rooms.get_mut(&friendship(name)).unwrap();
    room.call_members = vec![CallMemberEntry {
        state_key: user(name),
        user_id: user(name),
        device_id: "PC".into(),
        expires_at_ms: now_ms() + 600_000,
    }];
}
