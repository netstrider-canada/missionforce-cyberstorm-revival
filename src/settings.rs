//! The launcher's own settings (design D6): what the player chose on the Settings screen, kept
//! in `<install_dir>\launcher.toml`, plus the rule that gives the buffer the game will draw for
//! a client size.
//!
//! The launcher never changes the desktop's display mode. The picture is always made as large
//! as the screen or window allows (patch P4, `cave.rs`, and the helper DLL, design leg 14); the
//! one picture choice left is sharp or smoothed pixels.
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

/// Which manual the game's Help menu and the Game manual button open (design leg 22; the two
/// choices of leg 20's addendum as the maintainer revised it, 2026-12-09). Defined beside the help code, which the opener
/// shares.
pub use crate::helpmap::Manual;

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
    /// The 0.1.0 picture scale (1..=3). No longer used (design leg 14, D6): still read from an
    /// older file so it loads, ignored, and never written.
    #[serde(skip_serializing)]
    pub scale: u8,
    /// Smooth the enlarged picture (bilinear) rather than keep sharp pixels. Default off.
    pub smooth: bool,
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
    /// "Buy and sell Cybrid Hercs in the Herc Bay" (design leg 19, group S): the shop lists a
    /// Cybrid design once the player has destroyed one of that kind and the rank covers its
    /// parts. Default off; "Use recommended settings" leaves it off.
    pub cybrids_for_sale: bool,
    /// "Let me customize my Cybrids" (design leg 19, group L in its refit form). Default off;
    /// only meaningful with `cybrids_for_sale`, so [`Settings::normalise`] (run on load) turns
    /// it off when that is off.
    pub cybrid_refit: bool,
    /// Which manual the help opens (design leg 22): Revival's window by default; an older file
    /// without the key loads as that, and one saying `offline` too.
    pub manual: Manual,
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
            smooth: false,
            fullscreen: true,
            extra_terrain: true,
            hint_on_menu: false,
            play_intro: true,
            music: Music::Tracks,
            music_volume: 100,
            colour_cycling_fix: true,
            official_update: false,
            cybrids_for_sale: false,
            cybrid_refit: false,
            manual: Manual::Revival,
            last_run: None,
        }
    }
}

/// The manual setting as Revival's help opener sees it (design leg 22): the opener runs from
/// `<install>\game\MANUAL\` (install step 11), so `launcher.toml` is two folders above
/// `opener_dir` ([`Settings::path_in`] of the install folder). A missing or unreadable file, or
/// one that does not parse, gives the default, [`Manual::Revival`] (whose own fallback is the
/// help viewer, then the web).
pub fn manual_for_opener(opener_dir: &Path) -> Manual {
    let Some(install) = opener_dir.parent().and_then(Path::parent) else { return Manual::default() };
    std::fs::read_to_string(Settings::path_in(install))
        .ok()
        .and_then(|t| Settings::from_toml(&t).ok())
        .map_or(Manual::default(), |s| s.manual)
}

