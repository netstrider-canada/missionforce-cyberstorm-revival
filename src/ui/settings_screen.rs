//! Screen 3, Settings (IDD_SETTINGS): full screen or window, sharp or smoothed pixels (the
//! picture is always made as large as the screen or window allows, design leg 14), the bigger
//! battlefield (extra terrain), hint position, intro, music and the colour-cycling fix, in plain
//! words, and the two experimental Cybrid choices (design leg 19: Cybrids for sale, and refit,
//! which needs the first); Use recommended settings puts the starting values back in the controls. Save writes `launcher.toml`, then
//! rebuilds the game folder from the pristine copy (`install::rebuild_game`) on a worker
//! thread, because the patches are re-applied from scratch on every change (design D5).
//!
//! Design leg 22 puts the settings in six tabs (Your game, Picture, Sound, Cybrids, Manual, Updates) in one
//! template: [`PAGES`] lists each page's controls, a page change shows one page and hides the
//! rest, and a hidden control keeps its value, so reading and writing are as before. A
//! dialog-loop hook turns Ctrl+Tab and Ctrl+Shift+Tab into a page change and switches to the
//! page of a control whose Alt letter was pressed, so every letter works from any tab.

use super::ids::*;
use super::win::{self, Screen, Target};
use super::{App, WM_WORK_DONE, WM_WORK_PROGRESS};
use crate::error::Result;
use crate::install::{self, Progress};
use crate::settings::{Manual, Music, Settings};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Controls::TCN_SELCHANGE;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_SHIFT, VK_TAB};
use windows::Win32::UI::WindowsAndMessaging::{MSG, WM_KEYDOWN, WM_SYSCHAR};

/// The pages of the tab control, in tab order: each page's tab text and its controls (design
/// leg 22). Everything in the template but the tab control, the status line and the three
/// buttons is on exactly one page (`tests/dialogs_rc.rs` checks it, reading this table as text,
/// so keep one page per line).
pub(crate) const PAGES: [(&str, &[u16]); 6] = [
    ("Your game", &[IDC_SET_VERSION, IDC_SET_TABS_NOTE, IDC_SET_RECOMMENDED_NOTE, IDC_SET_SAVE_NOTE]),
    ("Picture", &[IDC_SET_PICTURE_NOTE, IDC_SET_FULLSCREEN, IDC_SET_WINDOW, IDC_SET_SMOOTH, IDC_SET_SMOOTH_NOTE, IDC_SET_EXTRA_TERRAIN, IDC_SET_EXTRA_TERRAIN_NOTE, IDC_SET_COLOUR_FIX, IDC_SET_COLOUR_FIX_NOTE, IDC_SET_HINT_ON_MENU, IDC_SET_HINT_NOTE]),
    ("Sound", &[IDC_SET_PLAY_INTRO, IDC_SET_PLAY_INTRO_NOTE, IDC_SET_MUSIC_NOTE, IDC_SET_MUSIC, IDC_SET_VOLUME_NOTE, IDC_SET_VOLUME, IDC_SET_VOLUME_RANGE_NOTE]),
    ("Cybrids", &[IDC_SET_CYBRIDS_INTRO_NOTE, IDC_SET_CYBRIDS, IDC_SET_CYBRIDS_NOTE, IDC_SET_CYBRIDS_KILLS_NOTE, IDC_SET_CYBRID_REFIT, IDC_SET_CYBRID_REFIT_NOTE]),
    ("Manual", &[IDC_SET_MANUAL_NOTE, IDC_SET_MANUAL_REVIVAL, IDC_SET_MANUAL_REVIVAL_NOTE, IDC_SET_MANUAL_ONLINE, IDC_SET_MANUAL_ONLINE_NOTE]),
    ("Updates", &[IDC_SET_UPDATES, IDC_SET_UPDATES_NOTE]),
];

/// The gap between the Your game tab's lines, in dialog units (the page's other gaps).
const YOUR_GAME_GAP: i32 = 8;

/// The Sound page, where a bad volume is shown.
const SOUND_PAGE: usize = 2;

/// Show page `p`'s controls and hide every other page's, and choose its tab.
fn show_page(h: HWND, p: usize) {
    win::tab_select(h, IDC_SET_TABS, p);
    // Hide first, then show, so two pages are never on screen together.
    for (i, (_, ids)) in PAGES.iter().enumerate() {
        if i != p {
            ids.iter().for_each(|&id| win::visible(h, id, false));
        }
    }
    PAGES[p].1.iter().for_each(|&id| win::visible(h, id, true));
}

/// The Alt letter (lower case) of a control text, after its single `&`.
fn alt_letter(text: &str) -> Option<char> {
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '&' {
            match chars.next() {
                Some('&') => {}
                k => return k.map(|k| k.to_ascii_lowercase()),
            }
        }
    }
    None
}

