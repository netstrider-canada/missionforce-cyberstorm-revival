//! Screen 3, Settings (IDD_SETTINGS): full screen or window, sharp or smoothed pixels (the
//! picture is always made as large as the screen or window allows, design leg 14), the bigger
//! battlefield (extra terrain), hint position, intro, music and the colour-cycling fix, in plain
//! words, and the two experimental Cybrid choices (design leg 19: Cybrids for sale, and refit,
//! which needs the first); Use recommended settings puts the starting values back in the controls. Save writes `launcher.toml`, then
//! rebuilds the game folder from the pristine copy (`install::rebuild_game`) on a worker
//! thread, because the patches are re-applied from scratch on every change (design D5).

use super::ids::*;
use super::win::{self, Screen, Target};
use super::{App, WM_WORK_DONE, WM_WORK_PROGRESS};
use crate::error::Result;
use crate::install::{self, Progress};
use crate::settings::{Music, Settings};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};

/// Music combo rows, in order. Where the tracks came from (the CD or GOG's files) is not the
/// player's concern, so both read On.
const MUSIC_ROWS: [(Music, &str); 2] = [(Music::Tracks, "On"), (Music::Off, "Off")];

/// The read-only "Game version" line (the update is chosen only at install).
fn version_line(edition: &str) -> String {
    let v = match edition {
        "1.10a-en" => "English v1.1 (Sierra's official update)",
        "1.00a-en" => "English v1.00",
        "gog-1.1-en" => "English v1.1 (GOG)",
        other => other,
    };
    format!("Game version: {v}. To change it, install again.")
}

struct SettingsScreen {
    settings: Settings,
    screen: (u32, u32),
    busy: bool,
    saved: bool,
    /// The version check box as it was when Save was pressed.
    updates_wanted: Option<bool>,
}

impl SettingsScreen {
    /// Show `s` in the controls (everything but the screen and version lines).
    fn show_values(&self, h: HWND, s: &Settings) {
        win::set_check(h, IDC_SET_FULLSCREEN, s.fullscreen);
        win::set_check(h, IDC_SET_WINDOW, !s.fullscreen);
        win::set_check(h, IDC_SET_SMOOTH, s.smooth);
        win::set_check(h, IDC_SET_EXTRA_TERRAIN, s.extra_terrain);
        win::set_check(h, IDC_SET_HINT_ON_MENU, s.hint_on_menu);
        win::set_check(h, IDC_SET_PLAY_INTRO, s.play_intro);
        win::set_check(h, IDC_SET_COLOUR_FIX, s.colour_cycling_fix);
        win::combo_select(h, IDC_SET_MUSIC, MUSIC_ROWS.iter().position(|r| r.0 == s.music).unwrap_or(0));
        win::set_text(h, IDC_SET_VOLUME, &s.music_volume.min(100).to_string());
        win::set_check(h, IDC_SET_CYBRIDS, s.cybrids_for_sale);
        win::set_check(h, IDC_SET_CYBRID_REFIT, s.cybrid_refit && s.cybrids_for_sale);
        Self::follow_cybrids(h);
    }

    /// The refit box is enabled only while Cybrids for sale is ticked, and is cleared when it is
    /// not (refit needs the shop: design leg 19).
    fn follow_cybrids(h: HWND) {
        let on = win::is_checked(h, IDC_SET_CYBRIDS);
        if !on {
            win::set_check(h, IDC_SET_CYBRID_REFIT, false);
        }
        win::enable(h, IDC_SET_CYBRID_REFIT, on);
    }

