//! One macOS system sound for every kind of event, chosen in Settings.

use crate::model::{NotificationSound, Settings};
use std::path::PathBuf;
use std::process::{Command, Stdio};

const SOUNDS_DIR: &str = "/System/Library/Sounds";

fn file_stem(sound: NotificationSound) -> &'static str {
    match sound {
        NotificationSound::Basso => "Basso",
        NotificationSound::Blow => "Blow",
        NotificationSound::Bottle => "Bottle",
        NotificationSound::Frog => "Frog",
        NotificationSound::Funk => "Funk",
        NotificationSound::Glass => "Glass",
        NotificationSound::Hero => "Hero",
        NotificationSound::Morse => "Morse",
        NotificationSound::Ping => "Ping",
        NotificationSound::Pop => "Pop",
        NotificationSound::Purr => "Purr",
        NotificationSound::Sosumi => "Sosumi",
        NotificationSound::Submarine => "Submarine",
        NotificationSound::Tink => "Tink",
    }
}

fn sound_path(sound: NotificationSound) -> PathBuf {
    PathBuf::from(SOUNDS_DIR).join(format!("{}.aiff", file_stem(sound)))
}

/// What one check plays: the chosen sound once, however many events occurred.
pub fn selected(settings: &Settings, any_event: bool) -> Option<NotificationSound> {
    (settings.sounds_enabled && any_event).then_some(settings.notification_sound)
}

/// The value of `afplay -v`, where 1 is the file's own volume.
fn afplay_volume(percent: u8) -> String {
    format!("{:.2}", f32::from(percent.min(100)) / 100.0)
}

/// Plays the sound at `volume` percent without blocking the caller.
pub fn play(sound: NotificationSound, volume: u8) {
    std::thread::spawn(move || {
        let _ = Command::new("/usr/bin/afplay")
            .arg("-v")
            .arg(afplay_volume(volume))
            .arg(sound_path(sound))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [NotificationSound; 14] = [
        NotificationSound::Basso,
        NotificationSound::Blow,
        NotificationSound::Bottle,
        NotificationSound::Frog,
        NotificationSound::Funk,
        NotificationSound::Glass,
        NotificationSound::Hero,
        NotificationSound::Morse,
        NotificationSound::Ping,
        NotificationSound::Pop,
        NotificationSound::Purr,
        NotificationSound::Sosumi,
        NotificationSound::Submarine,
        NotificationSound::Tink,
    ];

    #[test]
    fn every_sound_exists_in_the_system() {
        for sound in ALL {
            assert!(sound_path(sound).is_file(), "{:?}", sound_path(sound));
        }
    }

    #[test]
    fn plays_the_chosen_sound_when_something_happened() {
        let settings = Settings {
            notification_sound: NotificationSound::Hero,
            ..Settings::default()
        };
        assert_eq!(selected(&settings, true), Some(NotificationSound::Hero));
    }

    #[test]
    fn stays_silent_without_events_or_when_turned_off() {
        assert_eq!(selected(&Settings::default(), false), None);
        let off = Settings {
            sounds_enabled: false,
            ..Settings::default()
        };
        assert_eq!(selected(&off, true), None);
    }

    #[test]
    fn settings_saved_before_the_sound_choice_still_load() {
        let old = r#"{"soundsEnabled":false,"mutedSounds":["newTag"]}"#;
        let settings: Settings = serde_json::from_str(old).unwrap();
        assert!(!settings.sounds_enabled);
        assert_eq!(settings.notification_sound, NotificationSound::Glass);
        assert_eq!(settings.sound_volume, 100);
    }

    #[test]
    fn volume_percent_maps_to_the_afplay_scale() {
        assert_eq!(afplay_volume(0), "0.00");
        assert_eq!(afplay_volume(55), "0.55");
        assert_eq!(afplay_volume(100), "1.00");
    }

    #[test]
    fn volume_above_the_maximum_is_capped() {
        assert_eq!(afplay_volume(200), "1.00");
    }
}
