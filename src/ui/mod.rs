//! Revival's window: seven Win32 dialogs (design D3, leg 6 for Remove, leg 10 for Credits) driven
//! one after another.
//!
//! Flow: Welcome is the hub. Each button closes it and opens one screen (Install, Settings,
//! Play, Uninstall, Credits); when that screen closes, Welcome opens again with the install state
//! re-read. Report a problem opens only from Play, after the game stops with an error. Quit
//! ends the loop.
//!
//! - [`win`] holds the dialog framework and every Win32 wrapper.
//! - [`welcome`], [`install_screen`], [`settings_screen`], [`play`], [`report_screen`] are the
//!   screens, one file each.
//! - [`ids`] is the control-id table shared with `resources/ids.h`.
//!
//! Revival's own updates (design leg 12): when the player has turned the check on, a worker asks
//! GitHub once a day for the newest version at start-up and leaves any offer in [`App::update`]
//! for Welcome to show. Updating swaps Revival's program and starts the new one with
//! `--updated-from`; the new one deletes the old file and Welcome rebuilds the game folder when
//! the install record says an older Revival built it.
//!
//! Long work (the install, rebuilding the game folder, the game itself) runs on a worker
//! thread that posts `WM_APP` messages back, so the window keeps painting. Errors reach the
//! user as message boxes carrying the error's plain-words text. A panic shows a message box
//! from the panic hook before the process ends (the release profile aborts on panic, so the
//! hook, not `catch_unwind`, is what guarantees the user sees something).

mod banner;
mod credits_screen;
pub mod ids;
mod install_screen;
mod play;
mod remove_screen;
mod report_screen;
mod settings_screen;
mod welcome;
mod win;

use crate::error::{Error, Result};
use crate::logging::{self, Logger};
use crate::settings::Settings;
use crate::update_check::{self, Choice, Latest, Source, Version};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use windows::Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoTaskMemFree};
use windows::Win32::UI::Controls::{
    ICC_LINK_CLASS, ICC_PROGRESS_CLASS, ICC_STANDARD_CLASSES, ICC_TAB_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx,
};
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN, WM_APP};
use windows::core::PCWSTR;

/// Worker thread -> dialog: a progress update (payload depends on the screen).
pub(crate) const WM_WORK_PROGRESS: u32 = WM_APP + 1;
/// Worker thread -> dialog: the work finished (payload depends on the screen).
pub(crate) const WM_WORK_DONE: u32 = WM_APP + 2;
/// Update-check worker -> Welcome: a newer version was found (payload `()`; the offer is in
/// [`App::update`]).
pub(crate) const WM_UPDATE_RESULT: u32 = WM_APP + 3;
/// Update worker -> Welcome: bytes of the new version written so far (payload `u64`).
pub(crate) const WM_UPDATE_PROGRESS: u32 = WM_APP + 4;
/// Update worker -> Welcome: the new version is in place and started, or why not (payload
/// `Result<(), fetch::Failure>`).
pub(crate) const WM_UPDATE_DONE: u32 = WM_APP + 5;
/// Game worker -> Play: the game's process exists, so Play hides itself until the game ends
/// (payload `()`).
pub(crate) const WM_GAME_STARTED: u32 = WM_APP + 6;

/// What the update check found and where Welcome is, shared with the check's worker thread.
#[derive(Default)]
pub(crate) struct UpdateShared {
    /// A newer version and where to get it, once found.
    pub offer: Option<(Version, Source)>,
    /// Welcome's window while it is open, so a late result can be shown at once.
    pub welcome: Option<win::Target>,
}

/// Everything the screens share between them.
pub(crate) struct App {
    /// The loaded settings when an install exists and its `launcher.toml` reads.
    pub settings: Option<Settings>,
    /// The install folder the install record names, even when its settings failed to load.
    pub install_dir: Option<PathBuf>,
    /// Why the recorded install could not be loaded, in plain words.
    pub load_error: Option<String>,
    /// The launcher log (absent only when the log folder cannot be created).
    pub logger: Option<Logger>,
    /// Exit code of the last game run in this session, for the report's title.
    pub last_exit: Option<i32>,
    /// The launcher's own music player, in a build with a track whose player started (leg 9).
    pub music: Option<crate::music::Player>,
    /// Why the music is not playing although the player would want it, in plain words, for
    /// Welcome's line (leg 9, section 9).
    pub music_failed: Option<String>,
    /// The update check's findings (design leg 12).
    pub update: Arc<Mutex<UpdateShared>>,
    /// Set by [`App::refresh`] to the version of the older Revival that built the installed
    /// game folder; Welcome rebuilds it and takes this (design leg 12, D8).
    pub needs_rebuild: Cell<Option<String>>,
    /// A rebuild for a new version failed in this session: Welcome says so and does not retry.
    pub rebuild_failed: Cell<bool>,
}

