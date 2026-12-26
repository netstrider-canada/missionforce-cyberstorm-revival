//! Screen 3, Settings (IDD_SETTINGS): full screen or window, sharp or smoothed pixels (the
//! picture is always made as large as the screen or window allows), the bigger
//! battlefield (extra terrain), hint position, intro, music and the colour-cycling fix, in plain
//! words, and the two experimental Cybrid choices (Cybrids for sale, and refit,
//! which needs the first); Use recommended settings puts the starting values back in the controls. Save writes `launcher.toml`, then
//! rebuilds the game folder from the pristine copy (`install::rebuild_game`) on a worker
//! thread, because the patches are re-applied from scratch on every change.
//!
//! The settings are in six tabs (Your game, Picture, Sound, Cybrids, Manual, Updates) in one
//! template: [`PAGES`] lists each page's controls, a page change shows one page and hides the
//! rest, and a hidden control keeps its value, so reading and writing are as before. A
//! dialog-loop hook turns Ctrl+Tab and Ctrl+Shift+Tab into a page change and switches to the
//! page of a control whose Alt letter was pressed, so every letter works from any tab.
//!
//! A seventh tab, Mods, is added only in a build that carries a mod (or a
//! fixture build, [`crate::modlayer::FIXTURE`], whose title then says TEST BUILD): the groups
//! down the left, the chosen group's mods in a scrolling pane (`mods_pane.rs`), the values kept
//! in a [`ModsTab`]. Save writes only the changed values to `settings.toml` beside the game before
//! the rebuild; a file with a mistake in it is never written, unless the player presses the
//! page's own Use recommended settings, which replaces it with a fresh one after asking.

use super::ids::*;
use super::mods_pane::{self, Part};
use super::win::{self, Screen, Target};
use crate::modlayer::{self, Description, ModsTab};
use super::{App, WM_WORK_DONE, WM_WORK_PROGRESS};
use crate::error::Result;
use crate::install::{self, Progress};
use crate::screen_rules::alt_letter;
use crate::settings::{Manual, Music, Settings};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Controls::TCN_SELCHANGE;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_SHIFT, VK_TAB};
use windows::Win32::UI::WindowsAndMessaging::{MSG, WM_KEYDOWN, WM_SYSCHAR};

/// The pages of the tab control, in tab order: each page's tab text and its controls.
/// Everything in the template but the tab control, the status line and the three
/// buttons is on exactly one page (`tests/dialogs_rc.rs` checks it, reading this table as text,
/// so keep one page per line).
pub(crate) const PAGES: [(&str, &[u16]); 7] = [
    ("Your game", &[IDC_SET_VERSION, IDC_SET_TABS_NOTE, IDC_SET_RECOMMENDED_NOTE, IDC_SET_SAVE_NOTE]),
    ("Picture", &[IDC_SET_PICTURE_NOTE, IDC_SET_FULLSCREEN, IDC_SET_WINDOW, IDC_SET_SMOOTH, IDC_SET_SMOOTH_NOTE, IDC_SET_EXTRA_TERRAIN, IDC_SET_EXTRA_TERRAIN_NOTE, IDC_SET_COLOUR_FIX, IDC_SET_COLOUR_FIX_NOTE, IDC_SET_HINT_ON_MENU, IDC_SET_HINT_NOTE]),
    ("Sound", &[IDC_SET_PLAY_INTRO, IDC_SET_PLAY_INTRO_NOTE, IDC_SET_MUSIC_NOTE, IDC_SET_MUSIC, IDC_SET_VOLUME_NOTE, IDC_SET_VOLUME, IDC_SET_VOLUME_RANGE_NOTE]),
    ("Cybrids", &[IDC_SET_CYBRIDS_INTRO_NOTE, IDC_SET_CYBRIDS, IDC_SET_CYBRIDS_NOTE, IDC_SET_CYBRIDS_KILLS_NOTE, IDC_SET_CYBRID_REFIT, IDC_SET_CYBRID_REFIT_NOTE]),
    ("Manual", &[IDC_SET_MANUAL_NOTE, IDC_SET_MANUAL_REVIVAL, IDC_SET_MANUAL_REVIVAL_NOTE, IDC_SET_MANUAL_ONLINE, IDC_SET_MANUAL_ONLINE_NOTE]),
    ("Updates", &[IDC_SET_UPDATES, IDC_SET_UPDATES_NOTE]),
    ("Mods", &[IDC_SET_MODS_INTRO, IDC_SET_MODS_GROUPS, IDC_SET_MODS_PANE, IDC_SET_MODS_BROKEN, IDC_SET_MODS_DEFAULTS]),
];

