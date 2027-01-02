//! Channels domain state, room list/selection, room settings, and channel operations.
use super::settings_change;
use crate::{
    screens::community::{chat::state::message_mentions_me, crt::MenuAnchor},
    state::Shell,
    widgets::input::TextInput,
};
use gpui::*;
use peligames_desktop::{
    matrix::{
        CallMemberEntry, ChannelChange, ChannelKind, ChannelSettings, ChatMessage, PREMIUM_ROOM,
        ROOM, RoomInfo, RoomSyncDelta, TimelineItem, is_temporary,
    },
    preferences::Preferences,
};
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ChannelEditTab {
    #[default]
    Overview,
    Permissions,
    Roles,
    Invite,
}

#[derive(Clone, Debug, Default)]
pub struct CommunityRoom {
    pub info: RoomInfo,
    pub messages: Vec<ChatMessage>,
    pub prev_batch: Option<String>,
    pub loading_older: bool,
    pub unread: u32,
    pub typing: Vec<String>,
    pub call_members: Vec<CallMemberEntry>,
    pub members: BTreeSet<String>,
    pub space_children: HashMap<String, Option<String>>,
    /// It ends when everybody leaves, and is in no list of channels.
    pub temporary: bool,
    pub reactions_by_event: HashMap<String, (String, String, String)>, // reaction_event_id -> (target, key, sender)
}

impl CommunityRoom {
    fn is_friendship(&self) -> bool {
        self.info.joined
            && self.info.room_type.as_deref()
                == Some(peligames_desktop::matrix::FRIENDSHIP_ROOM_TYPE)
    }

    /// Applies what changes a message. A reaction is kept until its message is known.
    fn apply(&mut self, item: TimelineItem) {
        let message = |messages: &mut Vec<ChatMessage>, id: &str| {
            messages.iter().position(|message| message.id == id)
        };
        match item {
            TimelineItem::Message(_) => {}
            TimelineItem::Edit { target, body } => {
                if let Some(index) = message(&mut self.messages, &target) {
                    self.messages[index].body = body;
                    self.messages[index].edited = true;
                }
            }
            TimelineItem::Redaction { target } => {
                self.messages.retain(|message| message.id != target);
                if let Some((reacted, key, _)) = self.reactions_by_event.remove(&target)
                    && let Some(index) = message(&mut self.messages, &reacted)
                    && let Some(list) = self.messages[index].reactions.get_mut(&key)
                {
                    list.retain(|(_, event)| *event != target);
                    if list.is_empty() {
                        self.messages[index].reactions.remove(&key);
                    }
                }
            }
            TimelineItem::Reaction {
                event_id,
                target,
                key,
                sender,
            } => {
                if let Some(index) = message(&mut self.messages, &target) {
                    let list = self.messages[index]
                        .reactions
                        .entry(key.clone())
                        .or_default();
                    if !list.iter().any(|(_, event)| *event == event_id) {
                        list.push((sender.clone(), event_id.clone()));
                    }
                }
                self.reactions_by_event
                    .insert(event_id, (target, key, sender));
            }
        }
    }

    /// Puts an older page of the history before what is known.
    pub fn prepend(&mut self, page: Vec<TimelineItem>) {
        let (messages, changes): (Vec<_>, Vec<_>) = page
            .into_iter()
            .partition(|item| matches!(item, TimelineItem::Message(_)));
        let mut older: Vec<_> = messages
            .into_iter()
            .filter_map(|item| match item {
                TimelineItem::Message(message) => Some(message),
                _ => None,
            })
            .filter(|message| !self.messages.iter().any(|known| known.id == message.id))
            .collect();
        older.append(&mut self.messages);
        self.messages = older;
        let known =
            self.reactions_by_event
                .clone()
                .into_iter()
                .map(|(event_id, (target, key, sender))| TimelineItem::Reaction {
                    event_id,
                    target,
                    key,
                    sender,
                });
        for change in changes.into_iter().chain(known) {
            self.apply(change);
        }
    }
}

#[derive(Clone, Debug)]
pub struct ChannelMenuState {
    pub room_id: String,
    pub anchor: MenuAnchor,
}