impl App {
    /// Open the log and read the install state.
    fn new() -> App {
        let logger = logging::default_dir().and_then(|d| Logger::open(&d).ok());
        let mut app = App {
            settings: None,
            install_dir: None,
            load_error: None,
            logger,
            last_exit: None,
            music: None,
            music_failed: None,
            update: Arc::default(),
            needs_rebuild: Cell::new(None),
            rebuild_failed: Cell::new(false),
        };
        app.refresh(None);
        app
    }

    /// Re-read the install state from the install record, or from `fallback` when there is
    /// none (an install that succeeded but could not write the record).
    pub fn refresh(&mut self, fallback: Option<PathBuf>) {
        self.settings = None;
        self.load_error = None;
        self.install_dir = crate::install::installed_dir().or(fallback); // %LOCALAPPDATA%\CyberStormRevival\install.toml
        if let Some(dir) = &self.install_dir {
            match Settings::load(dir) {
                Ok(s) => {
                    if let Some(l) = self.logger.take() {
                        self.logger = Some(l.with_install_dir(dir));
                    }
                    self.settings = Some(s);
                    // An install whose game folder an older Revival built is rebuilt by this one
                    // before Play (design leg 12, D8); not again in a session where that failed.
                    let built_by = crate::install::recorded_version();
                    if !self.rebuild_failed.get() && built_by.as_deref().is_some_and(|v| v != crate::install::LAUNCHER_VERSION) {
                        self.needs_rebuild.set(built_by);
                    }
                }
                Err(e) => {
                    // The player is told in plain words (welcome::problem_text); the reason goes here.
                    self.error("ui", &format!("the install recorded at {} could not be read: {e}", dir.display()));
                    self.load_error = Some(e.to_string());
                }
            }
        }
    }

    /// Write an INFO line (logging failures are ignored: there is nowhere to report them).
    pub fn info(&self, step: &str, msg: &str) {
        if let Some(l) = &self.logger {
            l.info(step, msg);
        }
    }

    /// Write a WARN line.
    pub fn warn(&self, step: &str, msg: &str) {
        if let Some(l) = &self.logger {
            l.warn(step, msg);
        }
    }

    /// Start the launcher's own music, when this build has a track (design leg 9, section 9):
    /// load the player, then play unless the player turned it off earlier. Every failure is a
    /// log line and Welcome's line, never a box.
    fn start_music(&mut self) {
        let Some(credit) = crate::music::built_in() else { return };
        let player = match crate::music::Player::start() {
            Ok(p) => p,
            Err(why) => {
                self.warn("music", &why);
                self.music_failed = Some("the music could not be started (details in the log)".into());
                return;
            }
        };
        let choice = match crate::music::path().map(|p| crate::music::Choice::load_at(&p)) {
            Some(Err(e)) => {
                self.warn("music", &format!("{} could not be read ({e}); the music plays", crate::music::FILE_NAME));
                crate::music::Choice::default()
            }
            Some(Ok(c)) => c,
            None => crate::music::Choice::default(),
        };
        if choice.muted {
            self.info("music", "not started: the player turned it off earlier");
        } else {
            match player.play() {
                Ok(()) => self.info(
                    "music",
                    &format!(
                        "playing {} by {} at {} Hz, volume {} of 100",
                        credit.title,
                        credit.artist,
                        crate::music::RATE,
                        crate::music::VOLUME
                    ),
                ),
                Err(why) => {
                    self.warn("music", &why);
                    self.music_failed = Some(plain_music_failure(&why));
                }
            }
        }
        self.music = Some(player);
    }