/// The Mods page: the last, and a tab only in a build that carries a mod.
const MODS_PAGE: usize = 6;

/// The notification Settings sends itself (as `WM_COMMAND` from the tab control) after a page
/// change, so the status line follows the page whichever way it was changed.
const PAGE_SHOWN: u16 = 0x7E01;

/// The gap between the Your game tab's lines, in dialog units (the page's other gaps).
const YOUR_GAME_GAP: i32 = 8;

/// The Sound page, where a bad volume is shown.
const SOUND_PAGE: usize = 2;

/// Show page `p`'s controls and hide every other page's, and choose its tab. On the Mods page
/// the pane and the broken-file line take one place: the line is shown when it has its text
/// (set only when `settings.toml` has a mistake in it), the pane otherwise. While that line is
/// shown, its own Use recommended settings button is the only one on the page: the shared one
/// below is hidden there (shown again on every other page, and once the file is fixed), so the
/// page never shows two buttons with the same words that do different things.
fn show_page(h: HWND, p: usize) {
    win::tab_select(h, IDC_SET_TABS, p);
    // Hide first, then show, so two pages are never on screen together.
    for (i, (_, ids)) in PAGES.iter().enumerate() {
        if i != p {
            ids.iter().for_each(|&id| win::visible(h, id, false));
        }
    }
    let broken = !win::text(h, IDC_SET_MODS_BROKEN).is_empty();
    for &id in PAGES[p].1 {
        let alone = match id {
            IDC_SET_MODS_PANE => !broken,
            IDC_SET_MODS_BROKEN | IDC_SET_MODS_DEFAULTS => broken,
            _ => true,
        };
        win::visible(h, id, alone);
    }
    win::visible(h, IDC_SET_RECOMMENDED, !(p == MODS_PAGE && broken));
    win::post_command(h, IDC_SET_TABS, PAGE_SHOWN);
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
        let next = crate::screen_rules::next_page(now, win::tab_count(h, IDC_SET_TABS), win::key_held(VK_SHIFT));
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

/// The player's game as the Your game tab names it.
fn edition_name(edition: &str) -> &str {
    match edition {
        "1.10a-en" => "English v1.1 (Sierra's official update)",
        "1.00a-en" => "English v1.00",
        "gog-1.1-en" => "English v1.1 (GOG)",
        other => other,
    }
}

/// The read-only "Your CyberStorm game version" line (the update is chosen only at install).
fn version_line(edition: &str) -> String {
    let v = edition_name(edition);
    format!("Your CyberStorm game version: {v}. To change it, install again.")
}

/// The mods the Mods tab lists: a fixture build's made-up ones, else the mods this build
/// installs (none without the mod layer). A description that cannot be read is left out.
fn tab_mods() -> Vec<Description> {
    if !modlayer::FIXTURE.is_empty() {
        return modlayer::FIXTURE.iter().filter_map(|t| Description::parse(t).ok()).collect();
    }
    crate::install::modlayer_mods().map(|v| v.into_iter().map(|(d, _)| d).collect()).unwrap_or_default()
}

/// `settings.toml` beside the game in install folder `install_dir`.
fn mods_file(install_dir: &std::path::Path) -> std::path::PathBuf {
    install_dir.join("game").join(modlayer::SETTINGS_FILE)
}

/// The Mods tab for `mods` on the game in `install_dir`: `settings.toml` read as it is now (a file
/// that is there but cannot be read counts as having a mistake in it).
fn load_mods(mods: Vec<Description>, install_dir: &std::path::Path, edition: &str) -> ModsTab {
    match std::fs::read(mods_file(install_dir)) {
        Ok(bytes) => ModsTab::load(mods, edition, Some(&bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => ModsTab::load(mods, edition, None),
        Err(_) => {
            let mut t = ModsTab::load(mods, edition, None);
            t.broken = true;
            t
        }
    }
}

/// The Mods page's state while it exists.
struct Mods {
    tab: ModsTab,
    /// The pane, made in place of IDC_SET_MODS_PANE.
    pane: HWND,
    /// The mods the pane shows (the chosen group's).
    shown: Vec<usize>,
    /// The note of a mod that is not for the player's game.
    not_for: String,
}

struct SettingsScreen {
    settings: Settings,
    screen: (u32, u32),
    busy: bool,
    saved: bool,
    /// The version check box as it was when Save was pressed.
    updates_wanted: Option<bool>,
    /// The Mods tab, in a build that carries a mod.
    mods: Option<Mods>,
    /// The status line's text on the other pages (the Mods page shows its own count there).
    status: String,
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
    /// not (refit needs the shop).
    fn follow_cybrids(h: HWND) {
        let on = win::is_checked(h, IDC_SET_CYBRIDS);
        if !on {
            win::set_check(h, IDC_SET_CYBRID_REFIT, false);
        }
        win::enable(h, IDC_SET_CYBRID_REFIT, on);
    }

    /// Fill the group list with each group's name and its "on / all", the counts lined up on the
    /// right (the list is owner-drawn: `win::list_fill`), keeping the
    /// chosen line (the first when none is).
    fn show_groups(&self, h: HWND) {
        let Some(m) = &self.mods else { return };
        let rows = m.tab.groups();
        let lines: Vec<String> = rows.iter().map(|(name, on, all)| format!("{name}\t{on} / {all}")).collect();
        win::list_fill(h, IDC_SET_MODS_GROUPS, &lines);
    }

    /// The name of the group list's chosen line.
    fn chosen_group(&self, h: HWND) -> String {
        let Some(m) = &self.mods else { return String::new() };
        let rows = m.tab.groups();
        let i = win::list_selected(h, IDC_SET_MODS_GROUPS).unwrap_or(0).min(rows.len().saturating_sub(1));
        rows.get(i).map(|r| r.0.clone()).unwrap_or_default()
    }

    /// Show the chosen group's mods in the pane.
    fn show_group(&mut self, h: HWND) {
        let g = self.chosen_group(h);
        let Some(m) = &mut self.mods else { return };
        m.shown = m.tab.mods_of(&g);
        mods_pane::fill(m.pane, &m.tab, &m.shown, &m.not_for);
    }

    /// After a value changed: the pane's greyed states, the group counts and the status line.
    fn mods_changed(&mut self, h: HWND) {
        if let Some(m) = &self.mods {
            mods_pane::refresh(m.pane, &m.tab, &m.shown);
        }
        self.show_groups(h);
        self.show_status(h);
    }

    /// The status line for the page shown: the Mods page's count, or the other pages' message.
    fn show_status(&self, h: HWND) {
        let text = match &self.mods {
            Some(m) if win::tab_selected(h, IDC_SET_TABS) == MODS_PAGE => m.tab.status(),
            _ => self.status.clone(),
        };
        if win::text(h, IDC_SET_STATUS) != text {
            win::set_text(h, IDC_SET_STATUS, &text);
        }
    }

    /// A control of the pane was used: keep its value (a tick box ticked or cleared, a choice made).
    fn mods_command(&mut self, h: HWND, id: u16, code: u16) {
        const BN_CLICKED: u16 = 0;
        const BN_DOUBLECLICKED: u16 = 5;
        const CBN_SELCHANGE: u16 = 1;
        let Some((i, part)) = mods_pane::part(id) else { return };
        let Some(m) = &mut self.mods else { return };
        if i >= m.tab.mods.len() || self.busy || m.tab.broken {
            return;
        }
        match part {
            Part::Tick if code == BN_CLICKED || code == BN_DOUBLECLICKED => {
                m.tab.now[i].on = win::is_checked(m.pane, id);
            }
            Part::Setting(k) if k < m.tab.mods[i].settings.len() => {
                let s = &m.tab.mods[i].settings[k];
                if s.is_yes_or_no() && (code == BN_CLICKED || code == BN_DOUBLECLICKED) {
                    let want = if win::is_checked(m.pane, id) { "true" } else { "false" };
                    m.tab.now[i].settings[k] = s.choices.iter().position(|c| c == want).unwrap_or(0);
                } else if !s.is_yes_or_no() && code == CBN_SELCHANGE {
                    if let Some(c) = win::combo_selected(m.pane, id) {
                        m.tab.now[i].settings[k] = c.min(s.choices.len() - 1);
                    }
                } else {
                    return;
                }
            }
            _ => return,
        }
        self.mods_changed(h);
    }

    /// The Mods page's own "Use recommended settings", shown only for a broken settings.toml: ask,
    /// then write a fresh file with every mod's recommended (default) setting and show the pane.
    fn fresh_mods_file(&mut self, h: HWND) {
        let Some(m) = &self.mods else { return };
        let ask = "This replaces the mods settings file (settings.toml, next to the game) with a new one that has every mod's recommended setting. What is in it now is lost.";
        if !win::ask_ok_cancel(Some(h), ask) {
            return;
        }
        let path = mods_file(&self.settings.install_dir);
        let written = m.tab.fresh_file().and_then(|t| std::fs::write(&path, t).map_err(|e| crate::error::Error::io(format!("writing {}", path.display()), e)));
        if let Err(e) = written {
            win::error_box(Some(h), &format!("The mods settings file could not be written:\n\n{e}"));
            return;
        }
        let mods = m.tab.mods.clone();
        let tab = load_mods(mods, &self.settings.install_dir, &self.settings.edition);
        if let Some(m) = &mut self.mods {
            m.tab = tab;
        }
        win::set_text(h, IDC_SET_MODS_BROKEN, "");
        show_page(h, MODS_PAGE);
        win::enable(h, IDC_SET_MODS_GROUPS, true);
        self.show_groups(h);
        self.show_group(h);
        self.show_status(h);
        win::focus(h, IDC_SET_MODS_GROUPS);
    }

    /// Whether the shared Use recommended settings is hidden: on the Mods page while its
    /// settings.toml is broken, where the page's own button of that name stands instead.
    fn recommended_hidden(&self, h: HWND) -> bool {
        self.mods.as_ref().is_some_and(|m| m.tab.broken) && win::tab_selected(h, IDC_SET_TABS) == MODS_PAGE
    }

    /// Read the controls into the settings, then save and start the rebuild.
    fn save(&mut self, h: HWND) {
        let vol_text = win::text(h, IDC_SET_VOLUME);
        let Some(volume) = crate::screen_rules::volume(&vol_text) else {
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
        // The mods' settings: only the values that changed, into the file as it is now (never
        // one with a mistake in it, for which edits() is empty).
        if let Some(m) = &mut self.mods {
            if m.tab.changed_count() > 0 {
                let path = mods_file(&s.install_dir);
                let text = match std::fs::read(&path) {
                    Ok(b) => String::from_utf8(b).ok(),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
                    Err(_) => None,
                };
                let written = match text.map(|t| m.tab.apply(&t)) {
                    Some(Ok(t)) => std::fs::write(&path, t).map_err(|e| e.to_string()),
                    Some(Err(e)) => Err(e.to_string()),
                    None => Err("the file could not be read".to_string()),
                };
                if let Err(e) = written {
                    win::error_box(Some(h), &format!("The mods settings could not be saved:\n\n{e}"));
                    return;
                }
                m.tab.saved = m.tab.now.clone();
            }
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
        for id in [IDC_SET_SAVE, IDC_SET_CANCEL, IDC_SET_RECOMMENDED, IDC_SET_CYBRIDS, IDC_SET_CYBRID_REFIT, IDC_SET_TABS, IDC_SET_MODS_GROUPS, IDC_SET_MODS_PANE] {
            win::enable(h, id, false);
        }
        win::set_text(h, IDC_SET_STATUS, "Applying the settings to the game folder...");
    }
}

impl Screen for SettingsScreen {
    fn init(&mut self, h: HWND) {
        let (w, hgt) = self.screen;
        // One box, so the two lines sit together whether or not the version wraps.
        let screen = format!("Your detected screen size: {w} x {hgt}");
        win::set_text(h, IDC_SET_VERSION, &format!("{}\r\n{screen}", version_line(&self.settings.edition)));
        // Each line of Your game takes the height its text needs (a long edition name wraps the
        // version, and the font wraps a note on one PC but not another), 8 dialog units apart.
        win::stack_to_text(h, &[IDC_SET_VERSION, IDC_SET_TABS_NOTE, IDC_SET_RECOMMENDED_NOTE, IDC_SET_SAVE_NOTE], YOUR_GAME_GAP);
        // The version check is the player's consent, not a game setting: Revival's own file,
        // untouched by Use recommended settings.
        win::set_check(h, IDC_SET_UPDATES, crate::update_check::Choice::load().check);
        win::set_text(h, IDC_SET_UPDATES_NOTE, super::welcome::NOTE_UPDATES);
        for (_, label) in MUSIC_ROWS {
            win::combo_add(h, IDC_SET_MUSIC, label);
        }
        self.show_values(h, &self.settings);
        win::use_tab_page_texture(h);
        // The Mods tab only when this build carries a mod.
        let mods = tab_mods();
        let pages = if mods.is_empty() { MODS_PAGE } else { PAGES.len() };
        for (name, _) in &PAGES[..pages] {
            win::tab_add(h, IDC_SET_TABS, name);
        }
        if !mods.is_empty() {
            if !modlayer::FIXTURE.is_empty() {
                win::set_title(h, "Game settings (TEST BUILD)");
            }
            let tab = load_mods(mods, &self.settings.install_dir, &self.settings.edition);
            let not_for = format!("Not for your game ({}).", edition_name(&self.settings.edition));
            if let Some(pane) = mods_pane::create(h) {
                if tab.broken {
                    win::enable(h, IDC_SET_MODS_GROUPS, false);
                } else {
                    win::set_text(h, IDC_SET_MODS_BROKEN, "");
                }
                self.mods = Some(Mods { tab, pane, shown: Vec::new(), not_for });
                self.show_groups(h);
                win::list_select(h, IDC_SET_MODS_GROUPS, 0);
                self.show_group(h);
            }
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

    fn command(&mut self, h: HWND, id: u16, code: u16) {
        const LBN_SELCHANGE: u16 = 1;
        if id >= mods_pane::FIRST_ID {
            self.mods_command(h, id, code);
            return;
        }
        match id {
            IDC_SET_TABS if code == PAGE_SHOWN && !self.busy => self.show_status(h),
            IDC_SET_MODS_GROUPS if code == LBN_SELCHANGE => self.show_group(h),
            IDC_SET_MODS_DEFAULTS if !self.busy => self.fresh_mods_file(h),
            // Hidden on the Mods page while settings.toml is broken (show_page); an Alt+R that
            // still reaches it there does nothing, as a hidden button should.
            IDC_SET_RECOMMENDED if !self.busy && !self.recommended_hidden(h) => {
                self.show_values(h, &Settings::recommended());
                self.status = "Recommended settings shown. Press Save to keep them.".to_string();
                if let Some(m) = &mut self.mods {
                    m.tab.recommend();
                }
                self.mods_changed(h);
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
                self.status = "The settings were saved, but the game folder could not be rebuilt.".to_string();
                win::set_text(h, IDC_SET_STATUS, &self.status);
                for id in [IDC_SET_SAVE, IDC_SET_CANCEL, IDC_SET_RECOMMENDED, IDC_SET_CYBRIDS, IDC_SET_TABS, IDC_SET_MODS_PANE] {
                    win::enable(h, id, true);
                }
                if self.mods.as_ref().is_some_and(|m| !m.tab.broken) {
                    win::enable(h, IDC_SET_MODS_GROUPS, true);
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
    let s = SettingsScreen { settings, screen, busy: false, saved: false, updates_wanted: None, mods: None, status: String::new() };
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
