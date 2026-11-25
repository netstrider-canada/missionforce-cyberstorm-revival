//! The launcher's own settings (design D6): what the player chose on the Settings screen, kept
//! in `<install_dir>\launcher.toml`, plus the resolution rule that turns the desktop size and a
//! picture scale into the buffer the game will draw.
//!
//! The launcher never changes the desktop's display mode. It reads the desktop size, and the
//! picture scale F (1, 2 or 3) makes the game render a buffer F times smaller that its own
//! stretch mode blows up by exactly F (patch P4, `cave.rs`).
//!
//! Everything here is plain Rust and file I/O, so it is tested on a Linux host.

#![forbid(unsafe_code)]

use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// File name of the settings file inside the install folder.
pub const FILE_NAME: &str = "launcher.toml";

/// The tallest buffer the game accepts; taller clients are clamped (leg 2, 00472651).
pub const MAX_BUFFER_H: u32 = 1200;
/// The smallest buffer the game draws: 640 x 480.
pub const MIN_BUFFER_W: u32 = 640;
/// See [`MIN_BUFFER_W`].
pub const MIN_BUFFER_H: u32 = 480;
/// Width of the game's side panel, subtracted from the buffer to give the terrain view.
pub const PANEL_W: u32 = 148;
/// Height of the game's top and bottom bars, subtracted from the buffer for the terrain view.
pub const BARS_H: u32 = 86;
/// The picture scales the code cave supports.
pub const SCALES: [u8; 3] = [1, 2, 3];

/// Where the game's CD music comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Music {
    /// The CD's audio tracks, ripped to `game\Music\TrackNN.ogg` and played by WINMX.DLL.
    #[default]
    Tracks,
    /// No music (CSTORM.SET music volume 0, and the executable keeps its WINMM import).
    Off,
}

/// What happened the last time the game ran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastRun {
    /// The game's exit code.
    pub exit_code: i32,
    /// How long it ran, in whole seconds.
    pub seconds: u64,
    /// When it started, ISO 8601 UTC (`2026-11-17T10:00:00Z`).
    pub when: String,
    /// The first non-zero client size of the game window, when one was seen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_size: Option<(i32, i32)>,
}

/// The settings file, `<install_dir>\launcher.toml`.
///
/// Missing keys take their defaults when the file is read, so a file written by an older
/// launcher still loads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The install folder (holds `pristine\`, `game\`, `install.log` and this file).
    pub install_dir: PathBuf,
    /// Edition id from `patches/editions.toml` (`1.00a-en`).
    pub edition: String,
    /// Picture scale F, 1..=3.
    pub scale: u8,
    /// Fill the screen (CSTORM.SET 0x24 = 1) rather than the game's own window.
    pub fullscreen: bool,
    /// "Use extra screen real-estate" (CSTORM.SET 0x18).
    pub extra_terrain: bool,
    /// Hint text on the menu bar (CSTORM.SET 0x20 = 1) rather than below the map.
    pub hint_on_menu: bool,
    /// Play the intro movie (CSTORM.SET 0x00).
    pub play_intro: bool,
    /// Ripped tracks or no music.
    pub music: Music,
    /// Music volume 0..=100.
    pub music_volume: u32,
    /// Apply patch P3 (terrain colour cycling through the DIB colour table).
    pub colour_cycling_fix: bool,
    /// Whether the game folder is built with Sierra's official 1.1 update (the
    /// `pristine\update-1.10\` layer). Chosen only at install; false when absent.
    pub official_update: bool,
    /// The last run, if the game has been run from the launcher.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_run: Option<LastRun>,
}

impl Default for Settings {
    /// The defaults for a 1080p desktop and an empty install folder.
    fn default() -> Self {
        Settings {
            install_dir: PathBuf::new(),
            edition: String::new(),
            scale: 1,
            fullscreen: true,
            extra_terrain: true,
            hint_on_menu: false,
            play_intro: true,
            music: Music::Tracks,
            music_volume: 100,
            colour_cycling_fix: true,
            official_update: false,
            last_run: None,
        }
    }
}

impl Settings {
    /// Defaults for a desktop of `w` x `h` pixels: as [`Settings::default`] with the picture
    /// scale chosen by [`default_scale`]. `install_dir` and `edition` are left empty for the
    /// caller to fill in.
    pub fn default_for_screen(w: u32, h: u32) -> Settings {
        Settings { scale: default_scale(w, h), ..Settings::default() }
    }

    /// Parse the TOML text of a settings file.
    pub fn from_toml(text: &str) -> Result<Settings> {
        toml::from_str(text).map_err(|e| Error::Format(format!("{FILE_NAME}: {e}")))
    }

    /// The TOML text of this settings record.
    pub fn to_toml(&self) -> Result<String> {
        toml::to_string(self).map_err(|e| Error::Format(format!("{FILE_NAME} could not be written: {e}")))
    }