    /// Play again after the game, unless the player turned the music off or it already failed.
    fn resume_music(&mut self) {
        let Some(m) = &self.music else { return };
        if self.music_failed.is_some() || crate::music::Choice::load().muted || m.playing() {
            return;
        }
        match m.play() {
            Ok(()) => self.info("music", "resumed after the game"),
            Err(why) => {
                self.warn("music", &why);
                self.music_failed = Some(plain_music_failure(&why));
            }
        }
    }

    /// Write an ERROR line.
    pub fn error(&self, step: &str, msg: &str) {
        if let Some(l) = &self.logger {
            l.error(step, msg);
        }
    }
}

/// The launcher's entry point: show Welcome, run the chosen screen, repeat until Quit.
pub fn run() {
    std::panic::set_hook(Box::new(|info| {
        let text = format!(
            "Revival hit an internal error and has to close.\n\n{info}\n\nPlease report it at \
             github.com/netstrider-canada/missionforce-cyberstorm-revival/issues and attach the newest file \
             from %LOCALAPPDATA%\\CyberStormRevival\\logs."
        );
        if let Some(l) = logging::default_dir().and_then(|d| Logger::open(&d).ok()) {
            l.error("panic", &info.to_string());
        }
        win::error_box(None, &text);
    }));
    if std::panic::catch_unwind(main_loop).is_err() {
        std::process::exit(1); // the hook has already told the user
    }
}

/// Whether another copy of Revival is already running for this user. Two copies could install
/// into, rebuild or remove the same folder at once, so a second copy says so and closes. The
/// named mutex lives as long as this process (its handle is never closed) and is released by
/// Windows when the process ends, however it ends.
fn another_copy_running() -> bool {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::core::w;
    use windows::Win32::Foundation::CloseHandle;
    // SAFETY: a plain named-mutex creation; the handle is deliberately kept for the process's life.
    let made = unsafe { CreateMutexW(None, false, w!("Local\\MissionForceCyberStormRevival")) };
    // SAFETY: reads this thread's last error, set by the call above.
    let other = made.is_ok() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if other {
        // The mutex is the other copy's: let go of our handle, so it disappears when that copy
        // ends (a copy started by an update waits for exactly that, design leg 12, D6).
        if let Ok(h) = made {
            // SAFETY: closing the handle just returned, exactly once.
            let _ = unsafe { CloseHandle(h) };
        }
    }
    other
}

