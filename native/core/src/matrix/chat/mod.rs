//! Pure-Rust Matrix community client split by domain:
//! `models`, `sync`, `messages`, `media`, `posts`, `documents`, `channels`,
//! `membership`, `member_card`, and `profile`.
mod avatars;
mod channels;
mod documents;
mod media;
mod member_card;
mod membership;
mod messages;
mod models;
mod posts;
mod profile;
mod sync;

pub use avatars::{forget_avatars, kept_avatar, refresh_avatar, AvatarNews};
pub use channels::{
    community_rooms_from_hierarchy, community_rooms_from_state, create_channel, delete_channel,
    fetch_community_rooms, join_room, joined_members, moderate_user,
    room_state_summary,
};
pub(in crate::matrix) use channels::{create_room, leave_room, room_blueprint};
pub use documents::{send_document, Document};
pub use media::{fetch_media, upload_file_message};
pub use member_card::{
    fetch_member_card, publish_member_card, Backdrop, CardStyle, Cartridge, Frame, MemberCard, MemberKind,
    NameStyle,
};
pub use membership::premium_access;
pub use messages::{
    edit_message, react_to_message, redact_event, report_event, room_history, send_message,
    send_read_receipt, send_typing,
};
pub use models::{
    channel_body, channel_creation_error, channel_name, chat_event, clean_activity, decode_presence, display_name,
    display_names, event_path, list, mxc_parts, now_ms, parse_game_activity_name, power_levels,
    power_of_user, privileged_creators, room_path, user_valid, valid_id, CallMemberEntry,
    ChatMessage, HistoryPage, MatrixPresence, MediaKind, PremiumAccess, RoomInfo, RoomStateSummary,
    RoomSyncDelta, SyncError, SyncResult, TimelineItem, PREMIUM_ROOM, ROOM, ChannelKind, GALLERY_ROOM_TYPE, VOICE_ROOM_TYPE,
    VOICE_ROOM_TYPES, MorePicture, POST_PICTURES,
};
pub(in crate::matrix) use models::parse_call_member_event;
pub use posts::{fetch_file, send_post, Attachment, Picture, Transfer, POST_LETTERS};
pub use profile::{
    fetch_profile_name, set_game_activity, set_profile_avatar, set_profile_name, set_user_blocked,
};
pub use sync::{normalize_sync, sync_once};
