//! Screen 1, Welcome (IDD_WELCOME): the actions, each with a line saying what it does. Play and
//! Settings stay disabled until an install exists and its settings load; a recorded install
//! whose settings cannot be read is reported in a box when Welcome opens. Remove is always available: Revival
//! makes its log folder the moment it starts, so there is always something of its own to take away.
//!
//! In a build with a track (design leg 9) a Music row sits above Quit: one button turns the
//! launcher's own music off and on, and the line beside it names the tune and links its composer.
//!
//! The top line is the notice (design leg 12, section 8): normally "Use this launcher to:"; when
//! the version check found a newer Revival, that news with an Update link; while an update or a
//! rebuild runs, its progress. An install whose game folder an older Revival built is rebuilt
//! here, before Play, with every button held until it is done (D8).

use super::App;
use super::ids::*;
use super::win::{self, Screen, Target};
use super::{WM_UPDATE_DONE, WM_UPDATE_PROGRESS, WM_UPDATE_RESULT, WM_WORK_DONE, WM_WORK_PROGRESS};
use crate::fetch::{self, Failure, Transport};
use crate::update_check::{self, Source, Version};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};

/// The line under the "Check for new versions" box, on Install's last page and in Settings
/// (design leg 12, section 11; the owner's words of 2026-12-09, design leg 22).
pub(crate) const NOTE_UPDATES: &str =
    "ON: Revival checks its GitHub page for a newer version and offers to install it. No personal data is collected. OFF: No check.";

/// What Welcome's top line says.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Notice {
    /// "Use this launcher to:".
    Default,
    /// A newer version, with the Update link.
    Newer(Version),
    /// The new version is downloading: bytes so far.
    Downloading(Version, u64),
    /// An update failed: the link opens the download page.
    Fallback(Version),
    /// Rebuilding the game folder for this version: the step running.
    Rebuilding(String),
    /// The rebuild finished (this showing only).
    Rebuilt,
    /// The rebuild failed in this session.
    RebuildFailed,
}

/// The notice's words (SysLink markup: `<a>` marks the one link).
fn notice_text(n: &Notice) -> String {
    let ver = crate::install::LAUNCHER_VERSION;
    match n {
        Notice::Default => "Use this launcher to:".into(),
        Notice::Newer(v) => format!("Revival {v} is available. <a>Update now</a>"),
        Notice::Downloading(v, b) => format!("Downloading Revival {v}: {:.1} MB...", *b as f64 / 1_000_000.0),
        Notice::Fallback(v) => format!("Revival {v} is available: download it from the <a>project page</a>."),
        Notice::Rebuilding(step) => format!("Updating the game for Revival {ver}: {step}..."),
        Notice::Rebuilt => format!("The game was updated for Revival {ver}."),
        Notice::RebuildFailed => "The game could not be updated. Press Settings, then Save, to try again.".into(),
    }
}

/// What the user chose.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Install,
    Play,
    Settings,
    Remove,
    Project,
    Manual,
    Credits,
    Quit,
    /// An update put the new version in place and started it; this copy closes (leg 12).
    Restarting,
}

/// The Music row's state (design leg 9, section 7).
#[derive(Clone, Debug, PartialEq, Eq)]
enum MusicRow {
    /// This build has no track: the row does not exist.
    Absent,
    Playing,
    Off,
    /// It could not play; the reason in plain words.
    Failed(String),
}

/// Music off / Music on, while playing / otherwise.
const BTN_MUSIC_OFF: &str = "&Music off";
const BTN_MUSIC_ON: &str = "&Music on";

/// The line beside the Music button (design leg 9 C7): `title` in quotes and
/// `artist` as the link.
fn music_note(row: &MusicRow, title: &str, artist: &str) -> String {
    let who = format!("\"{title}\" by <a>{artist}</a>");
    match row {
        MusicRow::Absent => String::new(),
        MusicRow::Playing => format!("{who} is currently looping. It stops when the game starts. Press this button to stop the loop."),
        MusicRow::Off => format!("The music is off. Press this button to start looping {who}. It automatically stops when the game is launched."),
        MusicRow::Failed(why) => format!("{who} could not be played: {why}."),
    }
}