    /// Read the controls into the settings, then save and start the rebuild.
    fn save(&mut self, h: HWND) {
        let vol_text = win::text(h, IDC_SET_VOLUME);
        let Ok(volume) = vol_text.trim().parse::<u32>() else {
            win::warning_box(Some(h), "Volume must be a whole number from 0 to 100.");
            win::focus(h, IDC_SET_VOLUME);
            return;
        };
        if volume > 100 {
            win::warning_box(Some(h), "Volume must be a whole number from 0 to 100.");
            win::focus(h, IDC_SET_VOLUME);
            return;
        }
        let s = &mut self.settings;
        s.smooth = win::is_checked(h, IDC_SET_SMOOTH);
        s.fullscreen = win::is_checked(h, IDC_SET_FULLSCREEN);
        s.extra_terrain = win::is_checked(h, IDC_SET_EXTRA_TERRAIN);
        s.hint_on_menu = win::is_checked(h, IDC_SET_HINT_ON_MENU);
        s.play_intro = win::is_checked(h, IDC_SET_PLAY_INTRO);
        s.colour_cycling_fix = win::is_checked(h, IDC_SET_COLOUR_FIX);
        s.music = win::combo_selected(h, IDC_SET_MUSIC).and_then(|i| MUSIC_ROWS.get(i)).map_or(Music::Tracks, |r| r.0);
        s.music_volume = volume;
        s.cybrids_for_sale = win::is_checked(h, IDC_SET_CYBRIDS);
        s.cybrid_refit = s.cybrids_for_sale && win::is_checked(h, IDC_SET_CYBRID_REFIT);
        if let Err(e) = s.save() {
            win::error_box(Some(h), &format!("The settings could not be saved:\n\n{e}"));
            return;
        }
        self.updates_wanted = Some(win::is_checked(h, IDC_SET_UPDATES));
        let copy = s.clone();
        let target = Target::new(h);
        let started = win::spawn("rebuild", move || {
            let mut report = |p: Progress| {
                win::post(target, WM_WORK_PROGRESS, p);
            };
            let r: Result<()> = install::rebuild_game(&copy, &mut report).map(|_| ());
            win::post(target, WM_WORK_DONE, r);
        });
        if !started {
            win::error_box(Some(h), "The game folder could not be rebuilt (no worker thread).");
            return;
        }
        self.busy = true;
        for id in [IDC_SET_SAVE, IDC_SET_CANCEL, IDC_SET_RECOMMENDED, IDC_SET_CYBRIDS, IDC_SET_CYBRID_REFIT] {
            win::enable(h, id, false);
        }
        win::set_text(h, IDC_SET_STATUS, "Applying the settings to the game folder...");
    }
}

impl Screen for SettingsScreen {
    fn init(&mut self, h: HWND) {
        let (w, hgt) = self.screen;
        win::set_text(h, IDC_SET_SCREEN, &format!("Your screen: {w} x {hgt}"));
        win::set_text(h, IDC_SET_VERSION, &version_line(&self.settings.edition));
        // The version check is the player's consent, not a game setting: Revival's own file,
        // untouched by Use recommended settings (design leg 12, section 8).
        win::set_check(h, IDC_SET_UPDATES, crate::update_check::Choice::load().check);
        win::set_text(h, IDC_SET_UPDATES_NOTE, super::welcome::NOTE_UPDATES);
        for (_, label) in MUSIC_ROWS {
            win::combo_add(h, IDC_SET_MUSIC, label);
        }
        self.show_values(h, &self.settings);
    }

    fn command(&mut self, h: HWND, id: u16, _code: u16) {
        match id {
            IDC_SET_RECOMMENDED if !self.busy => {
                self.show_values(h, &Settings::recommended());
                win::set_text(h, IDC_SET_STATUS, "Recommended settings shown. Press Save to keep them.");
            }
            IDC_SET_CYBRIDS => Self::follow_cybrids(h),
            IDC_SET_SAVE if !self.busy => self.save(h),
            IDC_SET_CANCEL | win::ID_CANCEL if !self.busy => win::end(h, 0),
            _ => {}
        }
    }

    fn app_message(&mut self, h: HWND, msg: u32, _wp: WPARAM, lp: LPARAM) {
        if msg == WM_WORK_PROGRESS {
            // SAFETY: WM_WORK_PROGRESS on this screen is posted only by the rebuild worker with
            // a Progress payload.
            let p: Progress = unsafe { win::take(lp) };
            win::set_text(h, IDC_SET_STATUS, &format!("Applying the settings: {}...", p.name));
            return;
        }
        if msg != WM_WORK_DONE {
            return;
        }
        // SAFETY: WM_WORK_DONE on this screen is posted once by the rebuild worker with a
        // Result<()> payload.
        let r: Result<()> = unsafe { win::take(lp) };
        self.busy = false;
        match r {
            Ok(()) => {
                self.saved = true;
                win::end(h, 1);
            }
            Err(e) => {
                win::set_text(h, IDC_SET_STATUS, "The settings were saved, but the game folder could not be rebuilt.");
                for id in [IDC_SET_SAVE, IDC_SET_CANCEL, IDC_SET_RECOMMENDED, IDC_SET_CYBRIDS] {
                    win::enable(h, id, true);
                }
                Self::follow_cybrids(h);
                win::error_box(Some(h), &format!("The game folder could not be rebuilt with the new settings:\n\n{e}"));
            }
        }
    }
}

/// Show Settings for the loaded install (nothing to do without one); true when saved.
pub fn show(app: &App) -> bool {
    let Some(settings) = app.settings.clone() else { return false };
    let screen = super::screen_size();
    let s = SettingsScreen { settings, screen, busy: false, saved: false, updates_wanted: None };
    let done = win::show(IDD_SETTINGS, s).1;
    // Saved with Save even when the rebuild then failed: the box is not part of the game folder.
    if let Some(on) = done.updates_wanted {
        super::save_update_choice(app, on);
    }
    let saved = done.saved;
    if saved {
        app.info("ui/settings", "settings saved and the game folder rebuilt");
    }
    saved
}
