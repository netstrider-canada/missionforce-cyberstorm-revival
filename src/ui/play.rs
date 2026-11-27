//! Screen 4, Play (IDD_PLAY): runs `install::launch` on a worker thread. Once the game's process
//! exists the window hides (no taskbar button) so it does not sit beside a windowed game; when
//! the game exits it is shown again where it was, in front. A normal exit returns straight to
//! Welcome (the details go to the log only); a non-zero exit or a failed start says so in plain
//! words and offers Report a problem. A failed start never hides the window. Close stays
//! disabled while the game runs.

use super::ids::*;
use super::win::{self, Screen, Target};
use super::{App, WM_GAME_STARTED, WM_WORK_DONE};
use crate::error::Result;
use crate::install::{self, RunOutcome};
use crate::logging;
use std::time::Instant;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};

/// The once-a-second clock.
const TIMER_CLOCK: usize = 1;

struct PlayScreen {
    settings: crate::settings::Settings,
    start: Instant,
    running: bool,
    /// Exit code once the game ended.
    exit: Option<i32>,
    /// The user pressed Report a problem.
    report: bool,
    /// One line for the log.
    log_line: String,
    /// Unix time the game was started, for the last-run record.
    started_at: u64,
    /// The run to record in launcher.toml.
    outcome: Option<RunOutcome>,
    /// The window is hidden while the game runs.
    hidden: bool,
}

impl Screen for PlayScreen {
    fn init(&mut self, h: HWND) {
        let copy = self.settings.clone();
        let target = Target::new(h);
        let started = win::spawn("game", move || {
            let r: Result<RunOutcome> = install::launch(&copy, || {
                win::post(target, WM_GAME_STARTED, ());
            });
            win::post(target, WM_WORK_DONE, r);
        });
        if !started {
            win::set_text(h, IDC_PLAY_STATE, "The game could not be started (no worker thread).");
            win::enable(h, IDC_PLAY_QUIT, true);
            return;
        }
        self.running = true;
        self.start = Instant::now();
        self.started_at = logging::now_secs();
        win::set_timer(h, TIMER_CLOCK, 1000);
        self.timer(h, TIMER_CLOCK);
    }

    fn timer(&mut self, h: HWND, id: usize) {
        if id == TIMER_CLOCK && self.running {
            let t = win::clock(self.start.elapsed().as_secs());
            win::set_text(h, IDC_PLAY_STATE, &format!("Running... {t}\n\nRevival waits here until the game closes."));
        }
    }

    fn command(&mut self, h: HWND, id: u16, _code: u16) {
        if self.running {
            return; // Close is disabled and Esc is ignored while the game runs
        }
        match id {
            IDC_PLAY_REPORT => {
                self.report = true;
                win::end(h, 1);
            }
            IDC_PLAY_QUIT | win::ID_CANCEL => win::end(h, 0),
            _ => {}
        }
    }

    fn app_message(&mut self, h: HWND, msg: u32, _wp: WPARAM, lp: LPARAM) {
        if msg == WM_GAME_STARTED {
            // SAFETY: WM_GAME_STARTED is posted once by the game worker with a () payload.
            let () = unsafe { win::take(lp) };
            if self.running {
                self.hidden = true;
                win::show_dialog(h, false);
            }
            return;
        }
        if msg != WM_WORK_DONE {
            return;
        }
        // SAFETY: WM_WORK_DONE on this screen is posted once by the game worker with a
        // Result<RunOutcome> payload.
        let r: Result<RunOutcome> = unsafe { win::take(lp) };
        self.running = false;
        win::kill_timer(h, TIMER_CLOCK);
        if self.hidden {
            // Back where it was and in front, before Welcome or the error text takes over.
            self.hidden = false;
            win::show_dialog(h, true);
        }
        let text = match r {
            Ok(o) => {
                self.exit = Some(o.exit_code);
                self.outcome = Some(o);
                let mut line =
                    format!("The game closed after {} with exit code {}.", win::clock(o.seconds), super::exit_code_text(o.exit_code));
                if let Some((cw, ch)) = o.client_size {
                    line.push_str(&format!(" Game window: {cw} x {ch}."));
                }
                self.log_line = line;
                if o.exit_code == 0 {
                    // A normal exit needs no word from Revival: straight back to Welcome.
                    win::end(h, 0);
                    return;
                }
                format!(
                    "The game stopped unexpectedly after {} (error code {}).\n\nReport a problem collects what is needed to look into it.",
                    win::clock(o.seconds),
                    super::exit_code_text(o.exit_code)
                )
            }
            Err(e) => {
                self.log_line = format!("the game could not be started: {e}");
                format!("The game could not be started:\n{e}")
            }
        };
        win::set_text(h, IDC_PLAY_STATE, &text);
        win::visible(h, IDC_PLAY_REPORT, true);
        win::enable(h, IDC_PLAY_QUIT, true);
        win::set_default(h, IDC_PLAY_REPORT);
        win::focus(h, IDC_PLAY_REPORT);
    }
}

/// Show Play for the loaded install; returns true when the user asked to report a problem.
pub fn show(app: &mut App) -> bool {
    let Some(settings) = app.settings.clone() else { return false };
    app.info("ui/play", "game started");
    let s = PlayScreen {
        settings,
        start: Instant::now(),
        running: false,
        exit: None,
        report: false,
        log_line: String::new(),
        started_at: 0,
        outcome: None,
        hidden: false,
    };
    let (_, s) = win::show(IDD_PLAY, s);
    if let (Some(o), Some(current)) = (&s.outcome, app.settings.as_mut()) {
        current.last_run = Some(o.to_last_run(&logging::iso_utc(s.started_at)));
        if let Err(e) = current.save() {
            app.error("ui/play", &format!("the last run could not be recorded: {e}"));
        }
    }
    if s.exit.is_some() {
        app.last_exit = s.exit;
    }
    if !s.log_line.is_empty() {
        if s.exit == Some(0) {
            app.info("ui/play", &s.log_line);
        } else {
            app.error("ui/play", &s.log_line);
        }
    }
    s.report
}