struct Welcome<'a> {
    app: &'a App,
    music: MusicRow,
    /// Set when an install is recorded but its settings could not be read.
    problem: Option<String>,
    installed: bool,
    action: Action,
    /// The banner bitmap, freed when Welcome is dropped after its dialog closed.
    banner: Option<super::banner::Banner>,
    /// The top line (design leg 12).
    notice: Notice,
    /// The newer version on offer and where it comes from.
    offer: Option<(Version, Source)>,
    /// An update or a rebuild is running: every button is held.
    busy: bool,
    /// The older Revival that built the game folder being rebuilt, for the log.
    rebuild_from: String,
}

impl Welcome<'_> {
    /// Draw the Music row for its state: the button's label and whether it works, and the line.
    fn render_music(&self, h: HWND) {
        let Some(c) = crate::music::built_in() else { return };
        if self.music == MusicRow::Absent {
            return;
        }
        let playing = self.music == MusicRow::Playing;
        win::set_text(h, IDC_WELCOME_MUSIC, if playing { BTN_MUSIC_OFF } else { BTN_MUSIC_ON });
        win::enable(h, IDC_WELCOME_MUSIC, !matches!(self.music, MusicRow::Failed(_)));
        win::set_text(h, IDC_WELCOME_MUSIC_NOTE, &music_note(&self.music, c.title, c.artist));
    }

    /// The Music button: turn the music off (and remember it) or on again.
    fn toggle_music(&mut self, h: HWND) {
        let Some(player) = &self.app.music else { return };
        match self.music {
            MusicRow::Playing => {
                player.stop();
                self.save_choice(true);
                self.app.info("music", "off (the player's choice, saved)");
                self.music = MusicRow::Off;
            }
            MusicRow::Off => match player.play() {
                Ok(()) => {
                    self.save_choice(false);
                    self.app.info("music", "on (the player's choice, saved)");
                    self.music = MusicRow::Playing;
                }
                Err(why) => {
                    self.app.warn("music", &format!("could not start: {why}"));
                    self.music = MusicRow::Failed(super::plain_music_failure(&why));
                }
            },
            MusicRow::Absent | MusicRow::Failed(_) => return,
        }
        self.render_music(h);
        // The Music button is a side control, never the default: give Enter back to Install (or
        // Play), also when a failure just disabled the button that held the focus.
        let main = if self.installed { IDC_WELCOME_PLAY } else { IDC_WELCOME_INSTALL };
        win::set_default(h, main);
        win::focus(h, main);
    }

    /// Remember the choice in music.toml; a failure is a log line only.
    fn save_choice(&self, muted: bool) {
        if let Err(e) = (crate::music::Choice { muted }).save() {
            self.app.warn("music", &format!("the music choice could not be saved: {e}"));
        }
    }
}

