//! A different macOS system sound for each kind of event.

use crate::model::{EventKind, Settings};
use std::path::PathBuf;
use std::process::{Command, Stdio};

const SOUNDS_DIR: &str = "/System/Library/Sounds";

/// Most important first: the order in which one check plays its sounds.
const PLAY_ORDER: [EventKind; 7] = [
    EventKind::ForcePush,
    EventKind::NewCommits,
    EventKind::NewTag,
    EventKind::MovedTag,
    EventKind::NewBranch,
    EventKind::DeletedBranch,
    EventKind::DeletedTag,
];

fn sound_name(kind: EventKind) -> &'static str {
    match kind {
        EventKind::NewCommits => "Glass",
        EventKind::ForcePush => "Basso",
        EventKind::NewBranch => "Pop",
        EventKind::DeletedBranch => "Funk",
        EventKind::NewTag => "Hero",
        EventKind::MovedTag => "Morse",
        EventKind::DeletedTag => "Tink",
    }
}

fn sound_path(kind: EventKind) -> PathBuf {
    PathBuf::from(SOUNDS_DIR).join(format!("{}.aiff", sound_name(kind)))
}

/// What one check plays: each kind once however many repositories changed,
/// without the kinds the user turned off.
pub fn selected(settings: &Settings, occurred: &[EventKind]) -> Vec<EventKind> {
    if !settings.sounds_enabled {
        return Vec::new();
    }
    PLAY_ORDER
        .into_iter()
        .filter(|kind| occurred.contains(kind) && !settings.muted_sounds.contains(kind))
        .collect()
}

/// Plays the sounds one after another, without blocking the caller.
pub fn play(kinds: Vec<EventKind>) {
    if kinds.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        for kind in kinds {
            let _ = Command::new("/usr/bin/afplay")
                .arg(sound_path(kind))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_kind_has_its_own_existing_sound() {
        let names: HashSet<&str> = PLAY_ORDER.into_iter().map(sound_name).collect();
        assert_eq!(names.len(), PLAY_ORDER.len());
        for kind in PLAY_ORDER {
            assert!(sound_path(kind).is_file(), "{:?}", sound_path(kind));
        }
    }

    #[test]
    fn plays_each_kind_once_most_important_first() {
        let occurred = [
            EventKind::NewBranch,
            EventKind::NewCommits,
            EventKind::NewCommits,
            EventKind::ForcePush,
        ];
        assert_eq!(
            selected(&Settings::default(), &occurred),
            vec![
                EventKind::ForcePush,
                EventKind::NewCommits,
                EventKind::NewBranch
            ]
        );
    }

    #[test]
    fn respects_the_settings() {
        let occurred = [EventKind::NewCommits, EventKind::NewTag];
        let one_muted = Settings {
            muted_sounds: vec![EventKind::NewCommits],
            ..Settings::default()
        };
        assert_eq!(selected(&one_muted, &occurred), vec![EventKind::NewTag]);
        let all_off = Settings {
            sounds_enabled: false,
            ..Settings::default()
        };
        assert!(selected(&all_off, &occurred).is_empty());
    }
}