/// What the dialog-loop hook does with message `m` for Settings `h`, `letters` being each page
/// control's Alt letter and its page: Ctrl+Tab and Ctrl+Shift+Tab move to the next or previous
/// page (eaten), and an Alt letter of a control on another page first switches to that page
/// (then left to the dialog manager, which presses the control as usual). Nothing changes
/// while the tab control is disabled (the rebuild runs).
fn filter(h: HWND, letters: &[(char, usize)], m: &MSG) -> bool {
    if !win::is_own(h, m.hwnd) || !win::is_enabled(h, IDC_SET_TABS) {
        return false;
    }
    let now = win::tab_selected(h, IDC_SET_TABS);
    if m.message == WM_KEYDOWN && m.wParam.0 == usize::from(VK_TAB.0) && win::key_held(VK_CONTROL) {
        let n = PAGES.len();
        let next = if win::key_held(VK_SHIFT) { (now + n - 1) % n } else { (now + 1) % n };
        let on_tabs = win::focused_id(h) == IDC_SET_TABS;
        show_page(h, next);
        // The focus stays on the tabs when it was there; otherwise it goes to the new page's
        // first control, never left on a hidden one.
        if !on_tabs {
            win::focus_after(h, IDC_SET_TABS);
        }
        return true;
    }
    if m.message == WM_SYSCHAR {
        let k = char::from_u32(m.wParam.0 as u32).map(|c| c.to_ascii_lowercase());
        if let Some(&(_, p)) = letters.iter().find(|(c, _)| Some(*c) == k) {
            if p != now {
                show_page(h, p);
            }
        }
    }
    false
}

/// Music combo rows, in order. Where the tracks came from (the CD or GOG's files) is not the
/// player's concern, so both read On.
const MUSIC_ROWS: [(Music, &str); 2] = [(Music::Tracks, "On"), (Music::Off, "Off")];

/// The read-only "Your CyberStorm game version" line (the update is chosen only at install).
fn version_line(edition: &str) -> String {
    let v = match edition {
        "1.10a-en" => "English v1.1 (Sierra's official update)",
        "1.00a-en" => "English v1.00",
        "gog-1.1-en" => "English v1.1 (GOG)",
        other => other,
    };
    format!("Your CyberStorm game version: {v}. To change it, install again.")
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
        win::set_check(h, IDC_SET_MANUAL_REVIVAL, s.manual == Manual::Revival);
        win::set_check(h, IDC_SET_MANUAL_ONLINE, s.manual == Manual::Online);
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
        let Some(volume) = vol_text.trim().parse::<u32>().ok().filter(|v| *v <= 100) else {
            // The volume box is on Sound: show that page before pointing at it.
            show_page(h, SOUND_PAGE);
            win::warning_box(Some(h), "Volume must be a whole number from 0 to 100.");
            win::focus(h, IDC_SET_VOLUME);
            return;
        };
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
        s.manual = if win::is_checked(h, IDC_SET_MANUAL_ONLINE) { Manual::Online } else { Manual::Revival };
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
        for id in [IDC_SET_SAVE, IDC_SET_CANCEL, IDC_SET_RECOMMENDED, IDC_SET_CYBRIDS, IDC_SET_CYBRID_REFIT, IDC_SET_TABS] {
            win::enable(h, id, false);
        }
        win::set_text(h, IDC_SET_STATUS, "Applying the settings to the game folder...");
    }
}

impl Screen for SettingsScreen {
    fn init(&mut self, h: HWND) {
        let (w, hgt) = self.screen;
        // One box, so the two lines sit together whether or not the version wraps (design leg 22).
        let screen = format!("Your detected screen size: {w} x {hgt}");
        win::set_text(h, IDC_SET_VERSION, &format!("{}\r\n{screen}", version_line(&self.settings.edition)));
        // Each line of Your game takes the height its text needs (a long edition name wraps the
        // version, and the font wraps a note on one PC but not another), 8 dialog units apart.
        win::stack_to_text(h, &[IDC_SET_VERSION, IDC_SET_TABS_NOTE, IDC_SET_RECOMMENDED_NOTE, IDC_SET_SAVE_NOTE], YOUR_GAME_GAP);
        // The version check is the player's consent, not a game setting: Revival's own file,
        // untouched by Use recommended settings (design leg 12, section 8).
        win::set_check(h, IDC_SET_UPDATES, crate::update_check::Choice::load().check);
        win::set_text(h, IDC_SET_UPDATES_NOTE, super::welcome::NOTE_UPDATES);
        for (_, label) in MUSIC_ROWS {
            win::combo_add(h, IDC_SET_MUSIC, label);
        }
        self.show_values(h, &self.settings);
        win::use_tab_page_texture(h);
        for (name, _) in PAGES {
            win::tab_add(h, IDC_SET_TABS, name);
        }
        show_page(h, 0);
        // The tabs are last in the template (under the pages, so they never paint over them);
        // the window still opens with the focus on them, as the first stop of the Tab cycle.
        win::focus(h, IDC_SET_TABS);
        let letters: Vec<(char, usize)> = PAGES
            .iter()
            .enumerate()
            .flat_map(|(p, (_, ids))| ids.iter().filter_map(move |&id| alt_letter(&win::text(h, id)).map(|k| (k, p))))
            .collect();
        win::set_msg_filter(move |m| filter(h, &letters, m));
    }

    fn notify(&mut self, h: HWND, id: u16, code: u32) {
        if id == IDC_SET_TABS && code == TCN_SELCHANGE {
            show_page(h, win::tab_selected(h, IDC_SET_TABS));
        }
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
                for id in [IDC_SET_SAVE, IDC_SET_CANCEL, IDC_SET_RECOMMENDED, IDC_SET_CYBRIDS, IDC_SET_TABS] {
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
    win::clear_msg_filter();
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
