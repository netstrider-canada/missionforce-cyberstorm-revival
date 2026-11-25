//! The game's own settings file, `CSTORM.SET`: a 211-byte record of 32-bit little-endian
//! values the game reads at start (and refuses unless the file is exactly this long, falling
//! back to defaults). The layout and the defaults come from the decompiled game
//! (`docs/investigation/leg2-engine.md`, Q4: reader 00470ccc, writer 00470d50, defaults
//! 00470d92; the preference dialogs in CWARSDLL.DLL name the fields).
//!
//! The launcher writes this file directly so the two display preferences that make the
//! battle terrain fill the screen are on from the first run, without the player visiting the
//! game's preferences dialog.

#![forbid(unsafe_code)]

use crate::error::{Error, Result};

/// The record length the game insists on.
pub const LEN: usize = 0xd3;

/// Field offsets (each a 32-bit little-endian integer).
pub mod field {
    /// Play the intro and story movies (1) or skip them (0).
    pub const PLAY_INTRO: usize = 0x00;
    /// Slider, probably base ambient animation.
    pub const AMBIENT: usize = 0x04;
    /// Digital sound effects volume.
    pub const SFX_VOLUME: usize = 0x08;
    /// Voice playback on/off.
    pub const VOICE: usize = 0x0c;
    /// Voice volume.
    pub const VOICE_VOLUME: usize = 0x10;
    /// Background music (CD audio) volume; 0 silences it.
    pub const MUSIC_VOLUME: usize = 0x14;
    /// Use extra screen real-estate for battle terrain.
    pub const EXTRA_TERRAIN: usize = 0x18;
    /// Display the Windows menu bar (no reader found in the executable).
    pub const MENU_BAR: usize = 0x1c;
    /// Hint text: 0 below the game window, non-zero on the menu bar.
    pub const HINT_ON_MENU: usize = 0x20;
    /// Game always fills the entire screen.
    pub const FILL_SCREEN: usize = 0x24;
    /// Custom Windows cursors flag (the code loads the game's cursors when set).
    pub const CUSTOM_CURSORS: usize = 0x28;
    /// Window stays on top of the taskbar.
    pub const STAY_ON_TOP: usize = 0x2c;
    /// Edge scrolling (terrain page).
    pub const EDGE_SCROLL: usize = 0x30;
    /// Detail and speed sliders set by CPU class.
    pub const DETAIL_A: usize = 0x34;
    pub const DETAIL_B: usize = 0x38;
    pub const DETAIL_C: usize = 0x3c;
    /// Start of the sub-record 00470d92 fills through a helper (0x7c..0xbd).
    pub const SUB_RECORD: usize = 0x7c;
}

/// The CPU class the game derives from SIERRA.INI's `[Config]` (1 = "486", 2 = under 67,
/// 3 = 67..100, 4 = over 100 or "Pro"). The launcher uses 4: every modern machine is "Pro".
pub const MODERN_CPU_CLASS: u8 = 4;

/// The settings record.
#[derive(Clone, PartialEq, Eq)]
pub struct CstormSet(pub [u8; LEN]);

impl std::fmt::Debug for CstormSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "CstormSet {{ intro {}, music {}, extra_terrain {}, hint_on_menu {}, fill_screen {}, stay_on_top {} }}",
            self.play_intro(),
            self.music_volume(),
            self.extra_terrain(),
            self.hint_on_menu(),
            self.fill_screen(),
            self.stay_on_top()
        )
    }
}

impl CstormSet {
    /// The defaults the game writes itself (00470d92) for a given CPU class, when the game
    /// data is installed on disk (`from_cd` false) or run from the CD (`from_cd` true, which
    /// lowers the sound defaults).
    pub fn default_for(cpu_class: u8, from_cd: bool) -> CstormSet {
        let mut s = CstormSet([0u8; LEN]);
        s.set(field::PLAY_INTRO, 1);
        let (ambient, sfx, voice, voice_vol, music) = if from_cd { (25, 100, 50, 0, 0) } else { (100, 100, 100, 100, 100) };
        s.set(field::AMBIENT, ambient);
        s.set(field::SFX_VOLUME, sfx);
        s.set(field::VOICE, voice);
        s.set(field::VOICE_VOLUME, voice_vol);
        s.set(field::MUSIC_VOLUME, music);
        s.set(field::EXTRA_TERRAIN, if cpu_class >= 4 { 1 } else { 0 });
        s.set(field::MENU_BAR, 1);
        s.set(field::HINT_ON_MENU, 0);
        s.set(field::FILL_SCREEN, 1);
        s.set(field::CUSTOM_CURSORS, 1);
        s.set(field::STAY_ON_TOP, 0);
        s.set(field::EDGE_SCROLL, 1);
        let (a, b, c) = match cpu_class {
            0..=2 => (50, 0, 25),
            3 => (75, 25, 50),
            _ => (100, 50, 75),
        };
        s.set(field::DETAIL_A, a);
        s.set(field::DETAIL_B, b);
        s.set(field::DETAIL_C, c);
        s.set(0x40, 4);
        s.set(0x44, if cpu_class >= 4 { 0 } else { 1 });
        s.set(0x48, 1);
        s.set(0x4c, 10);
        s.set(0x50, 10);
        s.set(0x58, 1);
        s.set(0x5c, 1);
        s.set(0x60, 1);
        // The sub-record at 0x7c, as the helper at 0046f3c4 fills it (read from its code):
        // +4 = 1, +0xc = 3, +0x10 = 100000, +0x14 = 1, +0x18 = 0, +0x1c = 0, +0x20 = 120,
        // +0x24 = 4, +0x28 = 1. Fields past that are not decoded and stay 0.
        let sub = field::SUB_RECORD;
        s.set(sub + 0x04, 1);
        s.set(sub + 0x0c, 3);
        s.set(sub + 0x10, 100_000);
        s.set(sub + 0x14, 1);
        s.set(sub + 0x20, 120);
        s.set(sub + 0x24, 4);
        s.set(sub + 0x28, 1);
        s
    }