pub struct ChannelSettingsModalState {
    pub room_id: String,
    pub tab: ChannelEditTab,
    pub loading: bool,
    pub saving: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub settings: Option<ChannelSettings>,
    pub name_input: Entity<TextInput>,
    pub topic_input: Entity<TextInput>,
    pub role_user_input: Entity<TextInput>,
    pub invite_input: Entity<TextInput>,
    pub join_rule: String,
    pub permissions_draft: HashMap<String, i64>,
    pub users_draft: Vec<(String, i64)>,
    pub scroll: ScrollHandle,
}

impl ChannelSettingsModalState {
    /// Shows what the room has, dropping the drafts.
    pub fn load(&mut self, settings: ChannelSettings, cx: &mut App) {
        self.name_input
            .update(cx, |i, cx| i.set_content(settings.name.clone(), cx));
        self.topic_input
            .update(cx, |i, cx| i.set_content(settings.topic.clone(), cx));
        self.join_rule = settings.join_rule.clone();
        self.permissions_draft = settings.permissions.clone();
        self.users_draft = settings.users.clone();
        self.settings = Some(settings);
    }

    /// What saving the open tab would send, if anything.
    pub fn pending_change(&self, cx: &App) -> Option<ChannelChange> {
        let settings = self.settings.as_ref()?;
        match self.tab {
            ChannelEditTab::Overview => settings_change::overview_change(
                settings,
                &self.name_input.read(cx).content,
                &self.topic_input.read(cx).content,
                &self.join_rule,
            ),
            ChannelEditTab::Permissions => {
                settings_change::permissions_change(settings, &self.permissions_draft)
            }
            ChannelEditTab::Roles => settings_change::roles_change(settings, &self.users_draft),
            ChannelEditTab::Invite => None,
        }
    }
}

pub struct ChannelsState {
    pub hierarchy_rooms: Vec<RoomInfo>,
    pub room_list: Vec<RoomInfo>,
    pub rooms: HashMap<String, CommunityRoom>,
    /// The room and the message of what friends said and was not told yet.
    pub friend_messages: Vec<(String, String)>,
    pub selected_room: String,
    pub refreshing_rooms: bool,
    pub busy: bool,
    pub create_channel_kind: Option<ChannelKind>,
    /// The name of a temporary voice room is being written in the same field.
    pub naming_temporary: bool,
    pub create_channel_input: Entity<TextInput>,
    pub delete_channel_confirm: Option<String>,
    pub channel_menu: Option<ChannelMenuState>,
    pub channel_settings_modal: Option<ChannelSettingsModalState>,
    pub sidebar_scroll: crate::widgets::scrollbar::ScrollbarState,
    pub premium_checking: bool,
    pub premium_granted: bool,
    pub premium_error: Option<String>,
    pub refresh_task: Option<Task<()>>,
    pub members_task: Option<Task<()>>,
    pub premium_task: Option<Task<()>>,
    pub read_task: Option<Task<()>>,
    pub op_task: Option<Task<()>>,
}

impl ChannelsState {
    pub fn new(cx: &mut App, prefs: &Preferences) -> Self {
        let scale = prefs.scale * super::super::crt::letters();
        let create_channel_input = cx.new(|cx| {
            let mut input = TextInput::new("channel-name", cx);
            input.compact_chrome = true;
            input.compact_font_family = super::super::crt::lettering().into();
            input.compact_font_size = 15.0 * scale;
            input.set_max_len(Some(80));
            input
        });
        Self {
            hierarchy_rooms: Vec::new(),
            room_list: Vec::new(),
            rooms: HashMap::new(),
            friend_messages: Vec::new(),
            selected_room: prefs
                .matrix
                .last_room
                .clone()
                .unwrap_or_else(|| ROOM.to_string()),
            refreshing_rooms: false,
            busy: false,
            create_channel_kind: None,
            naming_temporary: false,
            create_channel_input,
            delete_channel_confirm: None,
            channel_menu: None,
            channel_settings_modal: None,
            sidebar_scroll: Default::default(),
            premium_checking: false,
            premium_granted: false,
            premium_error: None,
            refresh_task: None,
            members_task: None,
            premium_task: None,
            read_task: None,
            op_task: None,
        }
    }

    pub fn current_room(&self) -> Option<&CommunityRoom> {
        self.rooms.get(&self.selected_room)
    }

    /// The selected room is in no list of the community: a friendship or a temporary one.
    fn outside_the_lists(&self) -> bool {
        self.current_room()
            .is_some_and(|room| room.is_friendship() || room.temporary)
    }

