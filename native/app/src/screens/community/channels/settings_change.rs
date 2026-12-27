//! What each tab of the channel settings sends: only the fields that differ from
//! what the room has, as each save button of the original does.
use peligames_desktop::matrix::{ChannelChange, ChannelSettings};
use std::collections::HashMap;

/// Power of the creators of recent rooms, who are above every role.
const UNLIMITED: i64 = 1_000_000;
const MODERATOR: i64 = 50;
const ADMIN: i64 = 100;

/// `None` when nothing changed or the channel would be left without a name.
pub fn overview_change(
    settings: &ChannelSettings,
    name: &str,
    topic: &str,
    join_rule: &str,
) -> Option<ChannelChange> {
    let (name, topic) = (name.trim(), topic.trim());
    let change = ChannelChange {
        name: (name != settings.name).then(|| name.into()),
        topic: (topic != settings.topic).then(|| topic.into()),
        join_rule: (join_rule != settings.join_rule).then(|| join_rule.into()),
        ..Default::default()
    };
    let changed = change.name.is_some() || change.topic.is_some() || change.join_rule.is_some();
    (changed && !name.is_empty()).then_some(change)
}

pub fn permissions_change(
    settings: &ChannelSettings,
    draft: &HashMap<String, i64>,
) -> Option<ChannelChange> {
    let permissions: HashMap<String, i64> = draft
        .iter()
        .filter(|(id, level)| settings.permissions.get(*id) != Some(*level))
        .map(|(id, level)| (id.clone(), *level))
        .collect();
    (can_edit_levels(settings) && !permissions.is_empty()).then(|| ChannelChange {
        permissions,
        ..Default::default()
    })
}

/// A role back at the room's default leaves the list instead of being written.
pub fn roles_change(settings: &ChannelSettings, draft: &[(String, i64)]) -> Option<ChannelChange> {
    let users: HashMap<String, Option<i64>> = draft
        .iter()
        .filter(|(user, level)| *level != saved_level(settings, user))
        .map(|(user, level)| {
            let level = (*level != settings.users_default).then_some(*level);
            (user.clone(), level)
        })
        .collect();
    (can_edit_levels(settings) && !users.is_empty()).then(|| ChannelChange {
        users,
        ..Default::default()
    })
}

fn saved_level(settings: &ChannelSettings, user: &str) -> i64 {
    settings
        .users
        .iter()
        .find(|(known, _)| known == user)
        .map_or(settings.users_default, |(_, level)| *level)
}

pub fn can_edit_levels(settings: &ChannelSettings) -> bool {
    settings.my_power >= settings.needs.get("power_levels").copied().unwrap_or(ADMIN)
}

/// Whether the permission `id` may be set to `level`: never above one's own role,
/// neither what it is now nor what it becomes.
pub fn can_set_permission(settings: &ChannelSettings, id: &str, level: i64) -> bool {
    can_edit_levels(settings)
        && level <= settings.my_power
        && settings
            .permissions
            .get(id)
            .is_some_and(|current| *current <= settings.my_power)
}

/// The role that follows `level` for `user`, among those below one's own. `None`
/// for whoever is at the same level or above, which includes oneself.
pub fn next_role(settings: &ChannelSettings, user: &str, level: i64) -> Option<i64> {
    let below = |level: i64| level < settings.my_power || settings.my_power >= UNLIMITED;
    if !can_edit_levels(settings) || !below(saved_level(settings, user)) {
        return None;
    }
    let roles: Vec<i64> = [settings.users_default, MODERATOR, ADMIN]
        .into_iter()
        .filter(|role| below(*role))
        .collect();
    let next = roles
        .iter()
        .find(|role| **role > level)
        .or(roles.first())
        .copied()?;
    (next != level).then_some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(my_power: i64) -> ChannelSettings {
        ChannelSettings {
            name: "Geral".into(),
            topic: "Conversa".into(),
            join_rule: "restricted".into(),
            voice: false,
            my_power,
            users_default: 0,
            permissions: HashMap::from([("send".into(), 0), ("permissions".into(), 100)]),
            users: vec![("@admin:x".into(), 100), ("@mod:x".into(), 50)],
            creators: Vec::new(),
            needs: HashMap::from([("power_levels".into(), 100)]),
        }
    }

    #[test]
    fn overview_sends_only_the_edited_fields() {
        let s = settings(50);
        assert!(overview_change(&s, " Geral ", "Conversa", "restricted").is_none());
        assert!(overview_change(&s, " ", "Outro", "restricted").is_none());
        let change = overview_change(&s, "Geral", "Outro ", "restricted").unwrap();
        assert_eq!(change.topic.as_deref(), Some("Outro"));
        assert!(change.name.is_none() && change.join_rule.is_none());
        assert!(change.permissions.is_empty() && change.users.is_empty());
    }

    #[test]
    fn permissions_send_only_the_edited_levels() {
        let s = settings(100);
        let mut draft = s.permissions.clone();
        assert!(permissions_change(&s, &draft).is_none());
        draft.insert("send".into(), 50);
        let change = permissions_change(&s, &draft).unwrap();
        assert_eq!(change.permissions, HashMap::from([("send".into(), 50)]));
        assert!(change.users.is_empty() && change.name.is_none());
        assert!(permissions_change(&settings(50), &draft).is_none());
    }

    #[test]
    fn roles_never_resend_people_who_did_not_change() {
        let s = settings(100);
        let mut draft = s.users.clone();
        assert!(roles_change(&s, &draft).is_none());
        draft[1].1 = 0;
        draft.push(("@new:x".into(), 50));
        assert_eq!(
            roles_change(&s, &draft).unwrap().users,
            HashMap::from([("@mod:x".into(), None), ("@new:x".into(), Some(50))])
        );
    }

    #[test]
    fn choices_stay_below_the_editor() {
        let admin = settings(100);
        assert_eq!(next_role(&admin, "@admin:x", 100), None);
        assert_eq!(next_role(&admin, "@mod:x", 50), Some(0));
        assert_eq!(next_role(&admin, "@mod:x", 0), Some(50));
        assert_eq!(next_role(&settings(50), "@mod:x", 50), None);
        let creator = settings(UNLIMITED);
        assert_eq!(next_role(&creator, "@mod:x", 50), Some(100));
        assert_eq!(next_role(&creator, "@admin:x", 100), Some(0));

        assert!(can_set_permission(&admin, "send", 100));
        assert!(!can_set_permission(&settings(50), "send", 50));
        let mut moderated = settings(50);
        moderated.needs.insert("power_levels".into(), 50);
        assert!(can_set_permission(&moderated, "send", 50));
        assert!(!can_set_permission(&moderated, "send", 100));
        assert!(!can_set_permission(&moderated, "permissions", 50));
    }
}