impl Settings {
    /// The recommended settings ("Use recommended settings"): [`Settings::default`], which is
    /// full screen with sharp pixels on any screen. `install_dir` and `edition` are left empty
    /// for the caller to fill in.
    pub fn recommended() -> Settings {
        Settings::default()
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
    /// read from, so a moved install still points at itself. A volume over 100 is brought back
    /// into range.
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

    /// Clamp the volume to 0..=100, and turn the Cybrid refit off when Cybrids are not for sale
    /// (design leg 19: the second choice depends on the first).
    pub fn normalise(&mut self) {
        self.music_volume = self.music_volume.min(100);
        if !self.cybrids_for_sale {
            self.cybrid_refit = false;
        }
    }
}

/// The buffer the game will draw and its terrain view for the battle, for a client `w` x `h`
/// and a hint line `hint_px` high (0 when the hint is on the menu bar), with "Bigger
/// battlefield" on: the helper DLL's `core_size` rule (design leg 14, D2) on the client less
/// the hint, terrain = `(bw - 148, bh - 86)`. Returns `(bw, bh, terrain_w, terrain_h)`. The
/// lane tests compute their expected sizes with it.
pub fn expected_buffer(w: u32, h: u32, hint_px: u32) -> (u32, u32, u32, u32) {
    let (cw, ah) = (u64::from(w), u64::from(h.saturating_sub(hint_px)));
    let (bw, bh) = if cw == 0 || ah == 0 {
        (640, 480)
    } else if cw * 480 >= ah * 640 {
        let bw = (((cw * 480 + ah / 2) / ah + 2) & !3).clamp(640, 5120);
        (bw as u32, 480)
    } else {
        (640, ((ah * 640 + cw / 2) / cw).clamp(u64::from(MIN_BUFFER_H), u64::from(MAX_BUFFER_H)) as u32)
    };
    (bw, bh, bw.saturating_sub(PANEL_W), bh.saturating_sub(BARS_H))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_battle_buffer_follows_the_dll_rule() {
        // The same cases as csfit/test_core.c (design leg 14, D8).
        assert_eq!(expected_buffer(1920, 1080, 40), (888, 480, 740, 394));
        assert_eq!(expected_buffer(1920, 1080, 0), (852, 480, 704, 394));
        assert_eq!(expected_buffer(1280, 1024, 0).1, 512);
        assert_eq!(expected_buffer(600, 1600, 0).1, 1200);
        assert_eq!(expected_buffer(0, 0, 0).0, 640);
    }

    #[test]
    fn normalise_clamps() {
        let mut s = Settings { music_volume: 400, ..Settings::default() };
        s.normalise();
        assert_eq!(s.music_volume, 100);
    }

    #[test]
    fn missing_keys_take_defaults() {
        let s = Settings::from_toml("fullscreen = false\n").unwrap();
        assert!(!s.fullscreen && s.extra_terrain && s.colour_cycling_fix && !s.smooth);
        assert_eq!(s.music, Music::Tracks);
        assert!(!s.official_update, "an older launcher.toml means no update");
    }

    /// A 0.1.0 file carries `scale`: it still loads, the value is ignored, and it is not
    /// written back (design leg 14, D6).
    #[test]
    fn an_old_scale_is_read_and_never_written() {
        let s = Settings::from_toml("scale = 2\nfullscreen = true\n").unwrap();
        assert!(!s.smooth);
        let text = s.to_toml().unwrap();
        assert!(!text.contains("scale"), "{text}");
        assert!(text.contains("smooth = false"), "{text}");
        let t = Settings { smooth: true, ..Settings::default() }.to_toml().unwrap();
        assert!(Settings::from_toml(&t).unwrap().smooth);
    }

    /// Design leg 19: both Cybrid choices default off (an older file has neither key), the
    /// recommended settings leave them off, they round-trip, and the refit is forced off on load
    /// when Cybrids are not for sale.
    #[test]
    fn the_cybrid_choices_default_off_and_the_refit_needs_the_shop() {
        let s = Settings::from_toml("fullscreen = true\n").unwrap();
        assert!(!s.cybrids_for_sale && !s.cybrid_refit);
        let r = Settings::recommended();
        assert!(!r.cybrids_for_sale && !r.cybrid_refit);
        let both = Settings { cybrids_for_sale: true, cybrid_refit: true, ..Settings::default() };
        let text = both.to_toml().unwrap();
        assert!(text.contains("cybrids_for_sale = true") && text.contains("cybrid_refit = true"), "{text}");
        assert_eq!(Settings::from_toml(&text).unwrap(), both);
        let dir = std::env::temp_dir().join(format!("revival-cybrid-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(Settings::path_in(&dir), "cybrids_for_sale = false\ncybrid_refit = true\n").unwrap();
        let loaded = Settings::load(&dir).unwrap();
        assert!(!loaded.cybrids_for_sale && !loaded.cybrid_refit, "refit forced off without the shop");
        std::fs::write(Settings::path_in(&dir), "cybrids_for_sale = true\ncybrid_refit = true\n").unwrap();
        let loaded = Settings::load(&dir).unwrap();
        assert!(loaded.cybrids_for_sale && loaded.cybrid_refit, "kept with the shop on");
        std::fs::write(Settings::path_in(&dir), "cybrids_for_sale = true\n").unwrap();
        assert!(!Settings::load(&dir).unwrap().cybrid_refit);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A file written by another build, holding a key this build does not know, still loads:
    /// the key is ignored, every known value is kept, and saving again leaves it out.
    #[test]
    fn a_key_from_another_build_is_ignored() {
        let text = "fullscreen = false\ncybrids_for_sale = true\na_key_from_another_build = false\nmanual = \"online\"\n";
        let s = Settings::from_toml(text).unwrap();
        assert!(!s.fullscreen && s.cybrids_for_sale && s.manual == Manual::Online, "{s:?}");
        assert!(!s.to_toml().unwrap().contains("a_key_from_another_build"));
    }

    /// Design leg 22 and leg 20's addendum: the manual setting defaults to Revival's window (an
    /// older file without the key too, and the `offline` an earlier build saved), the recommended
    /// settings have it, each choice round-trips, and the help opener reads it two folders up,
    /// the default when the file is missing or unreadable.
    #[test]
    fn the_manual_setting_defaults_to_revivals_window_and_the_opener_reads_it() {
        assert_eq!(Settings::from_toml("fullscreen = true\n").unwrap().manual, Manual::Revival);
        assert_eq!(Settings::from_toml("manual = \"offline\"\n").unwrap().manual, Manual::Revival, "the old value");
        assert_eq!(Settings::from_toml("manual = \"rbxit\"\n").unwrap().manual, Manual::Revival, "a development build's value");
        assert_eq!(Settings::default().manual, Manual::Revival);
        assert_eq!(Settings::recommended().manual, Manual::Revival);
        for (m, word) in [(Manual::Revival, "revival"), (Manual::Online, "online")] {
            let s = Settings { manual: m, ..Settings::default() };
            let text = s.to_toml().unwrap();
            assert!(text.contains(&format!("manual = \"{word}\"")), "{text}");
            assert_eq!(Settings::from_toml(&text).unwrap(), s);
        }
        let root = std::env::temp_dir().join(format!("revival-manual-setting-{}", std::process::id()));
        let opener = root.join("game").join("MANUAL");
        std::fs::create_dir_all(&opener).unwrap();
        assert_eq!(manual_for_opener(&opener), Manual::Revival, "no launcher.toml");
        std::fs::write(Settings::path_in(&root), "manual = \"online\"\n").unwrap();
        assert_eq!(manual_for_opener(&opener), Manual::Online);
        std::fs::write(Settings::path_in(&root), "manual = \"sideways\"\n").unwrap();
        assert_eq!(manual_for_opener(&opener), Manual::Revival, "an unreadable file");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_update_choice_round_trips() {
        let s = Settings { official_update: true, edition: "1.10a-en".into(), ..Settings::default() };
        let text = toml::to_string(&s).unwrap();
        assert!(text.contains("official_update = true"), "{text}");
        assert_eq!(Settings::from_toml(&text).unwrap(), s);
    }
}