    /// Parse a file's contents; refuses any length but 211 bytes, as the game does.
    pub fn from_bytes(bytes: &[u8]) -> Result<CstormSet> {
        if bytes.len() != LEN {
            return Err(Error::Format(format!("CSTORM.SET must be {LEN} bytes, this one is {}", bytes.len())));
        }
        let mut a = [0u8; LEN];
        a.copy_from_slice(bytes);
        Ok(CstormSet(a))
    }

    /// The bytes to write.
    pub fn to_bytes(&self) -> &[u8; LEN] {
        &self.0
    }

    /// Read a 32-bit field. Fields in the last three bytes (0xd0..) cannot be read as a whole
    /// 32-bit value; `get` returns 0 for them.
    pub fn get(&self, off: usize) -> u32 {
        if off + 4 > LEN {
            return 0;
        }
        u32::from_le_bytes([self.0[off], self.0[off + 1], self.0[off + 2], self.0[off + 3]])
    }

    /// Write a 32-bit field.
    pub fn set(&mut self, off: usize, v: u32) {
        assert!(off + 4 <= LEN, "field {off:#x} is outside the record");
        self.0[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }

    pub fn play_intro(&self) -> bool {
        self.get(field::PLAY_INTRO) != 0
    }
    pub fn set_play_intro(&mut self, on: bool) {
        self.set(field::PLAY_INTRO, on as u32);
    }
    pub fn music_volume(&self) -> u32 {
        self.get(field::MUSIC_VOLUME)
    }
    /// 0..=100; 0 turns the CD music off.
    pub fn set_music_volume(&mut self, v: u32) {
        self.set(field::MUSIC_VOLUME, v.min(100));
    }
    pub fn extra_terrain(&self) -> bool {
        self.get(field::EXTRA_TERRAIN) != 0
    }
    pub fn set_extra_terrain(&mut self, on: bool) {
        self.set(field::EXTRA_TERRAIN, on as u32);
    }
    pub fn menu_bar(&self) -> bool {
        self.get(field::MENU_BAR) != 0
    }
    pub fn hint_on_menu(&self) -> bool {
        self.get(field::HINT_ON_MENU) != 0
    }
    pub fn set_hint_on_menu(&mut self, on: bool) {
        self.set(field::HINT_ON_MENU, on as u32);
    }
    pub fn fill_screen(&self) -> bool {
        self.get(field::FILL_SCREEN) != 0
    }
    pub fn set_fill_screen(&mut self, on: bool) {
        self.set(field::FILL_SCREEN, on as u32);
    }
    pub fn custom_cursors(&self) -> bool {
        self.get(field::CUSTOM_CURSORS) != 0
    }
    pub fn stay_on_top(&self) -> bool {
        self.get(field::STAY_ON_TOP) != 0
    }
    pub fn set_stay_on_top(&mut self, on: bool) {
        self.set(field::STAY_ON_TOP, on as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_is_exactly_the_games_length() {
        let s = CstormSet::default_for(MODERN_CPU_CLASS, false);
        assert_eq!(s.to_bytes().len(), 0xd3);
        assert!(CstormSet::from_bytes(&[0u8; 210]).is_err());
        assert!(CstormSet::from_bytes(&[0u8; 212]).is_err());
        assert_eq!(CstormSet::from_bytes(s.to_bytes()).unwrap(), s);
    }

    #[test]
    fn defaults_follow_the_decompiled_writer() {
        let s = CstormSet::default_for(4, false);
        assert!(s.play_intro());
        assert_eq!(s.music_volume(), 100);
        assert!(s.extra_terrain(), "class 4 turns extra terrain on");
        assert!(s.fill_screen());
        assert!(!s.hint_on_menu());
        assert!(s.menu_bar());
        assert_eq!(s.get(0x34), 100);
        assert_eq!(s.get(0x44), 0);
        assert_eq!(s.get(field::SUB_RECORD + 0x10), 100_000);
        let cd = CstormSet::default_for(1, true);
        assert_eq!(cd.music_volume(), 0);
        assert!(!cd.extra_terrain());
        assert_eq!(cd.get(0x34), 50);
        assert_eq!(cd.get(0x44), 1);
    }

    #[test]
    fn setters_round_trip() {
        let mut s = CstormSet::default_for(4, false);
        s.set_play_intro(false);
        s.set_music_volume(250);
        s.set_hint_on_menu(true);
        s.set_stay_on_top(true);
        let t = CstormSet::from_bytes(s.to_bytes()).unwrap();
        assert!(!t.play_intro());
        assert_eq!(t.music_volume(), 100);
        assert!(t.hint_on_menu());
        assert!(t.stay_on_top());
    }
}