impl Welcome<'_> {
    /// Show the notice line, with a Tab stop only while it carries a link.
    fn render_notice(&self, h: HWND) {
        let text = notice_text(&self.notice);
        win::set_tabstop(h, IDC_WELCOME_NOTICE, text.contains("<a>"));
        win::set_text(h, IDC_WELCOME_NOTICE, &text);
    }

    /// Hold every button while an update or a rebuild runs, or give them back.
    fn hold(&mut self, h: HWND, busy: bool) {
        self.busy = busy;
        for id in [IDC_WELCOME_INSTALL, IDC_WELCOME_PROJECT, IDC_WELCOME_MANUAL, IDC_WELCOME_REMOVE, IDC_WELCOME_CREDITS, IDC_WELCOME_QUIT] {
            win::enable(h, id, !busy);
        }
        if self.music != MusicRow::Absent {
            win::enable(h, IDC_WELCOME_MUSIC, !busy && !matches!(self.music, MusicRow::Failed(_)));
        }
        win::enable(h, IDC_WELCOME_PLAY, !busy && self.installed);
        win::enable(h, IDC_WELCOME_SETTINGS, !busy && self.installed);
        if !busy {
            let main = if self.installed { IDC_WELCOME_PLAY } else { IDC_WELCOME_INSTALL };
            win::focus(h, main);
        }
    }

    /// Rebuild the game folder for this version (design leg 12, D8), on a worker.
    fn start_rebuild(&mut self, h: HWND, built_by: String) {
        let Some(settings) = self.app.settings.clone() else { return };
        self.app.info("update", &format!("the game folder was built by Revival {built_by}: rebuilding it for {}", crate::install::LAUNCHER_VERSION));
        self.rebuild_from = built_by;
        let target = Target::new(h);
        let started = win::spawn("rebuild", move || {
            let mut report = |p: crate::install::Progress| {
                win::post(target, WM_WORK_PROGRESS, p);
            };
            let r: crate::error::Result<()> = crate::install::rebuild_game(&settings, &mut report).map(|_| ());
            win::post(target, WM_WORK_DONE, r);
        });
        if started {
            self.hold(h, true);
            self.notice = Notice::Rebuilding("starting".into());
        } else {
            self.app.rebuild_failed.set(true);
            self.notice = Notice::RebuildFailed;
        }
        self.render_notice(h);
    }

    /// Get the offered version, put it in place and start it (design leg 12, section 6), on a worker.
    fn start_update(&mut self, h: HWND) {
        let Some((v, source)) = self.offer.clone() else { return };
        self.app.info("update", &format!("updating to {v} from {}", match &source {
            Source::GitHub(_) => "GitHub".to_string(),
            Source::Folder(f) => f.display().to_string(),
        }));
        let target = Target::new(h);
        let started = win::spawn("update", move || {
            let r = (|| -> Result<(), Failure> {
                let exe = std::env::current_exe().map_err(|e| Failure::Disk(format!("Revival's own file: {e}")))?;
                let dir = exe.parent().map(std::path::Path::to_path_buf).ok_or_else(|| Failure::Disk(exe.display().to_string()))?;
                let scratch = fetch::downloads_dir().unwrap_or_else(|| dir.clone());
                let mut net = match &source {
                    Source::GitHub(_) => Some(fetch::winhttp::WinHttp::open()?),
                    Source::Folder(_) => None,
                };
                let t = net.as_mut().map(|t| t as &mut dyn Transport);
                let new = update_check::fetch_new_exe(&source, t, &dir, &scratch, None, &mut |n| {
                    win::post(target, WM_UPDATE_PROGRESS, n);
                })?;
                let old = dir.join(update_check::OLD_EXE);
                update_check::swap_files(&exe, &new, &old)?;
                if let Err(e) = update_check::restart(&exe, &old) {
                    update_check::unswap_files(&exe, &new, &old);
                    return Err(Failure::Disk(format!("the new version could not be started: {e}")));
                }
                Ok(())
            })();
            win::post(target, WM_UPDATE_DONE, r);
        });
        if started {
            self.hold(h, true);
            self.notice = Notice::Downloading(v, 0);
            self.render_notice(h);
        }
    }

    /// The update failed: say why, offer the download page, and show it on the notice line.
    fn update_failed(&mut self, h: HWND, f: Failure) {
        let Some((v, _)) = self.offer.clone() else { return };
        let why = update_check::reason(&f);
        self.app.warn("update", &format!("updating to {v} failed: {why}"));
        self.hold(h, false);
        self.notice = Notice::Fallback(v);
        self.render_notice(h);
        let text = format!(
            "Revival {v} could not be installed automatically: {why}.\n\nPress OK to open the download page in your browser, or Cancel to stay on this version."
        );
        if win::ask_ok_cancel(Some(h), &text) {
            open_download_page(h);
        }
    }
}

/// Open the newest release's page in the browser.
fn open_download_page(h: HWND) {
    if let Err(e) = crate::report::open_in_browser(update_check::LATEST_URL) {
        win::error_box(Some(h), &format!("The page could not be opened: {e}\n\n{}", update_check::LATEST_URL));
    }
}

