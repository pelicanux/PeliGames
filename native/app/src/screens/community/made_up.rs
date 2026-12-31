//! A community with made-up people, for the tests of the screens that show it.
use super::channels::CommunityRoom;
use crate::state::Shell;
use peligames_desktop::{
    connections::Service,
    matrix::{
        CallMemberEntry, ChatMessage, FRIENDSHIP_ROOM_TYPE, FriendNews, MatrixPresence, Found,
        Membership, Notice, Opening, ROOM, RoomInfo, RoomNews, Signal, TemporaryNews,
        chat::{
            CardStyle, Cartridge, GALLERY_ROOM_TYPE, MediaKind, MemberCard, MemberKind,
            MorePicture, now_ms,
        },
    },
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
        more: vec![],
        reactions: Default::default(),
    }
}

/// `sender` says `text`, or sends a file of this kind and with this name, in the conversation with
/// `friend`. Returns the message.
pub fn say(
    shell: &mut Shell,
    friend: &str,
    sender: &str,
    text: &str,
    file: Option<&str>,
) -> String {
    let room = shell.community.channels.rooms.get_mut(&friendship(friend)).unwrap();
    let id = format!("$said{}", room.messages.len());
    let mut said = message(&id, sender, 30 - room.messages.len() as i64);
    said.body = text.into();
    if let Some(kind) = file {
        said.msgtype = kind.into();
        said.filename = Some(text.into());
        said.url = Some(format!("mxc://example.org/{text}"));
        said.size = Some(3_400_000);
    }
    room.messages.push(said);
    if sender != "jogador" {
        room.unread += 1;
    }
    id
}

/// Opens the room of the posts, with one of each of `posts`: who, what and the game. The first is
/// the newest and has a like of Ana and a comment of Bruno.
pub fn open_gallery(shell: &mut Shell, posts: &[(&str, &str, Option<&str>)]) {
    add_room(shell, GALLERY, "PeliSocial", Some(GALLERY_ROOM_TYPE));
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
    comment(shell, "bruno", "Que lugar lindo!");
}

/// The first post gets `count` more pictures.
pub fn more_pictures(shell: &mut Shell, count: usize) {
    let post = &mut shell.community.channels.rooms.get_mut(GALLERY).unwrap().messages[0];
    let picture = |index| MorePicture {
        kind: MediaKind::Picture,
        url: format!("mxc://example.org/0-{index}"),
    };
    post.more = (1..=count).map(picture).collect();
}

/// `sender` says something about the first post.
pub fn comment(shell: &mut Shell, sender: &str, text: &str) {
    let id = if sender == "bruno" { "$comment".into() } else { format!("$comment-{sender}") };
    let mut comment = message(&id, sender, 2);
    comment.body = text.into();
    comment.reply_to = Some("$post0".into());
    shell.community.channels.rooms.get_mut(GALLERY).unwrap().messages.push(comment);
}

/// Everyone is in the main room of the community, with an account of the bridge to Discord.
pub fn gather(shell: &mut Shell) {
    add_room(shell, ROOM, "PeliGames", None);
    let room = shell.community.channels.rooms.get_mut(ROOM).unwrap();
    let names = ["jogador", "ana", "bruno", "clara", "davi", "elisa", "fabio", "_discord_42"];
    room.members.extend(names.map(user));
}

/// `name` is in the call of the friendship.
pub fn call_from(shell: &mut Shell, name: &str) {
    let room = shell.community.channels.rooms.get_mut(&friendship(name)).unwrap();
    room.call_members = vec![call_entry(name)];
}

pub fn call_entry(name: &str) -> CallMemberEntry {
    CallMemberEntry {
        state_key: user(name),
        user_id: user(name),
        device_id: "PC".into(),
        expires_at_ms: now_ms() + 600_000,
    }
}

/// `name` opened a temporary voice room, called `called`, and is in it. Returns the room.
pub fn voice_room(shell: &mut Shell, name: &str, called: &str) -> String {
    let id = format!("!sala-{name}:example.org");
    let notice = Notice { place: ROOM.into(), event: format!("$sala-{name}") };
    let opening = Opening { room: id.clone(), owner: user(name), notice };
    let temporary = &mut shell.community.temporary;
    temporary.apply(TemporaryNews { opened: vec![opening], withdrawn: vec![] });
    let found = Found { name: called.into(), owner: user(name), people: vec![user(name)] };
    temporary.book.inspected(&id, Some(found), now_ms());
    id
}

/// The benefit that opens what is of the members.
pub fn entitle(shell: &mut Shell, benefit: &str) {
    let card = &mut shell.connections.cards[Service::Discord.index()];
    card.expires = Some(now_ms() as u64 + 600_000);
    card.benefit = Some(benefit.into());
}

/// Someone else with the proof of being a member, for `left` milliseconds more.
pub fn member(shell: &mut Shell, name: &str, style: CardStyle, left: i64) {
    let until_ms = (now_ms() + left) as u64;
    let card = MemberCard {
        style,
        kind: MemberKind::Member,
        cartridge: Some(Cartridge::after(180)),
        until_ms,
    };
    shell.community.cards.know(user(name), card);
}

/// Changes the post number `index` into one with another kind of file, or with none.
pub fn becomes(shell: &mut Shell, index: usize, file: Option<(&str, &str)>) {
    let room = shell.community.channels.rooms.get_mut(GALLERY).unwrap();
    let id = format!("$post{index}");
    let post = room.messages.iter_mut().find(|message| message.id == id).unwrap();
    match file {
        Some((kind, mime)) => {
            post.msgtype = kind.into();
            post.mimetype = Some(mime.into());
            // The preview is what the picture was.
            post.thumbnail_url = post.url.replace(format!("mxc://example.org/file-{index}"));
        }
        None => {
            post.msgtype = "m.text".into();
            post.url = None;
        }
    }
}

/// A game of the library, which was never played.
pub fn game(name: &str) -> peligames_desktop::library::LibraryGame {
    peligames_desktop::library::LibraryGame::from_info(peligames_desktop::GameInfo {
        name: name.into(),
        path: format!("/fixture/{name}"),
        app_id: None,
        cover_url: None,
        launcher: "PeliGames".into(),
    })
}
