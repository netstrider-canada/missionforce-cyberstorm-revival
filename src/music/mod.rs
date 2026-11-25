//! The launcher's own music (design leg 9): a tracker module, given at build time, played quietly
//! behind Revival's own screens and stopped before the game starts. It never touches the game or
//! the game's music.
//!
//! Built without a track (`CYBERSTORM_LAUNCHER_MUSIC` unset, so `cfg(launcher_music)` off),
//! [`built_in`] is `None` and [`Player::start`] always fails, so the screens need no cfg of their
//! own. The player's on/off choice ([`Choice`], `music.toml` in Revival's data folder) is plain
//! Rust and always compiled, so Remove can name it in every build. Nothing here logs: every
//! function returns its reason in plain words and the caller writes the log line.

use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[cfg(launcher_music)]
mod track;
#[cfg(launcher_music)]
pub mod xmp;

#[cfg(all(windows, launcher_music))]
mod player;
#[cfg(all(windows, launcher_music))]
pub use player::Player;

/// The libxmp master volume, 0..100: quiet, under the desktop's own sounds (design D3).
pub const VOLUME: i32 = 35;
/// Samples per second, 16-bit signed stereo.
pub const RATE: u32 = 44_100;

/// Who and what the built-in track is, from the sidecar given at build time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Credit {
    /// The tune's title, e.g. `Stranglehold`.
    pub title: &'static str,
    /// The composer as he signs, e.g. `Jeroen Tel (WAVE)`.
    pub artist: &'static str,
    /// The page the artist chose, opened by the link on Welcome.
    pub link: &'static str,
    /// The licence words for the notices.
    pub licence: &'static str,
}

/// The built-in track's credit, or `None` in a build without music.
pub fn built_in() -> Option<Credit> {
    #[cfg(launcher_music)]
    {
        Some(track::CREDIT)
    }
    #[cfg(not(launcher_music))]
    {
        None
    }
}

/// The built-in module's bytes (empty in a build without music).
pub fn track_bytes() -> &'static [u8] {
    #[cfg(launcher_music)]
    {
        track::TRACK
    }
    #[cfg(not(launcher_music))]
    {
        &[]
    }
}

/// A build without music, or one not for Windows: there is no player, and `start` says why.
#[cfg(not(all(windows, launcher_music)))]
pub struct Player;

#[cfg(not(all(windows, launcher_music)))]
impl Player {
    /// Always fails: this build has no music player.
    pub fn start() -> std::result::Result<Player, String> {
        Err("this build has no music".into())
    }
    /// Always fails, as `start` does.
    pub fn play(&self) -> std::result::Result<(), String> {
        Err("this build has no music".into())
    }
    /// Nothing to stop.
    pub fn stop(&self) {}
    /// Never playing.
    pub fn playing(&self) -> bool {
        false
    }
}

/// The music choice's file name, in `%LOCALAPPDATA%\CyberStormRevival`. Remove deletes it by
/// name (`remove::DATA_FILES`).
pub const FILE_NAME: &str = "music.toml";

/// Whether the player turned the launcher's music off. Written only when the Music button is
/// pressed; absent means on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    /// True when the player pressed Music off last.
    pub muted: bool,
}

impl Choice {
    /// Parse the file's text.
    pub fn from_toml(text: &str) -> Result<Choice> {
        toml::from_str(text).map_err(|e| Error::Format(format!("{FILE_NAME}: {e}")))
    }

    /// The file's text, with a first line saying what it is.
    pub fn to_toml(&self) -> String {
        format!(
            "# Written by MissionForce: CyberStorm Revival: whether its own music is off.\nmuted = {}\n",
            self.muted
        )
    }

    /// Read the choice from `path`: a missing file is "on" (`muted: false`); a file that cannot be
    /// read or parsed is an error (the caller logs it and plays the music).
    pub fn load_at(path: &Path) -> Result<Choice> {
        match std::fs::read_to_string(path) {
            Ok(text) => Choice::from_toml(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Choice::default()),
            Err(e) => Err(Error::io(format!("reading {}", path.display()), e)),
        }
    }

    /// Read the choice from its usual place; anything that goes wrong reads as "on".
    pub fn load() -> Choice {
        path().and_then(|p| Choice::load_at(&p).ok()).unwrap_or_default()
    }

