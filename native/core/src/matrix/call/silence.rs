//! Who is without a microphone in the call. The voice server tells it to all of the clients.
use livekit::prelude::*;

#[derive(Default)]
pub(super) struct Silence {
    /// What the server knows about the own microphone.
    told: bool,
    identities: Vec<String>,
}

impl Silence {
    /// The connection is another one, which does not know about the microphone.
    pub fn forget(&mut self) {
        self.told = false;
    }

    /// Tells the server whether the own microphone is `muted`.
    pub fn tell(&mut self, room: &Room, muted: bool) {
        if self.told == muted {
            return;
        }
        let tracks = room.local_participant().track_publications();
        let microphone = tracks.values().find(|track| track.source() == TrackSource::Microphone);
        if let Some(microphone) = microphone {
            if muted {
                microphone.mute();
            } else {
                microphone.unmute();
            }
            self.told = muted;
        }
    }

    /// Everyone who cannot be heard, when they are not the same as before.
    pub fn news(&mut self, room: &Room) -> Option<Vec<String>> {
        let others = room.remote_participants();
        let others = others.values().map(|person| {
            let tracks = person.track_publications();
            let microphones = tracks.values().map(|track| (track.source(), track.is_muted()));
            (person.identity().to_string(), is_silent(microphones))
        });
        let own = (room.local_participant().identity().to_string(), self.told);
        let silent = others.chain([own]).filter(|(_, silent)| *silent);
        self.changed(silent.map(|(identity, _)| identity).collect())
    }

    fn changed(&mut self, mut identities: Vec<String>) -> Option<Vec<String>> {
        identities.sort();
        (identities != self.identities).then(|| {
            self.identities = identities.clone();
            identities
        })
    }
}

/// Some clients publish no microphone until it is turned on.
fn is_silent(mut tracks: impl Iterator<Item = (TrackSource, bool)>) -> bool {
    !tracks.any(|(source, muted)| source == TrackSource::Microphone && !muted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_open_microphone_is_heard() {
        let silent = |tracks: &[(TrackSource, bool)]| is_silent(tracks.iter().copied());
        assert!(!silent(&[(TrackSource::Microphone, false)]));
        assert!(silent(&[(TrackSource::Microphone, true)]));
        assert!(silent(&[(TrackSource::ScreenshareAudio, false)]));
        assert!(silent(&[]));
    }

    #[test]
    fn news_come_only_when_someone_changes() {
        let mut silence = Silence::default();
        let people = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        assert_eq!(silence.changed(vec![]), None);
        assert_eq!(silence.changed(people(&["b", "a"])), Some(people(&["a", "b"])));
        assert_eq!(silence.changed(people(&["a", "b"])), None);
        assert_eq!(silence.changed(vec![]), Some(vec![]));
    }
}