    pub fn select_room(&mut self, room_id: &str) {
        self.selected_room = room_id.to_string();
    }

    pub fn can_create_channels(&self, me: Option<&str>) -> bool {
        let Some(me) = me else {
            return false;
        };
        let Some(community) = self.rooms.get(ROOM) else {
            return false;
        };
        community.info.joined && !me.is_empty() && community.info.my_power >= 50
    }

    pub fn can_edit_channel(&self, me: Option<&str>, room_id: &str) -> bool {
        if self.can_create_channels(me) {
            return true;
        }
        self.rooms
            .get(room_id)
            .is_some_and(|r| r.info.joined && r.info.my_power >= 50)
    }

    pub fn apply_rooms_sync(
        &mut self,
        initial: bool,
        me: &str,
        left_rooms: Vec<String>,
        joined: Vec<RoomSyncDelta>,
        names: &mut HashMap<String, String>,
        ignored: &[String],
        notified_events: &mut HashSet<String>,
    ) -> (Vec<(String, String, String, String, String)>, bool) {
        for left_id in left_rooms {
            if let Some(entry) = self.rooms.get_mut(&left_id) {
                entry.info.joined = false;
            }
        }

        let mut mentions = Vec::new();
        let mut friend_messages = Vec::new();
        let mut selected_appended = false;
        for delta in joined {
            for (user, name) in delta.display_names {
                names.insert(user, name);
            }
            let room_id = delta.room_id.clone();
            let entry = self.rooms.entry(room_id.clone()).or_default();
            if entry.info.room_id.is_empty() {
                entry.info.room_id = room_id.clone();
            }
            if let Some(name) = delta.name {
                entry.info.name = name;
            }
            if let Some(topic) = delta.topic {
                entry.info.topic = topic;
            }
            if let Some(room_type) = delta.room_type {
                entry.info.room_type = room_type;
            }
            if delta.create_event.as_ref().is_some_and(is_temporary) {
                entry.temporary = true;
            }
            if delta.encrypted {
                entry.info.encrypted = true;
            }
            entry.info.joined = true;
            if let Some(pb) = delta.timeline_prev_batch
                && entry.prev_batch.is_none()
            {
                entry.prev_batch = Some(pb);
            }
            if let Some(unread) = delta.unread_count {
                entry.unread = unread as u32;
            }
            if let Some(typing) = delta.typing_users {
                entry.typing = typing;
            }
            for (child, ord) in delta.space_children {
                if ord.is_some() {
                    entry.space_children.insert(child, ord);
                } else {
                    entry.space_children.remove(&child);
                }
            }
            for member in delta.joined_users {
                entry.members.insert(member);
            }
            for member in delta.left_users {
                entry.members.remove(&member);
            }
            for (state_key, entries) in delta.call_members_updates {
                entry.call_members.retain(|m| m.state_key != state_key);
                entry.call_members.extend(entries);
            }
            let room_name = if entry.info.name.is_empty() {
                if room_id == ROOM {
                    "Pelicanux".to_string()
                } else {
                    room_id.clone()
                }
            } else {
                entry.info.name.clone()
            };
            let my_display = names.get(me).cloned();
            let mut appended_new = false;
            let mut told = None;
            for item in delta.timeline_events {
                match item {
                    TimelineItem::Message(msg) => {
                        let new = !initial
                            && msg.sender != me
                            && !entry.messages.iter().any(|m| m.id == msg.id);
                        if new && entry.is_friendship() {
                            // Of many that arrive together, only the last one is told.
                            told = Some(msg.id.clone());
                        } else if new
                            && !ignored.contains(&msg.sender)
                            && !notified_events.contains(&msg.id)
                            && message_mentions_me(&msg.body, me, my_display.as_deref())
                        {
                            notified_events.insert(msg.id.clone());
                            let sender_name = names
                                .get(&msg.sender)
                                .cloned()
                                .unwrap_or_else(|| msg.sender.clone());
                            mentions.push((
                                room_id.clone(),
                                room_name.clone(),
                                sender_name,
                                msg.id.clone(),
                                msg.body.clone(),
                            ));
                        }
                        if !entry.messages.iter().any(|m| m.id == msg.id) {
                            entry.messages.push(msg);
                            appended_new = true;
                        }
                    }
                    change => entry.apply(change),
                }
            }
            friend_messages.extend(told.map(|message| (room_id.clone(), message)));
            if appended_new && self.selected_room == room_id {
                selected_appended = true;
            }
        }

        self.rebuild_room_list();
        self.friend_messages.extend(friend_messages);
        (mentions, selected_appended)
    }