    /// Write the choice to `path` through a `.tmp` file and a rename, making the folder first.
    pub fn save_at(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::io(format!("creating {}", dir.display()), e))?;
        }
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, self.to_toml()).map_err(|e| Error::io(format!("writing {}", tmp.display()), e))?;
        std::fs::rename(&tmp, path).map_err(|e| Error::io(format!("replacing {}", path.display()), e))
    }

    /// Write the choice to its usual place.
    pub fn save(&self) -> Result<()> {
        let p = path().ok_or_else(|| Error::Unsupported("LOCALAPPDATA is not set".into()))?;
        self.save_at(&p)
    }
}

/// `%LOCALAPPDATA%\CyberStormRevival\music.toml`, or `None` when `LOCALAPPDATA` is not set.
pub fn path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("CyberStormRevival").join(FILE_NAME))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_round_trips_and_names_itself() {
        for muted in [true, false] {
            let text = Choice { muted }.to_toml();
            assert!(text.starts_with("# Written by MissionForce: CyberStorm Revival: whether its own music is off.\n"));
            assert_eq!(Choice::from_toml(&text).unwrap(), Choice { muted });
        }
    }

    #[test]
    fn a_missing_file_is_on_and_garbage_is_an_error() {
        let dir = std::env::temp_dir().join(format!("revival-music-{}", std::process::id()));
        let p = dir.join("sub").join(FILE_NAME);
        assert_eq!(Choice::load_at(&p).unwrap(), Choice { muted: false });
        Choice { muted: true }.save_at(&p).unwrap();
        assert_eq!(Choice::load_at(&p).unwrap(), Choice { muted: true });
        assert!(!p.with_extension("toml.tmp").exists(), "the .tmp file is renamed away");
        std::fs::write(&p, "muted = maybe").unwrap();
        assert!(Choice::load_at(&p).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(not(launcher_music))]
    #[test]
    fn a_build_without_a_track_has_no_music() {
        assert!(built_in().is_none());
        assert!(track_bytes().is_empty());
        assert!(Player::start().is_err());
    }

    #[cfg(launcher_music)]
    #[test]
    fn the_credit_is_complete() {
        let c = built_in().unwrap();
        for s in [c.title, c.artist, c.link, c.licence] {
            assert!(!s.is_empty());
        }
        assert!(c.link.starts_with("https://"));
    }

    /// Under Wine with no sound device (the test prefix): the player starts, playing fails in
    /// plain words naming waveOutOpen, and stopping and dropping return at once (design leg 9,
    /// section 14; real playback is music-test.sh's job).
    #[cfg(all(windows, launcher_music))]
    #[test]
    fn with_no_device_the_player_fails_quietly() {
        let p = Player::start().expect("the player starts and loads the track");
        let why = p.play().expect_err("no sound device in the test prefix");
        assert!(why.contains("waveOutOpen"), "{why}");
        assert!(!p.playing());
        p.stop();
        let t = std::time::Instant::now();
        drop(p);
        assert!(t.elapsed() < std::time::Duration::from_secs(1));
    }

    /// The vendored library plays the embedded file: one second of audio, every call succeeding
    /// and some of it not silence (design leg 9, section 14).
    #[cfg(launcher_music)]
    #[test]
    fn decode_smoke() {
        use xmp::*;
        let t = track_bytes();
        assert!(t.starts_with(b"Extended Module: "));
        unsafe {
            let ctx = xmp_create_context();
            assert!(!ctx.is_null());
            assert_eq!(xmp_load_module_from_memory(ctx, t.as_ptr().cast(), t.len() as std::ffi::c_long), 0);
            assert_eq!(xmp_start_player(ctx, RATE as i32, 0), 0);
            xmp_set_player(ctx, XMP_PLAYER_VOLUME, VOLUME);
            let mut buf = vec![0i16; BUFFER_FRAMES * 2];
            let mut loud = false;
            for _ in 0..10 {
                assert_eq!(xmp_play_buffer(ctx, buf.as_mut_ptr().cast(), BUFFER_BYTES as i32, 0), 0);
                loud |= buf.iter().any(|&s| s != 0);
            }
            assert!(loud, "one second of the track was all silence");
            xmp_end_player(ctx);
            xmp_release_module(ctx);
            xmp_free_context(ctx);
        }
    }
}