    /// Path of the settings file for an install folder.
    pub fn path_in(install_dir: &Path) -> PathBuf {
        install_dir.join(FILE_NAME)
    }

    /// Read `<install_dir>\launcher.toml`. The `install_dir` field is set to the folder it was
    /// read from, so a moved install still points at itself. A scale outside 1..=3 or a volume
    /// over 100 is brought back into range.
    pub fn load(install_dir: &Path) -> Result<Settings> {
        let path = Settings::path_in(install_dir);
        let text = std::fs::read_to_string(&path).map_err(|e| Error::io(format!("reading {}", path.display()), e))?;
        let mut s = Settings::from_toml(&text)?;
        s.install_dir = install_dir.to_path_buf();
        s.normalise();
        Ok(s)
    }

    /// Write `<install_dir>\launcher.toml` (through a temporary file, so a crash mid-write
    /// leaves the previous file intact).
    pub fn save(&self) -> Result<()> {
        if self.install_dir.as_os_str().is_empty() {
            return Err(Error::Format("settings have no install folder to be saved in".into()));
        }
        let path = Settings::path_in(&self.install_dir);
        let tmp = path.with_extension("toml.tmp");
        let text = self.to_toml()?;
        std::fs::write(&tmp, text).map_err(|e| Error::io(format!("writing {}", tmp.display()), e))?;
        std::fs::rename(&tmp, &path).map_err(|e| Error::io(format!("replacing {}", path.display()), e))
    }

    /// Clamp the scale to 1..=3 and the volume to 0..=100.
    pub fn normalise(&mut self) {
        self.scale = self.scale.clamp(1, 3);
        self.music_volume = self.music_volume.min(100);
    }
}

/// The default picture scale for a desktop `w` x `h` (design D6.3): 1 when `h` <= 1200, else
/// the smallest F with `h / F` <= 1200 (2 at 1440p and 4K, 3 at 5K), never above 3.
pub fn default_scale(_w: u32, h: u32) -> u8 {
    for f in SCALES {
        if h <= MAX_BUFFER_H * u32::from(f) {
            return f;
        }
    }
    3
}

/// The picture scales that still leave the game at least 640 x 480 (`h / F >= 480` and
/// `w / F >= 640`). A desktop smaller than 640 x 480 gets `[1]`, so there is always a choice.
pub fn allowed_scales(w: u32, h: u32) -> Vec<u8> {
    let v: Vec<u8> = SCALES
        .iter()
        .copied()
        .filter(|&f| h / u32::from(f) >= MIN_BUFFER_H && w / u32::from(f) >= MIN_BUFFER_W)
        .collect();
    if v.is_empty() { vec![1] } else { v }
}

/// The buffer the game will draw and its terrain view, for a client `w` x `h`, a hint line
/// `hint_px` high (0 when the hint is on the menu bar) and picture scale `factor` (design
/// D6.2): `bw = (w / F) & !3`, `bh = clamp((h - hint) / F, 480, 1200)`, terrain =
/// `(bw - 148, bh - 86)`. Returns `(bw, bh, terrain_w, terrain_h)`. A factor of 0 is read as 1.
pub fn expected_buffer(w: u32, h: u32, hint_px: u32, factor: u8) -> (u32, u32, u32, u32) {
    let f = u32::from(factor.max(1));
    let bw = (w / f) & !3;
    let bh = (h.saturating_sub(hint_px) / f).clamp(MIN_BUFFER_H, MAX_BUFFER_H);
    (bw, bh, bw.saturating_sub(PANEL_W), bh.saturating_sub(BARS_H))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_scale_with_the_screen() {
        assert_eq!(default_scale(1920, 1080), 1);
        assert_eq!(default_scale(1920, 1200), 1);
        assert_eq!(default_scale(2560, 1440), 2);
        assert_eq!(default_scale(3840, 2160), 2);
        assert_eq!(default_scale(5120, 2880), 3);
        assert_eq!(default_scale(7680, 4320), 3);
    }

    #[test]
    fn normalise_clamps() {
        let mut s = Settings { scale: 9, music_volume: 400, ..Settings::default() };
        s.normalise();
        assert_eq!((s.scale, s.music_volume), (3, 100));
    }

    #[test]
    fn missing_keys_take_defaults() {
        let s = Settings::from_toml("scale = 2\n").unwrap();
        assert_eq!(s.scale, 2);
        assert!(s.fullscreen && s.extra_terrain && s.colour_cycling_fix);
        assert_eq!(s.music, Music::Tracks);
        assert!(!s.official_update, "an older launcher.toml means no update");
    }

    #[test]
    fn the_update_choice_round_trips() {
        let s = Settings { official_update: true, edition: "1.10a-en".into(), ..Settings::default() };
        let text = toml::to_string(&s).unwrap();
        assert!(text.contains("official_update = true"), "{text}");
        assert_eq!(Settings::from_toml(&text).unwrap(), s);
    }
}