    pub fn rebuild_room_list(&mut self) {
        if !self.hierarchy_rooms.is_empty() {
            let list: Vec<RoomInfo> = self
                .hierarchy_rooms
                .iter()
                .filter(|r| !r.room_id.is_empty() && !r.is_space() && r.room_id != ROOM)
                .map(|hr| {
                    let mut info = hr.clone();
                    if let Some(live) = self.rooms.get(&hr.room_id) {
                        info.joined = info.joined || live.info.joined;
                        info.encrypted = info.encrypted || live.info.encrypted;
                        info.can_invite = live.info.can_invite;
                        info.can_redact = live.info.can_redact;
                        info.can_kick = live.info.can_kick;
                        info.can_ban = live.info.can_ban;
                        info.can_manage = live.info.can_manage;
                        info.can_send = live.info.can_send;
                        info.my_power = live.info.my_power;
                        info.creator_or_unlimited = live.info.creator_or_unlimited;
                        if (info.name.is_empty() || info.name == info.room_id)
                            && !live.info.name.is_empty()
                        {
                            info.name = live.info.name.clone();
                        }
                        if info.topic.is_empty() && !live.info.topic.is_empty() {
                            info.topic = live.info.topic.clone();
                        }
                        if info.room_type.is_none() && live.info.room_type.is_some() {
                            info.room_type = live.info.room_type.clone();
                        }
                    }
                    info
                })
                .collect();
            self.room_list = list;
            if !self.room_list.is_empty()
                && !self.outside_the_lists()
                && !self
                    .room_list
                    .iter()
                    .any(|r| r.room_id == self.selected_room)
            {
                self.selected_room = self
                    .room_list
                    .iter()
                    .find(|r| !r.is_voice())
                    .unwrap_or(&self.room_list[0])
                    .room_id
                    .clone();
            }
            return;
        }

        let space_hierarchy: HashMap<String, Option<String>> = self
            .rooms
            .get(ROOM)
            .map(|r| r.space_children.clone())
            .unwrap_or_default();
        let active_space_children: HashSet<String> = space_hierarchy
            .iter()
            .filter_map(|(id, ord)| ord.as_ref().map(|_| id.clone()))
            .collect();
        let root_is_space = self
            .rooms
            .get(ROOM)
            .is_some_and(|r| r.info.is_space() || !active_space_children.is_empty());

        let mut list: Vec<RoomInfo> = self
            .rooms
            .values()
            .filter(|r| {
                if r.info.room_id.is_empty()
                    || r.info.is_space()
                    || r.is_friendship()
                    || r.temporary
                    || r.info.name.is_empty()
                {
                    return false;
                }
                if root_is_space {
                    r.info.room_id != ROOM && active_space_children.contains(&r.info.room_id)
                } else {
                    true
                }
            })
            .map(|r| {
                let mut info = r.info.clone();
                if let Some(Some(ord)) = space_hierarchy.get(&info.room_id)
                    && info.order.is_none()
                {
                    info.order = Some(ord.clone());
                }
                info
            })
            .collect();
        list.sort_by(|a, b| {
            let weight = |r: &RoomInfo| -> (u8, String, String) {
                if r.room_id == ROOM {
                    (0, String::new(), r.room_id.clone())
                } else if !r.is_voice() {
                    (
                        2,
                        r.order.clone().unwrap_or_else(|| "zzz".into()),
                        r.name.to_lowercase(),
                    )
                } else {
                    (
                        3,
                        r.order.clone().unwrap_or_else(|| "zzz".into()),
                        r.name.to_lowercase(),
                    )
                }
            };
            weight(a).cmp(&weight(b))
        });
        self.room_list = list;
        if !self.room_list.is_empty()
            && !self.outside_the_lists()
            && !self
                .room_list
                .iter()
                .any(|r| r.room_id == self.selected_room)
        {
            self.selected_room = self
                .room_list
                .iter()
                .find(|r| !r.is_voice())
                .unwrap_or(&self.room_list[0])
                .room_id
                .clone();
        }
    }