/// The Music row's state from the app: no track, no player, a failure, the saved choice, or playing.
fn music_row(app: &App) -> MusicRow {
    if crate::music::built_in().is_none() {
        return MusicRow::Absent;
    }
    if let Some(why) = &app.music_failed {
        return MusicRow::Failed(why.clone());
    }
    match &app.music {
        None => MusicRow::Failed("the music could not be started (details in the log)".into()),
        Some(m) if m.playing() => MusicRow::Playing,
        Some(_) => MusicRow::Off,
    }
}

impl Screen for Welcome<'_> {
    fn init(&mut self, h: HWND) {
        win::set_title(h, &win::main_title());
        self.banner = super::banner::show(h, IDC_WELCOME_BANNER, IDB_BANNER);
        self.render_music(h);
        win::enable(h, IDC_WELCOME_PLAY, self.installed);
        win::enable(h, IDC_WELCOME_SETTINGS, self.installed);
        if self.installed {
            win::set_default(h, IDC_WELCOME_PLAY);
            win::focus(h, IDC_WELCOME_PLAY);
        }
        if let Ok(mut u) = self.app.update.lock() {
            u.welcome = Some(Target::new(h));
            self.offer = u.offer.clone();
        }
        if let Some(p) = self.problem.take() {
            win::error_box(Some(h), &p);
        }
        match (self.app.needs_rebuild.take(), &self.offer) {
            (Some(built_by), _) if self.installed => self.start_rebuild(h, built_by),
            (_, Some((v, _))) => self.notice = Notice::Newer(*v),
            _ if self.app.rebuild_failed.get() => self.notice = Notice::RebuildFailed,
            _ => {}
        }
        self.render_notice(h);
    }

    fn app_message(&mut self, h: HWND, msg: u32, _wp: WPARAM, lp: LPARAM) {
        match msg {
            WM_UPDATE_RESULT => {
                // SAFETY: posted by the update check's worker with a () payload.
                let () = unsafe { win::take(lp) };
                if !self.busy && self.notice == Notice::Default {
                    self.offer = self.app.update.lock().ok().and_then(|u| u.offer.clone());
                    if let Some((v, _)) = &self.offer {
                        self.notice = Notice::Newer(*v);
                        self.render_notice(h);
                    }
                }
            }
            WM_UPDATE_PROGRESS => {
                // SAFETY: posted by the update worker with a u64 payload.
                let n: u64 = unsafe { win::take(lp) };
                if let Notice::Downloading(v, _) = self.notice {
                    self.notice = Notice::Downloading(v, n);
                    self.render_notice(h);
                }
            }
            WM_UPDATE_DONE => {
                // SAFETY: posted once by the update worker with a Result<(), Failure> payload.
                let r: Result<(), Failure> = unsafe { win::take(lp) };
                match r {
                    Ok(()) => {
                        self.action = Action::Restarting;
                        win::end(h, 1);
                    }
                    Err(f) => self.update_failed(h, f),
                }
            }
            WM_WORK_PROGRESS => {
                // SAFETY: posted by the rebuild worker with a Progress payload.
                let p: crate::install::Progress = unsafe { win::take(lp) };
                if matches!(self.notice, Notice::Rebuilding(_)) {
                    self.notice = Notice::Rebuilding(p.name.to_string());
                    self.render_notice(h);
                }
            }
            WM_WORK_DONE => {
                // SAFETY: posted once by the rebuild worker with a Result<()> payload.
                let r: crate::error::Result<()> = unsafe { win::take(lp) };
                self.hold(h, false);
                match r {
                    Ok(()) => {
                        self.app.info("update", &format!("game program rebuilt for Revival {} (was {})", crate::install::LAUNCHER_VERSION, self.rebuild_from));
                        // A newer version on offer matters more than news of the rebuild.
                        self.notice = match &self.offer {
                            Some((v, _)) => Notice::Newer(*v),
                            None => Notice::Rebuilt,
                        };
                    }
                    Err(e) => {
                        self.app.error("update", &format!("the rebuild for Revival {} failed: {e}", crate::install::LAUNCHER_VERSION));
                        self.app.rebuild_failed.set(true);
                        self.notice = Notice::RebuildFailed;
                        self.render_notice(h);
                        win::error_box(
                            Some(h),
                            &format!("The game folder could not be rebuilt for this version of Revival:\n\n{e}\n\nYou can still play. To try again, press Settings and then Save."),
                        );
                    }
                }
                self.render_notice(h);
            }
            _ => {}
        }
    }

    fn command(&mut self, h: HWND, id: u16, _code: u16) {
        if self.busy {
            return; // every button is held while an update or a rebuild runs, Esc included
        }
        if id == IDC_WELCOME_MUSIC {
            self.toggle_music(h);
            return;
        }
        self.action = match id {
            IDC_WELCOME_INSTALL => Action::Install,
            IDC_WELCOME_PLAY if self.installed => Action::Play,
            IDC_WELCOME_SETTINGS if self.installed => Action::Settings,
            IDC_WELCOME_REMOVE => Action::Remove,
            IDC_WELCOME_PROJECT => Action::Project,
            IDC_WELCOME_MANUAL => Action::Manual,
            IDC_WELCOME_CREDITS => Action::Credits,
            IDC_WELCOME_QUIT | win::ID_CANCEL => Action::Quit,
            _ => return,
        };
        win::end(h, 1);
    }

    /// The composer's name in the music line: open the page he chose (design leg 9 C6).
    fn link(&mut self, h: HWND, id: u16) {
        if id == IDC_WELCOME_NOTICE {
            match self.notice {
                Notice::Newer(_) if !self.busy => self.start_update(h),
                Notice::Fallback(_) => open_download_page(h),
                _ => {}
            }
            return;
        }
        let Some(c) = crate::music::built_in().filter(|_| id == IDC_WELCOME_MUSIC_NOTE) else { return };
        if let Err(e) = crate::report::open_in_browser(c.link) {
            win::error_box(Some(h), &format!("The page could not be opened: {e}\n\n{}", c.link));
        }
    }
}

