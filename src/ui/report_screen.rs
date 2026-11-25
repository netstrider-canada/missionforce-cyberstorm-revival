//! Screen 5, Report a problem (IDD_REPORT, design D9): builds the report zip on the Desktop
//! with `report::build`, then opens its folder and the pre-filled GitHub issue. GitHub cannot
//! take an attachment through a link, so dragging the zip into the issue is the one manual
//! step, and the screen says so.

use super::ids::*;
use super::win::{self, Screen};
use super::App;
use crate::report;
use crate::settings::Settings;
use std::path::PathBuf;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::PCWSTR;

/// What the report holds (design D9.1 and the redaction rule in D8).
const INFO: &str = "This makes a file on your Desktop that helps us find out what went wrong. It holds \
the launcher's logs and settings, a check of whether CyberStorm's files are \
unchanged, and your Windows version and screen size.";

/// The manual step.
const STEP: &str = "Open a bug report starts a new bug report on the Revival project page and shows the file. Drag the file \
into the bug report before you send it.";

struct ReportScreen {
    settings: Option<Settings>,
    exit: Option<i32>,
    zip: Option<PathBuf>,
    summary: String,
    logger: Option<crate::logging::Logger>,
    /// The launcher's log folder, read into the report.
    logs_dir: Option<PathBuf>,
}

impl ReportScreen {
    /// The issue title, `<edition>, <Windows> build <n>, <what went wrong>` (D9.2), from
    /// `report::title`. Without an install the edition reads "edition unknown".
    fn title(&self) -> String {
        let fallback = Settings::default();
        let s = self.settings.as_ref().unwrap_or(&fallback);
        let problem = match (self.settings.is_some(), self.exit) {
            (false, _) => "before installing".to_string(),
            (true, Some(c)) if c != 0 => format!("exit code {}", super::exit_code_text(c)),
            _ => String::new(),
        };
        report::title(s, &report::SystemInfo::collect(), &problem)
    }

    fn create(&mut self, h: HWND) {
        let Some(s) = &self.settings else { return };
        let desktop = match super::desktop_dir() {
            Ok(d) => d,
            Err(e) => {
                win::error_box(Some(h), &e.to_string());
                return;
            }
        };
        win::set_text(h, IDC_REPORT_PATH, "Creating the report...");
        let logs = self.logs_dir.clone().unwrap_or_else(|| desktop.clone());
        match report::build(s, &logs, &desktop) {
            Ok(p) => {
                win::set_text(h, IDC_REPORT_PATH, &format!("Saved: {}", p.zip.display()));
                if let Some(l) = &self.logger {
                    l.info("ui/report", &format!("report created: {}", p.zip.display()));
                }
                // Note the zip and its fingerprint, so Remove can take it away later, but only
                // while it is still the file Revival wrote (design leg 6, D6.2).
                let noted = crate::created::record_path()
                    .ok_or_else(|| crate::error::Error::Unsupported("LOCALAPPDATA is not set".into()))
                    .and_then(|path| {
                        let bytes = std::fs::read(&p.zip).map_err(|e| crate::error::Error::io(format!("reading {}", p.zip.display()), e))?;
                        let mut c = crate::created::Created::load(&path)?;
                        c.add_report(&p.zip, &crate::editions::sha256_hex(&bytes));
                        c.save(&path)
                    });
                if let (Err(e), Some(l)) = (noted, &self.logger) {
                    l.warn("ui/report", &format!("the report could not be recorded for Remove: {e}"));
                }
                self.zip = Some(p.zip);
                self.summary = p.summary;
                win::enable(h, IDC_REPORT_OPEN_FOLDER, true);
                win::enable(h, IDC_REPORT_OPEN_ISSUE, true);
                win::set_default(h, IDC_REPORT_OPEN_ISSUE);
                win::focus(h, IDC_REPORT_OPEN_ISSUE);
            }
            Err(e) => {
                win::set_text(h, IDC_REPORT_PATH, "");
                win::error_box(Some(h), &format!("The report could not be created:\n\n{e}"));
            }
        }
    }

    /// Open Explorer on the zip's folder with the zip selected, ready to drag.
    fn open_folder(&self, h: HWND) {
        let Some(zip) = &self.zip else { return };
        let args = win::wide(&format!("/select,\"{}\"", zip.display()));
        let (op, exe) = (win::wide("open"), win::wide("explorer.exe"));
        // SAFETY: every string is NUL-terminated and outlives the call; ShellExecuteW starts
        // Explorer and returns at once.
        let r = unsafe { ShellExecuteW(Some(h), PCWSTR(op.as_ptr()), PCWSTR(exe.as_ptr()), PCWSTR(args.as_ptr()), PCWSTR::null(), SW_SHOWNORMAL) };
        if r.0 as isize <= 32 {
            // Explorer would not start with /select: open the folder itself instead.
            let dir = win::wide(&zip.parent().map(|p| p.display().to_string()).unwrap_or_default());
            // SAFETY: as above, opening a folder path.
            let r2 = unsafe { ShellExecuteW(Some(h), PCWSTR(op.as_ptr()), PCWSTR(dir.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
            if r2.0 as isize <= 32 {
                win::error_box(Some(h), &format!("The folder could not be opened. The report is at:\n{}", zip.display()));
            }
        }
    }

    fn open_issue(&self, h: HWND) {
        // The zip has to be dragged into the issue by hand, so put it in front of the player.
        self.open_folder(h);
        let body = if self.summary.is_empty() {
            "Revival could not make a report because nothing is installed yet. What happened:".to_string()
        } else {
            self.summary.clone()
        };
        let url = report::issue_url(&self.title(), &body);
        if let Err(e) = report::open_in_browser(&url) {
            win::error_box(Some(h), &format!("The browser could not be opened:\n\n{e}"));
        }
    }
}

impl Screen for ReportScreen {
    fn init(&mut self, h: HWND) {
        win::set_text(h, IDC_REPORT_INFO, INFO);
        win::set_text(h, IDC_REPORT_STEP, STEP);
        if self.settings.is_none() {
            win::enable(h, IDC_REPORT_CREATE, false);
            win::enable(h, IDC_REPORT_OPEN_ISSUE, true);
            win::set_text(
                h,
                IDC_REPORT_PATH,
                "Nothing is installed yet, so there is no report to make. You can still open an issue and describe what happened.",
            );
            win::set_default(h, IDC_REPORT_OPEN_ISSUE);
        }
    }

    fn command(&mut self, h: HWND, id: u16, _code: u16) {
        match id {
            IDC_REPORT_CREATE => self.create(h),
            IDC_REPORT_OPEN_FOLDER => self.open_folder(h),
            IDC_REPORT_OPEN_ISSUE => self.open_issue(h),
            IDC_REPORT_CLOSE | win::ID_CANCEL => win::end(h, 0),
            _ => {}
        }
    }
}

/// Show Report a problem.
pub fn show(app: &App) {
    let s = ReportScreen {
        settings: app.settings.clone(),
        exit: app.last_exit.or_else(|| app.settings.as_ref().and_then(|s| s.last_run.as_ref()).map(|r| r.exit_code)),
        zip: None,
        summary: String::new(),
        logger: app.logger.clone(),
        logs_dir: app.logger.as_ref().map(|l| l.dir().to_path_buf()).or_else(crate::logging::default_dir),
    };
    win::show(IDD_REPORT, s);
}