    pub fn reset(&mut self) {
        self.refresh_task = None;
        self.members_task = None;
        self.premium_task = None;
        self.read_task = None;
        self.op_task = None;
        self.rooms.clear();
        self.friend_messages.clear();
        self.hierarchy_rooms.clear();
        self.room_list.clear();
        self.selected_room = ROOM.to_string();
        self.refreshing_rooms = false;
        self.busy = false;
        self.create_channel_kind = None;
        self.naming_temporary = false;
        self.delete_channel_confirm = None;
        self.channel_menu = None;
        self.channel_settings_modal = None;
        self.premium_checking = false;
        self.premium_granted = false;
        self.premium_error = None;
    }
}

/// How long until the community is asked for again, when the server did not answer.
const REFRESH_RETRY: std::time::Duration = std::time::Duration::from_secs(10);

impl Shell {
    pub fn refresh_matrix_rooms(&mut self, cx: &mut Context<Self>) {
        if self.community.channels.refreshing_rooms || cfg!(test) {
            return;
        }
        if self.community.session.user_id.is_none() {
            return;
        }
        self.community.channels.refreshing_rooms = true;
        let host = self.services.clone();
        let selected = self.community.channels.selected_room.clone();
        cx.notify();
        self.community.channels.refresh_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let known = host.matrix_community_rooms()?;
                    let space_summary = host.matrix_room_state(ROOM).ok();
                    let target_sel =
                        if selected != ROOM && known.iter().any(|r| r.room_id == selected) {
                            selected
                        } else {
                            known
                                .iter()
                                .find(|r| !r.is_voice())
                                .or_else(|| known.first())
                                .map(|r| r.room_id.clone())
                                .unwrap_or(selected)
                        };
                    let selected_summary = if target_sel != ROOM
                        && known.iter().any(|r| r.room_id == target_sel && r.joined)
                    {
                        host.matrix_room_state(&target_sel).ok()
                    } else {
                        None
                    };
                    let selected_members = if target_sel != ROOM
                        && known.iter().any(|r| r.room_id == target_sel && r.joined)
                    {
                        host.matrix_joined_members(&target_sel).unwrap_or_default()
                    } else {
                        HashMap::new()
                    };
                    Ok::<_, String>((
                        known,
                        space_summary,
                        target_sel,
                        selected_members,
                        selected_summary,
                    ))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.channels.refreshing_rooms = false;
                s.community.channels.refresh_task = None;
                if let Ok((known, space_sum, sel, sel_members, sel_sum)) = result {
                    if let Some(space_sum) = space_sum {
                        let space_entry = s
                            .community
                            .channels
                            .rooms
                            .entry(ROOM.to_string())
                            .or_default();
                        space_entry.info.room_id = ROOM.to_string();
                        space_entry.info.room_type =
                            space_sum.room_type.clone().or(Some("m.space".into()));
                        space_entry.info.my_power = space_sum.my_power;
                        space_entry.space_children = space_sum.space_children;
                        if !space_sum.name.is_empty() {
                            space_entry.info.name = space_sum.name;
                        }
                        for (user, name) in space_sum.display_names {
                            s.community.session.names.insert(user, name);
                        }
                    }
                    for (user, name) in sel_members {
                        s.community.session.names.insert(user.clone(), name);
                        if let Some(r) = s.community.channels.rooms.get_mut(&sel) {
                            r.members.insert(user);
                        }
                    }
                    for info in &known {
                        let room_entry = s
                            .community
                            .channels
                            .rooms
                            .entry(info.room_id.clone())
                            .or_default();
                        room_entry.info.room_id = info.room_id.clone();
                        room_entry.info.name = info.name.clone();
                        room_entry.info.topic = info.topic.clone();
                        room_entry.info.room_type = info.room_type.clone();
                        room_entry.info.joined = info.joined || room_entry.info.joined;
                        room_entry.info.encrypted = info.encrypted || room_entry.info.encrypted;
                    }
                    if let Some(sum) = sel_sum {
                        for (user, name) in sum.display_names {
                            s.community.session.names.insert(user, name);
                        }
                        if let Some(r) = s.community.channels.rooms.get_mut(&sel) {
                            r.info.my_power = sum.my_power;
                            r.info.encrypted = sum.encrypted;
                            if !sum.name.is_empty() {
                                r.info.name = sum.name;
                            }
                            if !sum.topic.is_empty() {
                                r.info.topic = sum.topic;
                            }
                        }
                    }
                    s.community.channels.hierarchy_rooms = known;
                    s.community.channels.rebuild_room_list();
                    s.check_matrix_premium_access(cx);
                    s.renew_card(cx);
                    s.settle_temporary_rooms(cx);
                } else if s.community.channels.hierarchy_rooms.is_empty() {
                    // Nothing else asks for the community again.
                    s.community.channels.refresh_task = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(REFRESH_RETRY).await;
                        let _ = this.update(cx, |s, cx| s.refresh_matrix_rooms(cx));
                    }));
                }
                cx.notify();
            });
        }));
    }

    pub fn select_matrix_room(&mut self, room_id: String, cx: &mut Context<Self>) {
        self.community.select_room(&room_id);
        let mut next = self.preferences.clone();
        next.matrix.last_room = Some(room_id.clone());
        let _ = self.services.save_preferences(&next);
        self.preferences = next;

        if self
            .community
            .channels
            .current_room()
            .is_some_and(|r| r.info.joined && !r.messages.is_empty())
        {
            if let Some(last_id) = self
                .community
                .channels
                .current_room()
                .and_then(|r| r.messages.last().map(|m| m.id.clone()))
            {
                self.mark_matrix_room_read(room_id.clone(), last_id, cx);
            }
        }
        if room_id == PREMIUM_ROOM {
            self.check_matrix_premium_access(cx);
        }
        self.refresh_room_members(room_id, cx);
        cx.notify();
    }

    pub fn refresh_room_members(&mut self, room_id: String, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        let host = self.services.clone();
        self.community.channels.members_task = Some(cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let members = host.matrix_joined_members(&room_id)?;
                    let state = host.matrix_room_state(&room_id).ok();
                    Ok::<_, String>((room_id, members, state))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.channels.members_task = None;
                if let Ok((room_id, members, state)) = res {
                    let entry = s
                        .community
                        .channels
                        .rooms
                        .entry(room_id.clone())
                        .or_default();
                    for (u, n) in members {
                        entry.members.insert(u.clone());
                        s.community.session.names.insert(u, n);
                    }
                    if let Some(sum) = state {
                        entry.info.my_power = sum.my_power;
                        entry.info.encrypted = sum.encrypted;
                        if !sum.name.is_empty() {
                            entry.info.name = sum.name;
                        }
                        if !sum.topic.is_empty() {
                            entry.info.topic = sum.topic;
                        }
                    }
                    s.ensure_matrix_avatars_and_media(cx);
                    cx.notify();
                }
            });
        }));
    }

    pub fn check_matrix_premium_access(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        let joined = self
            .community
            .channels
            .rooms
            .get(PREMIUM_ROOM)
            .is_some_and(|r| r.info.joined);
        if joined {
            self.community.channels.premium_granted = true;
            self.community.channels.premium_checking = false;
            self.community.channels.premium_error = None;
            return;
        }
        if !self.discord_entitled()
            || self.community.channels.premium_checking
            || !self.community.session.ready
        {
            return;
        }
        self.community.channels.premium_checking = true;
        self.community.channels.premium_error = None;
        let host = self.services.clone();
        self.community.channels.premium_task = Some(cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { host.matrix_premium_access() })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.channels.premium_checking = false;
                s.community.channels.premium_task = None;
                match res {
                    Ok(grant) if grant.allowed => {
                        s.community.channels.premium_granted = true;
                        s.community.channels.premium_error = None;
                        s.refresh_matrix_rooms(cx);
                    }
                    Ok(grant) => {
                        s.community.channels.premium_error = grant.reason;
                    }
                    Err(e) => {
                        s.community.channels.premium_error = Some(e);
                    }
                }
                cx.notify();
            });
        }));
    }

    pub fn mark_matrix_room_read(
        &mut self,
        room_id: String,
        event_id: String,
        cx: &mut Context<Self>,
    ) {
        if let Some(room) = self.community.channels.rooms.get_mut(&room_id) {
            room.unread = 0;
        }
        self.mark_notice_room_read(&room_id);
        cx.notify();
        if cfg!(test) {
            return;
        }
        let host = self.services.clone();
        self.community.channels.read_task = Some(cx.background_executor().spawn(async move {
            let _ = host.matrix_send_read_receipt(&room_id, &event_id);
        }));
    }

    pub fn join_matrix_room(&mut self, room_id: String, cx: &mut Context<Self>) {
        if self.community.channels.busy {
            return;
        }
        self.community.channels.busy = true;
        let host = self.services.clone();
        cx.notify();
        self.community.channels.op_task = Some(cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { host.matrix_join_room(&room_id).map(|_| room_id) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.channels.busy = false;
                s.community.channels.op_task = None;
                match res {
                    Ok(rid) => {
                        s.community
                            .channels
                            .rooms
                            .entry(rid.clone())
                            .or_default()
                            .info
                            .joined = true;
                        s.refresh_matrix_rooms(cx);
                    }
                    Err(e) => s.message = Some(e),
                }
                cx.notify();
            });
        }));
    }

    pub fn create_matrix_channel(&mut self, cx: &mut Context<Self>) {
        let Some(kind) = self.community.channels.create_channel_kind else {
            return;
        };
        let name = self
            .community
            .channels
            .create_channel_input
            .read(cx)
            .content
            .trim()
            .to_string();
        if name.is_empty() || self.community.channels.busy {
            return;
        }
        self.community.channels.busy = true;
        let host = self.services.clone();
        cx.notify();
        self.community.channels.op_task = Some(cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { host.matrix_create_channel(&name, kind) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.channels.busy = false;
                s.community.channels.op_task = None;
                match res {
                    Ok(new_room) => {
                        s.community.channels.create_channel_kind = None;
                        s.community
                            .channels
                            .create_channel_input
                            .update(cx, |i, cx| i.clear(cx));
                        s.select_matrix_room(new_room, cx);
                        s.refresh_matrix_rooms(cx);
                    }
                    Err(e) => s.message = Some(e),
                }
                cx.notify();
            });
        }));
    }

    pub fn delete_matrix_channel(&mut self, room_id: String, cx: &mut Context<Self>) {
        if self.community.temporary.book.get(&room_id).is_some() {
            self.community.channels.delete_channel_confirm = None;
            self.close_temporary_room(&room_id, cx);
            return;
        }
        if self.community.channels.busy {
            return;
        }
        self.community.channels.busy = true;
        let host = self.services.clone();
        cx.notify();
        self.community.channels.op_task = Some(cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { host.matrix_delete_channel(&room_id).map(|_| room_id) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.channels.busy = false;
                s.community.channels.op_task = None;
                s.community.channels.delete_channel_confirm = None;
                match res {
                    Ok(rid) => {
                        s.community.channels.rooms.remove(&rid);
                        s.community
                            .channels
                            .hierarchy_rooms
                            .retain(|r| r.room_id != rid);
                        s.community.channels.rebuild_room_list();
                        s.refresh_matrix_rooms(cx);
                    }
                    Err(e) => s.message = Some(e),
                }
                cx.notify();
            });
        }));
    }

    pub fn open_channel_settings(
        &mut self,
        room_id: String,
        tab: ChannelEditTab,
        cx: &mut Context<Self>,
    ) {
        let scale = self.preferences.scale * super::super::crt::letters();
        let name_input = cx.new(|cx| {
            let mut i = TextInput::new("", cx);
            i.compact_chrome = true;
            i.compact_font_family = super::super::crt::lettering().into();
            i.compact_font_size = 15.0 * scale;
            i
        });
        let topic_input = cx.new(|cx| {
            let mut i = TextInput::new("", cx);
            i.compact_chrome = true;
            i.compact_font_family = super::super::crt::lettering().into();
            i.compact_font_size = 14.0 * scale;
            i
        });
        let role_user_input = cx.new(|cx| {
            let mut i = TextInput::new("@usuario:matrix.org", cx);
            i.compact_chrome = true;
            i.compact_font_family = super::super::crt::lettering().into();
            i.compact_font_size = 14.0 * scale;
            i
        });
        let invite_input = cx.new(|cx| {
            let mut i = TextInput::new("@usuario:matrix.org", cx);
            i.compact_chrome = true;
            i.compact_font_family = super::super::crt::lettering().into();
            i.compact_font_size = 14.0 * scale;
            i
        });
        self.community.channels.channel_settings_modal = Some(ChannelSettingsModalState {
            room_id: room_id.clone(),
            tab,
            loading: !cfg!(test),
            saving: false,
            error: None,
            notice: None,
            settings: None,
            name_input,
            topic_input,
            role_user_input,
            invite_input,
            join_rule: "restricted".into(),
            permissions_draft: Default::default(),
            users_draft: Vec::new(),
            scroll: ScrollHandle::new(),
        });
        if cfg!(test) {
            if let Some(room) = self.community.channels.rooms.get(&room_id) {
                let info = &room.info;
                if let Some(modal) = &mut self.community.channels.channel_settings_modal {
                    modal
                        .name_input
                        .update(cx, |i, cx| i.set_content(info.name.clone(), cx));
                    modal
                        .topic_input
                        .update(cx, |i, cx| i.set_content(info.topic.clone(), cx));
                }
            }
            cx.notify();
            return;
        }
        let host = self.services.clone();
        self.community.channels.op_task = Some(cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { host.matrix_get_channel_settings(&room_id) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.channels.op_task = None;
                if let Some(m) = &mut s.community.channels.channel_settings_modal {
                    m.loading = false;
                    match res {
                        Ok(st) => m.load(st, cx),
                        Err(e) => m.error = Some(e),
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Saves the open tab: only what the person changed in it.
    pub fn save_channel_settings(&mut self, cx: &mut Context<Self>) {
        let Some(m) = &mut self.community.channels.channel_settings_modal else {
            return;
        };
        if m.saving {
            return;
        }
        let Some(change) = m.pending_change(cx) else {
            return;
        };
        let room_id = m.room_id.clone();
        let done = match m.tab {
            ChannelEditTab::Permissions => "permissions_saved_on_matrix",
            ChannelEditTab::Roles => "role_updated",
            ChannelEditTab::Overview | ChannelEditTab::Invite => "channel_updated_on_matrix",
        };
        m.saving = true;
        m.error = None;
        m.notice = None;
        let host = self.services.clone();
        self.community.channels.op_task = Some(cx.spawn(async move |this, cx| {
            let (res, current) = cx
                .background_executor()
                .spawn(async move {
                    let res = host.matrix_update_channel_settings(&room_id, change);
                    // Part of the change may be in the room already: compare the
                    // next attempt with what is really there.
                    let current = match &res {
                        Ok(_) => None,
                        Err(_) => host.matrix_get_channel_settings(&room_id).ok(),
                    };
                    (res, current)
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.channels.op_task = None;
                s.finish_channel_settings_save(res, current, done, cx);
            });
        }));
        cx.notify();
    }

    pub fn finish_channel_settings_save(
        &mut self,
        result: Result<ChannelSettings, String>,
        current: Option<ChannelSettings>,
        done: &str,
        cx: &mut Context<Self>,
    ) {
        let saved = result.is_ok();
        match (&mut self.community.channels.channel_settings_modal, result) {
            (Some(m), Ok(settings)) => {
                m.saving = false;
                m.load(settings, cx);
                m.notice = Some(super::super::crt::words(self.i18n.section("ui-matrix-channel-settings", done)));
            }
            (Some(m), Err(error)) => {
                m.saving = false;
                m.error = Some(error);
                if current.is_some() {
                    m.settings = current.clone();
                }
            }
            (None, Ok(_)) => {}
            // The window was closed meanwhile; the failure still has to be seen.
            (None, Err(error)) => self.message = Some(error),
        }
        if saved || current.is_some() {
            self.refresh_matrix_rooms(cx);
        }
        cx.notify();
    }

    pub fn invite_to_matrix_channel(&mut self, cx: &mut Context<Self>) {
        let Some(m) = &mut self.community.channels.channel_settings_modal else {
            return;
        };
        let user = m.invite_input.read(cx).content.trim().to_string();
        if user.is_empty() || m.saving {
            return;
        }
        let room_id = m.room_id.clone();
        m.saving = true;
        m.error = None;
        let host = self.services.clone();
        self.community.channels.op_task = Some(cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { host.matrix_invite_to_channel(&room_id, &user) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.channels.op_task = None;
                if let Some(m) = &mut s.community.channels.channel_settings_modal {
                    m.saving = false;
                    match res {
                        Ok(()) => {
                            m.invite_input.update(cx, |i, cx| i.clear(cx));
                            m.notice = Some("Convite enviado.".into());
                        }
                        Err(e) => m.error = Some(e),
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}