/// What to tell the player when an install is recorded but its settings could not be read.
fn problem_text(app: &App) -> Option<String> {
    match (&app.settings, &app.install_dir, &app.load_error) {
        // Wording approved 2026-11-19; the reason itself is in the log (App::refresh).
        (None, Some(dir), Some(_)) => Some(format!(
            "CyberStorm was installed in {}, but that folder is missing or damaged. Press Install to put it back.",
            dir.display()
        )),
        _ => None,
    }
}

/// Show Welcome and return the user's choice. A template that fails to load ends the loop.
pub fn show(app: &App) -> Action {
    let screen = Welcome {
        app,
        music: music_row(app),
        problem: problem_text(app),
        installed: app.settings.is_some(),
        action: Action::Quit,
        banner: None,
        notice: Notice::Default,
        offer: None,
        busy: false,
        rebuild_from: String::new(),
    };
    let (code, screen) = win::show(IDD_WELCOME, screen);
    if let Ok(mut u) = app.update.lock() {
        u.welcome = None; // a late result waits for the next showing
    }
    if code == -1 {
        win::error_box(None, "Revival's window could not be created (its dialog resources are missing).");
        return Action::Quit;
    }
    screen.action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_notice_fits_one_line_and_only_offers_carry_a_link() {
        let v = Version(0, 2, 0);
        for n in [
            Notice::Default,
            Notice::Newer(v),
            Notice::Downloading(v, 3_210_000),
            Notice::Fallback(v),
            Notice::Rebuilding("Fix the game program".into()),
            Notice::Rebuilt,
            Notice::RebuildFailed,
        ] {
            let t = notice_text(&n);
            let shown = t.replace("<a>", "").replace("</a>", "");
            assert!(shown.chars().count() <= 80, "too long for one line: {shown}");
            let links = matches!(n, Notice::Newer(_) | Notice::Fallback(_));
            assert_eq!(t.contains("<a>"), links, "{t}");
            assert_eq!(t.matches("<a>").count(), t.matches("</a>").count());
        }
        assert_eq!(notice_text(&Notice::Downloading(v, 3_210_000)), "Downloading Revival 0.2.0: 3.2 MB...");
    }
}