/// For a copy started by an update: wait up to `wait` for the old copy to close, then hold the
/// single-copy mutex. False when the old copy is still open after that.
fn wait_for_single_copy(wait: std::time::Duration) -> bool {
    let start = std::time::Instant::now();
    loop {
        if !another_copy_running() {
            return true;
        }
        if start.elapsed() >= wait {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

/// The screen loop, after the process-wide setup.
fn main_loop() {
    init_common_controls();
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let updated_from = update_check::arg_after(&args, update_check::UPDATED_FROM);
    let single = if updated_from.is_some() {
        wait_for_single_copy(std::time::Duration::from_secs(10))
    } else {
        !another_copy_running()
    };
    if !single {
        win::info_box(None, "Revival is already open. Please use the window that is already running; it is on the taskbar.");
        return;
    }
    // SAFETY: initialising COM once for this (the UI) thread, as the shell folder picker and
    // ShellExecuteW require; a failure only means those dialogs may not open.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    let mut app = App::new();
    app.info("ui", &format!("Revival {} started", crate::install::LAUNCHER_VERSION));
    if let Some(old) = &updated_from {
        finish_update(&app, old);
    }
    match update_check::arg_after(&args, update_check::UPDATE_FROM) {
        Some(folder) => offer_folder(&app, folder),
        None => start_update_check(&app),
    }
    app.start_music();
    loop {
        match welcome::show(&app) {
            welcome::Action::Install => {
                if let Some(done) = install_screen::show(&app) {
                    app.refresh(Some(done.dest));
                    if done.shortcut_wanted {
                        make_shortcut(&app);
                    }
                    if let Some(on) = done.updates_wanted {
                        save_update_choice(&app, on);
                    }
                }
            }
            welcome::Action::Play => {
                // The music stops, its device closed, before the game starts (design leg 9, D7).
                if let Some(m) = app.music.as_ref().filter(|m| m.playing()) {
                    m.stop();
                    app.info("music", "stopped for the game");
                }
                let report = play::show(&mut app);
                app.refresh(None);
                if report {
                    report_screen::show(&app);
                }
                app.resume_music();
            }
            welcome::Action::Settings => {
                settings_screen::show(&app);
                app.refresh(None); // always re-read the file: it is the truth after a failed save
            }
            welcome::Action::Credits => credits_screen::show(&app),
            welcome::Action::Project => {
                if let Err(e) = crate::report::open_in_browser(crate::credits::PROJECT_URL) {
                    win::error_box(None, &format!("The project page could not be opened: {e}\n\n{}", crate::credits::PROJECT_URL));
                }
            }
            welcome::Action::Manual => {
                // The manual the player chose in Settings (design leg 22; Revival's window before
                // any install). Online: the CyberStorm Museum's web copy in the browser, and only
                // if no browser starts, the opener's offline routes. Otherwise the help opener,
                // which the game's Help menu runs too, is started at the contents page: the
                // installed game's, or before any install the bundled copy in Revival's data
                // folder (leg 20's addendum of 2026-12-09, as the maintainer revised it). The opener tries
                // Revival's window, the help viewer and the web copy in turn. When the opener
                // cannot be started, the web copy opens here.
                let choice = app.settings.as_ref().map_or(crate::settings::Manual::default(), |s| s.manual);
                let online_first = choice == crate::settings::Manual::Online;
                if online_first && crate::report::open_in_browser(crate::credits::MANUAL_URL).is_ok() {
                    app.info("ui", "Game manual: the online manual, as chosen in Settings");
                    continue;
                }
                let opener = match crate::install::installed_dir() {
                    Some(d) => Ok(d.join(crate::install::GAME).join("MANUAL")),
                    None => bundled_manual(),
                }
                .and_then(|dir| {
                    let exe = dir.join(crate::helpmap::OPENER_NAME);
                    std::process::Command::new(&exe)
                        .current_dir(&dir)
                        .spawn()
                        .map(|_| exe.clone())
                        .map_err(|e| format!("{} could not be started ({e})", exe.display()))
                });
                match opener {
                    Ok(exe) => app.info("ui", &format!("Game manual: the manual opener started at Contents ({})", exe.display())),
                    Err(why) if online_first => {
                        app.info("ui", &format!("Game manual: no browser started and {why}"));
                        win::error_box(None, &format!("The manual could not be opened.\n\n{}", crate::credits::MANUAL_URL));
                    }
                    Err(why) => {
                        app.info("ui", &format!("Game manual: the web copy, because {why}"));
                        if let Err(e) = crate::report::open_in_browser(crate::credits::MANUAL_URL) {
                            win::error_box(None, &format!("The manual could not be opened: {e}\n\n{}", crate::credits::MANUAL_URL));
                        }
                    }
                }
            }
            welcome::Action::Remove => {
                if remove_screen::show(&app) {
                    // Everything Revival made is gone, its log included: write nothing more.
                    return;
                }
            }
            welcome::Action::Restarting => {
                // The new version is in place and started (design leg 12, D6); it takes over.
                app.info("update", "the new version was started; this copy closes");
                return;
            }
            welcome::Action::Quit => break,
        }
    }
    app.info("ui", "Revival closed");
}

/// The bundled manual copy for the Game manual button before any install (design leg 22, leg
/// 20's addendum): `%LOCALAPPDATA%\CyberStormRevival\manual\`, every help file embedded in this
/// build (the opener and the WebView2 loader included), refreshed when a file there is missing or
/// differs, and the help file's pages unpacked into `pages\` the same way. Errors when the build
/// carries no offline help, `LOCALAPPDATA` is not set, or a file cannot be written.
fn bundled_manual() -> std::result::Result<std::path::PathBuf, String> {
    let files = crate::install::bundled_help().ok_or_else(|| "this build has no offline help".to_string())?;
    let data = std::env::var_os("LOCALAPPDATA").ok_or_else(|| "LOCALAPPDATA is not set".to_string())?;
    let dir = std::path::PathBuf::from(data).join("CyberStormRevival").join(crate::helpmap::BUNDLED_DIR);
    crate::helpmap::refresh_copy(&dir, &files)?;
    crate::helpmap::unpack_pages(&dir.join(crate::helpmap::CHM_NAME), &dir.join(crate::helpmap::PAGES_DIR))?;
    Ok(dir)
}

/// A copy started by an update: delete the old program left beside this one (design leg 12, D6).
fn finish_update(app: &App, old: &Path) {
    if update_check::delete_old(old, std::time::Duration::from_secs(10)) {
        app.info("update", &format!("updated to {}; the previous version's file was deleted", crate::install::LAUNCHER_VERSION));
    } else {
        app.warn("update", &format!("updated to {}, but {} could not be deleted yet (Uninstall takes it)", crate::install::LAUNCHER_VERSION, old.display()));
    }
}

/// The lane test's hook (design leg 12, D14): offer the release in `folder` as if GitHub had
/// found it. Every check of a real update still runs when the player presses Update.
fn offer_folder(app: &App, folder: PathBuf) {
    match update_check::folder_version(&folder) {
        Some(v) => {
            app.info("update", &format!("test hook: {} offers version {v}", folder.display()));
            app.update.lock().map(|mut u| u.offer = Some((v, Source::Folder(folder)))).ok();
        }
        None => app.warn("update", &format!("test hook: {} has no VERSION file with a version", folder.display())),
    }
}

/// The update check at start-up (design leg 12, section 5): nothing at all unless the player
/// turned it on; then at most once a day, on a worker, one request to GitHub. A newer version is
/// left in [`App::update`] and Welcome is told if it is open. Between checks, the newest version
/// the last check saw is offered again.
fn start_update_check(app: &App) {
    let mut choice = Choice::load();
    if !choice.check {
        return;
    }
    let current = Version::current();
    let now = update_check::now_unix();
    if !choice.due(now) {
        if let Some(v) = Version::parse(&choice.latest_seen).filter(|v| *v > current) {
            app.update.lock().map(|mut u| u.offer = Some((v, Source::GitHub(v)))).ok();
        }
        app.info("update", &format!("update check: not due (last: {})", choice.last_result));
        return;
    }
    let shared = app.update.clone();
    let logger = app.logger.clone();
    let started = win::spawn("update-check", move || {
        let found = crate::fetch::winhttp::WinHttp::open().and_then(|mut t| update_check::latest_version(&mut t));
        let (line, newer) = match &found {
            Ok(Latest::Release(v)) if *v > current => (format!("newer {v}"), Some(*v)),
            Ok(Latest::Release(v)) => (format!("up to date ({v} is the newest release)"), None),
            Ok(Latest::NoRelease) => ("no release yet".to_string(), None),
            Ok(Latest::Unexpected(why)) => (format!("skipped ({why})"), None),
            Err(f) => (format!("skipped ({})", update_check::reason(f)), None),
        };
        choice.last_check_unix = now;
        choice.last_result = line.clone();
        if let Ok(Latest::Release(v)) = &found {
            choice.latest_seen = v.to_string();
        }
        let saved = choice.save();
        if let Some(l) = &logger {
            l.info("update", &format!("update check: {line}"));
            if let Err(e) = saved {
                l.warn("update", &format!("{} could not be saved: {e}", update_check::FILE_NAME));
            }
        }
        if let Some(v) = newer {
            let target = shared.lock().ok().and_then(|mut u| {
                u.offer = Some((v, Source::GitHub(v)));
                u.welcome
            });
            if let Some(t) = target {
                win::post(t, WM_UPDATE_RESULT, ());
            }
        }
    });
    if !started {
        app.warn("update", "the update check could not start (no worker thread)");
    }
}

/// Welcome's words for why the music could not play: the no-device case in plain words, anything
/// else pointing at the log, which has the detail.
pub(crate) fn plain_music_failure(why: &str) -> String {
    if why.contains("waveOutOpen") {
        "no sound device was found".into()
    } else {
        "the music could not be started (details in the log)".into()
    }
}

/// Record the player's answer to "Automatically check for new versions of Revival" (design leg
/// 12, D10); a failure is a log line and a box, and the check simply stays as it was.
pub(crate) fn save_update_choice(app: &App, on: bool) {
    let mut c = Choice::load();
    if c.check == on {
        return;
    }
    c.check = on;
    match c.save() {
        Ok(()) => app.info("update", if on { "version check turned on by the player" } else { "version check turned off by the player" }),
        Err(e) => {
            app.error("update", &format!("the version check choice could not be saved: {e}"));
            win::warning_box(None, &format!("Your choice about checking for new versions could not be saved: {e}"));
        }
    }
}

/// Make the Desktop shortcut the player ticked on Install's Done page (design leg 8, section 7)
/// and record it so Remove can take it away. A shortcut of that name already there is left alone.
fn make_shortcut(app: &App) {
    let made = desktop_dir().and_then(|desk| {
        let exe = std::env::current_exe().map_err(|e| Error::io("finding Revival's own file", e))?;
        crate::shortcut::create(&desk, &exe)
    });
    match made {
        Ok(lnk) => {
            let recorded = crate::created::record_path()
                .ok_or_else(|| Error::Unsupported("LOCALAPPDATA is not set".into()))
                .and_then(|path| {
                    let mut c = crate::created::Created::load(&path)?;
                    c.set_shortcut(&lnk);
                    c.save(&path)
                });
            match recorded {
                Ok(()) => app.info("ui", &format!("made the desktop shortcut {}", lnk.display())),
                Err(e) => app.error("ui", &format!("made the desktop shortcut but could not record it for Remove: {e}")),
            }
        }
        Err(e) => {
            app.error("ui", &format!("the desktop shortcut was not made: {e}"));
            win::warning_box(None, &format!("The shortcut was not made: {e}"));
        }
    }
}

/// Register the common-control classes the templates use (progress bar, SysLink, and the tab
/// control of Settings, design leg 22).
fn init_common_controls() {
    let icc = INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_STANDARD_CLASSES | ICC_PROGRESS_CLASS | ICC_LINK_CLASS | ICC_TAB_CLASSES,
    };
    // SAFETY: icc is a fully initialised struct with its size set, read during the call only.
    let _ = unsafe { InitCommonControlsEx(&icc) };
}

/// The primary monitor's current mode in pixels (design D6.1). The launcher is per-monitor
/// DPI aware, so these are real pixels, not scaled ones.
pub(crate) fn screen_size() -> (u32, u32) {
    let mut mode = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
    // SAFETY: a NULL device name means the primary display; mode is writable with dmSize set.
    let ok = unsafe { EnumDisplaySettingsW(PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut mode) }.as_bool();
    if ok && mode.dmPelsWidth > 0 && mode.dmPelsHeight > 0 {
        return (mode.dmPelsWidth, mode.dmPelsHeight);
    }
    // SAFETY: plain metric queries.
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    (w.max(0) as u32, h.max(0) as u32)
}

/// A shell known folder (follows OneDrive and other redirections); `name` is for the message.
fn known_folder(id: &windows::core::GUID, name: &str) -> Result<PathBuf> {
    // SAFETY: id is a static GUID; on success the returned string is ours to free with
    // CoTaskMemFree, done below after copying it.
    let p = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }
        .map_err(|e| Error::Unsupported(format!("the {name} folder could not be found ({e})")))?;
    // SAFETY: p is a valid NUL-terminated string returned by the shell.
    let s = unsafe { p.to_string() }.unwrap_or_default();
    // SAFETY: freeing the shell's allocation exactly once.
    unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
    if s.is_empty() {
        return Err(Error::Unsupported(format!("the {name} folder could not be found")));
    }
    Ok(PathBuf::from(s))
}

/// The user's Desktop folder.
pub(crate) fn desktop_dir() -> Result<PathBuf> {
    known_folder(&FOLDERID_Desktop, "Desktop")
}

/// The user's Documents folder.
pub(crate) fn documents_dir() -> Result<PathBuf> {
    known_folder(&FOLDERID_Documents, "Documents")
}

/// Folders Remove must never remove or treat as Revival's (design leg 6, D6.5): the user's
/// profile, Desktop and Documents, the local and roaming app-data folders, Windows, the
/// Program Files folders and ProgramData.
pub(crate) fn protected_folders() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = ["USERPROFILE", "LOCALAPPDATA", "APPDATA", "SystemRoot", "windir", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData", "PUBLIC"]
        .iter()
        .filter_map(|k| std::env::var_os(k))
        .map(PathBuf::from)
        .collect();
    v.extend(desktop_dir().ok());
    v.extend(documents_dir().ok());
    v
}

/// An exit code as the user sees it, with the hex form Windows crash codes are known by.
pub(crate) fn exit_code_text(code: i32) -> String {
    if code < 0 || code > 0xFFFF {
        format!("{code} (0x{:08X})", code as u32)
    } else {
        code.to_string()
    }
}
