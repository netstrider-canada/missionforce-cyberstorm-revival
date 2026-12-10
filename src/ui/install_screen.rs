//! Screen 2, Install (IDD_INSTALL), as a few short pages in one window (design leg 8):
//!
//! 1. *Where is your game?*: the GOG copy and CD drives found, or a folder the player picks.
//! 2. *Where should it go?*: the folder, checked as the player types.
//! 3. *Add Sierra's official 1.1 update?*: only for the original English v1.00 (on by default).
//! 4. *Installing...*: `install::run` on a worker thread, with its progress on the bar.
//! 5. *CyberStorm was installed and patched*: the Desktop-shortcut tick box, then Finish.
//!
//! Every page is a set of controls in the one template, shown or hidden, so the worker always
//! posts to the same window. Back keeps every answer. Every way out (Finish, Cancel, Esc, the
//! close box, a failed install) ends the dialog and the screen loop shows Welcome again. While
//! the install runs, Cancel, Esc and the close box set the plan's cancel flag, which
//! `install::run` checks between files; the dialog ends once the worker has stopped.
//!
//! A message the install sends while it carries on (Sierra's update could not be had) is shown
//! in a box over the running install; the install's end waits until that box is closed.

use super::ids::*;
use super::win::{self, Screen, Target};
use super::{App, WM_WORK_DONE, WM_WORK_PROGRESS};
use crate::cdrom;
use crate::editions::Edition;
use crate::error::{Error, Result};
use crate::install::{self, Plan, Progress, Source, SourceKind, UpdateResult};
use crate::install_flow::{self, From};
use crate::settings::{Music, Settings};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::HFONT;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::Shell::{BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW, SHBrowseForFolderW, SHGetPathFromIDListW};
use windows::core::PCWSTR;

/// The page headings' colour (dark blue) and the colour of a folder that cannot work (dark red),
/// as `COLORREF`s (`0x00BBGGRR`).
const HEADING_COLOUR: u32 = 0x0099_3300; // RGB(0, 51, 153)
const PROBLEM_COLOUR: u32 = 0x0020_00B0; // RGB(176, 0, 32)

/// Longest path shown in a source row, in characters (the full path is in the log).
const ROW_PATH_MAX: usize = 56;
/// Longest path shown in the update note.
const NOTE_PATH_MAX: usize = 60;

/// The four source rows, in order.
const ROWS: [u16; 4] = [IDC_INSTALL_ROW1, IDC_INSTALL_ROW2, IDC_INSTALL_ROW3, IDC_INSTALL_ROW4];
/// The page buttons, shown per page.
const BUTTONS: [u16; 5] = [IDC_INSTALL_BACK, IDC_INSTALL_NEXT, IDC_INSTALL_GO, IDC_INSTALL_FINISH, IDC_INSTALL_CANCEL];
/// Each page's own controls, in page order (the heading and the buttons are shared).
const PAGES: [&[u16]; 5] = [
    &[IDC_INSTALL_ROW1, IDC_INSTALL_ROW2, IDC_INSTALL_ROW3, IDC_INSTALL_ROW4, IDC_INSTALL_NONE, IDC_INSTALL_HINT, IDC_INSTALL_LOOK, IDC_INSTALL_PICK],
    &[IDC_INSTALL_DEST, IDC_INSTALL_CHANGE, IDC_INSTALL_DEST_NOTE],
    &[IDC_INSTALL_UPD_NO, IDC_INSTALL_UPD_YES, IDC_INSTALL_UPD_NOTE, IDC_INSTALL_UPD_FILE],
    &[IDC_INSTALL_PROGRESS, IDC_INSTALL_STATUS],
    &[IDC_INSTALL_SHORTCUT, IDC_INSTALL_UPDATES, IDC_INSTALL_UPDATES_NOTE, IDC_INSTALL_DONE_NOTE],
];

/// The edit box's text-changed notification code.
const EN_CHANGE: u16 = 0x0300;

// The words of the pages (design leg 8, section 11).
const HEAD_WHERE: &str = "Where is your game?";
const HEAD_DEST: &str = "Where should it go?";
const HEAD_UPDATE: &str = "Add Sierra's official 1.1 update?";
const HEAD_INSTALLING: &str = "Installing...";
const HEAD_DONE: &str = "CyberStorm was installed and patched";
const HINT_WHERE: &str = "Not listed? Install it from GOG, or put the CD in, then press Look again. Have the game in a folder? Press Pick a folder.";
const NONE_WHERE: &str = "No game found.\n\nIf you own it on GOG, install it from GOG first (GOG Galaxy or GOG's installer), then press Look again.\n\nHave the CD? Put it in a drive, then press Look again.";
const PICK: &str = "&Pick a folder...";
const PICK_NONE: &str = "&Pick the folder myself...";
const HINT_DEST: &str = "Most people can leave this as it is.";
const HINT_DEST_EXISTING: &str = "CyberStorm is already installed here. Installing again here replaces the game files and keeps your settings and saved games.";
const NOTE_UPDATE_DOWNLOAD: &str = "The launcher downloads it for you (1.5 MB) from the Internet Archive and checks it.";
const PICK_SOURCE_TITLE: &str = "Pick the folder holding the copy of the CyberStorm disc (the one with the CSTORM folder in it), or the folder GOG installed the game in.";
const PICK_DEST_TITLE: &str = "Pick where to install CyberStorm. The path must have no spaces.";

/// A source found by Look again.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Pick {
    /// The GOG copy GOG's installer recorded.
    Gog(PathBuf),
    /// A CD drive holding the disc.
    Drive(char),
}

/// A visible source row: a found source, or the last row ("Somewhere else").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Found(usize),
    Else,
}

/// The pages, in order (the index into [`PAGES`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Where,
    Dest,
    Update,
    Installing,
    Done,
}

/// What the worker reports at the end of a successful install.
struct Done {
    /// Music is on but no track could be read.
    no_music: bool,
    /// What became of Sierra's update.
    update: UpdateResult,
}

/// What a finished Install hands back to the screen loop.
pub struct Installed {
    /// Where the game was installed.
    pub dest: PathBuf,
    /// The player left the Desktop-shortcut box ticked.
    pub shortcut_wanted: bool,
    /// The "Check for new versions" box as the player left it when they pressed Finish
    /// (design leg 12, D10); `None` when the page was left another way.
    pub updates_wanted: Option<bool>,
}

struct InstallScreen {
    page: Page,
    /// Sources found by Look again: the GOG copy first, then CD drives (at most three).
    found: Vec<Pick>,
    /// The folder picked with Pick a folder, and what it holds.
    else_folder: Option<(PathBuf, SourceKind)>,
    /// The visible rows, in order.
    rows: Vec<Row>,
    /// The chosen row; `None` only when nothing was found.
    selected: Option<Row>,
    /// The selected source's edition, found by Next on the first page.
    edition: Option<Edition>,
    /// The folder box's text.
    dest: String,
    /// The folder box was filled once (the player's text is kept after that).
    dest_set: bool,
    /// Why the folder cannot work, shown in red.
    dest_problem: Option<String>,
    /// About how much room the install takes ([`install::space_needed`]), worked out on entering
    /// the folder page; `None` when the source's size could not be read.
    need: Option<u64>,
    /// The update question's answer, filled on the first visit to its page.
    update: Option<bool>,
    /// The player's own CSTORM11.EXE, checked when picked.
    update_file: Option<PathBuf>,
    /// `None`: no shortcut tick box; `Some(ticked)`: shown, ticked or not.
    offer_shortcut: Option<bool>,
    /// The worker is running.
    running: bool,
    /// The running install's cancel flag.
    cancel: Arc<AtomicBool>,
    /// Where the game is read from, for the words of step 2.
    from: From,
    /// A warning box is open over the running install.
    warning_open: bool,
    /// The install's result, held while a warning box is open.
    pending_done: Option<Result<Done>>,
    /// The destination of the running install.
    installing_to: PathBuf,
    /// For the log lines.
    logger: Option<crate::logging::Logger>,
    /// The heading font, freed after the dialog closed.
    font: Option<HFONT>,
    /// Set by Finish.
    result: Option<Installed>,
}

/// The free bytes the player may use on the drive that would hold `dest`, read at its nearest
/// existing folder (the install folder itself usually does not exist yet); `None` when unknown.
fn free_space(dest: &Path) -> Option<u64> {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let dir = dest.ancestors().find(|p| p.is_dir())?;
    let w = win::wide(&dir.to_string_lossy());
    let mut free = 0u64;
    // SAFETY: w is a NUL-terminated UTF-16 path that outlives the call; free is a valid u64.
    unsafe { GetDiskFreeSpaceExW(windows::core::PCWSTR(w.as_ptr()), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

/// The common file picker for the player's own CSTORM11.EXE; `None` when cancelled.
fn pick_update_file(owner: HWND) -> Option<PathBuf> {
    use windows::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_PATHMUSTEXIST, OPENFILENAMEW};
    let filter = win::wide("CSTORM11.EXE\0CSTORM11.EXE\0All files\0*.*\0");
    let title = win::wide("Pick your copy of Sierra's CSTORM11.EXE");
    let mut buf = [0u16; 1024];
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: windows::core::PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY,
        ..Default::default()
    };
    // SAFETY: ofn is fully initialised; filter, title and buf outlive the modal call.
    if !unsafe { GetOpenFileNameW(&mut ofn) }.as_bool() {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..len])))
}

/// The suggested destination: the existing install's folder, so installing again repairs or
/// changes that install rather than making a second one; else `%LOCALAPPDATA%\CyberStorm`, or
/// `C:\Games\CyberStorm` when that path is refused (a user name with a space in it; design D3.2).
fn default_dest() -> PathBuf {
    if let Some(d) = install::installed_dir().filter(|d| is_install(d)) {
        return d;
    }
    install::default_destination()
        .filter(|p| install::check_destination(p).is_ok())
        .unwrap_or_else(|| PathBuf::from(install::SUGGESTED_DESTINATION))
}

/// Whether `dir` already is a Revival install.
fn is_install(dir: &Path) -> bool {
    dir.join(install::PRISTINE).join(install::MANIFEST).is_file()
}

/// The shell's folder picker; `None` when the user cancels.
fn pick_folder(owner: HWND, title: &str) -> Option<PathBuf> {
    let t = win::wide(title);
    let info = BROWSEINFOW {
        hwndOwner: owner,
        lpszTitle: PCWSTR(t.as_ptr()),
        ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
        ..Default::default()
    };
    // SAFETY: info is fully initialised and t outlives the modal call; COM was initialised
    // on this thread in ui::main_loop.
    let pidl = unsafe { SHBrowseForFolderW(&info) };
    if pidl.is_null() {
        return None;
    }
    let mut buf = [0u16; 260];
    // SAFETY: pidl came from SHBrowseForFolderW; buf is the MAX_PATH buffer the call requires.
    let ok = unsafe { SHGetPathFromIDListW(pidl, &mut buf) }.as_bool();
    // SAFETY: the shell allocated pidl with the COM allocator; freed exactly once.
    unsafe { CoTaskMemFree(Some(pidl as *const _)) };
    if !ok {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..len])))
}

impl InstallScreen {
    fn log(&self, msg: &str) {
        if let Some(l) = &self.logger {
            l.info("ui/install", msg);
        }
    }

    // ----- pages ---------------------------------------------------------------------------

    /// Show `page`: hide every other page's controls and every button, set the heading, then
    /// let the page show and fill its own controls and buttons.
    fn show_page(&mut self, h: HWND, page: Page) {
        self.page = page;
        for (i, ids) in PAGES.iter().enumerate() {
            if i != page as usize {
                for &id in *ids {
                    win::visible(h, id, false);
                }
            }
        }
        for id in BUTTONS {
            win::visible(h, id, false);
        }
        let head = match page {
            Page::Where => HEAD_WHERE,
            Page::Dest => HEAD_DEST,
            Page::Update => HEAD_UPDATE,
            Page::Installing => HEAD_INSTALLING,
            Page::Done => HEAD_DONE,
        };
        win::set_text(h, IDC_INSTALL_HEAD, head);
        win::repaint(h, IDC_INSTALL_HEAD);
        match page {
            Page::Where => self.render_where(h),
            Page::Dest => self.enter_dest(h),
            Page::Update => self.enter_update(h),
            Page::Installing => self.enter_installing(h),
            Page::Done => self.enter_done(h),
        }
    }

    /// Show and enable the page's buttons, with `default` the one Enter presses (0: none).
    fn buttons(&self, h: HWND, shown: &[u16], default: u16) {
        for &id in shown {
            win::visible(h, id, true);
            win::enable(h, id, true);
        }
        win::set_default(h, default);
    }

    // ----- page 1: Where is your game? -------------------------------------------------------

    /// Find the GOG copy and the CD drives again, keeping a picked folder and, when it is still
    /// listed, the row the player had chosen.
    fn look_again(&mut self, h: HWND) {
        let had = self.selected.and_then(|r| match r {
            Row::Found(i) => self.found.get(i).cloned(),
            Row::Else => None,
        });
        let had_else = self.selected == Some(Row::Else);
        self.found.clear();
        if let Some(g) = install::gog_installed_folder() {
            self.found.push(Pick::Gog(g));
        }
        let discs = cdrom::find_discs();
        if discs.len() > 2 {
            self.log(&format!("{} drives with the disc found, listing the first two", discs.len()));
        }
        self.found.extend(discs.into_iter().take(2).map(|d| Pick::Drive(d.letter)));
        self.log(&format!("sources found: {:?}", self.found));
        self.selected = if had_else && self.else_folder.is_some() {
            Some(Row::Else)
        } else if let Some(i) = had.and_then(|p| self.found.iter().position(|f| *f == p)) {
            Some(Row::Found(i))
        } else if !self.found.is_empty() {
            Some(Row::Found(0))
        } else if self.else_folder.is_some() {
            Some(Row::Else)
        } else {
            None
        };
        self.edition = None;
        if self.page == Page::Where {
            self.render_where(h);
        }
    }

    /// The words of a row (with any `&` in a path shown as it is).
    fn row_label(&self, row: Row) -> String {
        let short = |p: &Path| install_flow::shorten_middle(&p.display().to_string(), ROW_PATH_MAX);
        let text = match row {
            Row::Found(i) => match &self.found[i] {
                Pick::Gog(p) => format!("GOG copy in {}", short(p)),
                Pick::Drive(c) => format!("CyberStorm CD in drive {c}:"),
            },
            Row::Else => match &self.else_folder {
                None => "Somewhere else".to_string(),
                Some((p, SourceKind::Disc)) => format!("Somewhere else: {} (a copy of the CD)", short(p)),
                Some((p, SourceKind::GogFolder)) => format!("Somewhere else: {} (GOG copy)", short(p)),
            },
        };
        install_flow::literal_amp(&text)
    }

    /// Fill page 1 from the state: the rows and the hint, or the nothing-found text.
    fn render_where(&mut self, h: HWND) {
        let nothing = self.found.is_empty() && self.else_folder.is_none();
        self.rows = (0..self.found.len()).map(Row::Found).chain(Some(Row::Else)).collect();
        for (k, &id) in ROWS.iter().enumerate() {
            let row = self.rows.get(k).copied();
            win::visible(h, id, !nothing && row.is_some());
            if let Some(r) = row {
                win::set_text(h, id, &self.row_label(r));
                win::set_check(h, id, self.selected == Some(r));
            }
        }
        win::set_text(h, IDC_INSTALL_NONE, NONE_WHERE);
        win::visible(h, IDC_INSTALL_NONE, nothing);
        win::set_text(h, IDC_INSTALL_HINT, HINT_WHERE);
        win::visible(h, IDC_INSTALL_HINT, !nothing);
        win::set_text(h, IDC_INSTALL_PICK, if nothing { PICK_NONE } else { PICK });
        win::visible(h, IDC_INSTALL_LOOK, true);
        win::visible(h, IDC_INSTALL_PICK, true);
        self.buttons(h, &[IDC_INSTALL_BACK, IDC_INSTALL_NEXT, IDC_INSTALL_CANCEL], IDC_INSTALL_NEXT);
        win::enable(h, IDC_INSTALL_BACK, false);
        let ready = self.source().is_some();
        win::enable(h, IDC_INSTALL_NEXT, ready);
        if !ready {
            win::set_default(h, 0);
        }
        if nothing {
            win::focus(h, IDC_INSTALL_LOOK);
        } else if let Some(k) = self.selected.and_then(|r| self.rows.iter().position(|x| *x == r)) {
            win::focus(h, ROWS[k]);
        }
    }

    /// The selected source: where it is, what it holds, and the words of its copy step.
    fn source(&self) -> Option<(Source, SourceKind, From)> {
        match self.selected? {
            Row::Found(i) => match self.found.get(i)? {
                Pick::Gog(p) => Some((Source::Folder(p.clone()), SourceKind::GogFolder, From::Gog)),
                Pick::Drive(c) => Some((Source::Drive(*c), SourceKind::Disc, From::Cd)),
            },
            Row::Else => {
                let (p, kind) = self.else_folder.as_ref()?;
                let from = if *kind == SourceKind::GogFolder { From::Gog } else { From::CdCopy };
                Some((Source::Folder(p.clone()), *kind, from))
            }
        }
    }

    /// Row `k` was chosen (clicked, or reached with the arrow keys).
    fn choose_row(&mut self, h: HWND, k: usize) {
        let Some(&r) = self.rows.get(k) else { return };
        if self.selected != Some(r) {
            self.edition = None;
        }
        self.selected = Some(r);
        let ready = self.source().is_some();
        win::enable(h, IDC_INSTALL_NEXT, ready);
        win::set_default(h, if ready { IDC_INSTALL_NEXT } else { 0 });
    }

    /// Pick a folder: check it holds the game, then make it the last row and choose it.
    fn pick_source_folder(&mut self, h: HWND) {
        let Some(dir) = pick_folder(h, PICK_SOURCE_TITLE) else { return };
        match install::check_source(&dir) {
            Ok(kind) => {
                self.log(&format!("picked the folder {} ({kind:?})", dir.display()));
                self.else_folder = Some((dir, kind));
                self.selected = Some(Row::Else);
                self.edition = None;
                self.render_where(h);
            }
            Err(e) => win::warning_box(
                Some(h),
                &format!("{} does not look like a copy of the CyberStorm disc or the game as GOG installed it:\n\n{e}", dir.display()),
            ),
        }
    }

    /// Next on page 1: identify the source here, so one that can never install is refused on
    /// the page that asked rather than pages later.
    fn next_from_where(&mut self, h: HWND) {
        let Some((source, kind, _)) = self.source() else { return };
        match install::identify_source(&source, kind) {
            Ok(e) => {
                self.log(&format!("source {} holds {}", source.root().display(), e.id));
                self.edition = Some(e);
                if !self.dest_set {
                    self.dest = default_dest().to_string_lossy().into_owned();
                    self.dest_set = true;
                }
                self.show_page(h, Page::Dest);
            }
            Err(e) => {
                self.log(&format!("source {} refused: {e}", source.root().display()));
                if let Some((exe, dll)) = install::source_fingerprints(&source, kind) {
                    self.log(&format!("its files: CSTORM.exe sha256 {exe}, CWARSDLL.DLL sha256 {dll}"));
                }
                win::error_box(Some(h), &e.to_string());
            }
        }
    }

    /// Whether the chosen source gets the update page.
    fn needs_update_page(&self) -> bool {
        self.edition.as_ref().is_some_and(|e| install_flow::needs_update_page(&e.id))
    }

    /// The button that moves on from page 2: Next to the update page, or Install.
    fn dest_button(&self) -> u16 {
        if self.needs_update_page() { IDC_INSTALL_NEXT } else { IDC_INSTALL_GO }
    }

    // ----- page 2: Where should it go? -------------------------------------------------------

    fn enter_dest(&mut self, h: HWND) {
        self.need = self.source().and_then(|(s, _, _)| install::space_needed(&s).ok());
        let go = self.dest_button();
        self.buttons(h, &[IDC_INSTALL_BACK, go, IDC_INSTALL_CANCEL], go);
        for &id in PAGES[Page::Dest as usize] {
            win::visible(h, id, true);
        }
        win::set_text(h, IDC_INSTALL_DEST, &self.dest.clone());
        self.check_dest(h);
        win::focus(h, IDC_INSTALL_DEST);
        win::select_all(h, IDC_INSTALL_DEST);
    }

    /// Check the folder in the box; show why it cannot work in red (and disable the page's
    /// button), or the plain hint. True when the folder can be used.
    fn check_dest(&mut self, h: HWND) -> bool {
        self.dest = win::text(h, IDC_INSTALL_DEST).trim().to_string();
        let dest = PathBuf::from(&self.dest);
        let root = self.source().and_then(|(s, _, _)| match s {
            Source::Folder(p) => Some(p),
            Source::Drive(_) => None,
        });
        let checked = install::check_destination(&dest)
            .and_then(|()| root.map_or(Ok(()), |r| install::check_not_inside_source(&dest, &r)))
            .and_then(|()| install::check_destination_contents(&dest));
        self.dest_problem = checked.err().map(|e| e.to_string());
        // Installing again over an install reuses its room, so only a new folder is measured.
        let space = match (self.need, &self.dest_problem) {
            (Some(need), None) if !is_install(&dest) => free_space(&dest).map(|free| install_flow::space_line(need, free)),
            _ => None,
        };
        if let Some((line, false)) = &space {
            self.dest_problem = Some(line.clone());
        }
        let note = match (&self.dest_problem, space) {
            (Some(p), _) => p.clone(),
            (None, _) if is_install(&dest) => HINT_DEST_EXISTING.to_string(),
            (None, Some((line, _))) => format!("{HINT_DEST}\n{line}"),
            (None, None) => HINT_DEST.to_string(),
        };
        win::set_text(h, IDC_INSTALL_DEST_NOTE, &note);
        win::repaint(h, IDC_INSTALL_DEST_NOTE);
        let ok = self.dest_problem.is_none();
        let go = self.dest_button();
        win::enable(h, go, ok);
        win::set_default(h, if ok { go } else { 0 });
        ok
    }

    /// Change...: pick the parent folder; the game goes into a `CyberStorm` folder inside it
    /// unless the chosen folder already is one.
    fn change_dest(&mut self, h: HWND) {
        let Some(dir) = pick_folder(h, PICK_DEST_TITLE) else { return };
        let named = dir.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("CyberStorm"));
        let dest = if named { dir } else { dir.join("CyberStorm") };
        win::set_text(h, IDC_INSTALL_DEST, &dest.to_string_lossy());
        self.check_dest(h);
    }

    // ----- page 3: Sierra's update ----------------------------------------------------------

    fn enter_update(&mut self, h: HWND) {
        if self.update.is_none() {
            let dest = PathBuf::from(&self.dest);
            let existing = if is_install(&dest) { Settings::load(&dest).ok().map(|s| s.official_update) } else { None };
            self.update = Some(install_flow::update_default(existing, install::OFFICIAL_UPDATE_DEFAULT));
        }
        self.buttons(h, &[IDC_INSTALL_BACK, IDC_INSTALL_GO, IDC_INSTALL_CANCEL], IDC_INSTALL_GO);
        win::visible(h, IDC_INSTALL_UPD_NO, true);
        win::visible(h, IDC_INSTALL_UPD_YES, true);
        self.render_update(h);
        win::focus(h, if self.update == Some(true) { IDC_INSTALL_UPD_YES } else { IDC_INSTALL_UPD_NO });
    }

    /// The radios, and under Yes how the update is got and the file button.
    fn render_update(&self, h: HWND) {
        let yes = self.update == Some(true);
        win::set_check(h, IDC_INSTALL_UPD_YES, yes);
        win::set_check(h, IDC_INSTALL_UPD_NO, !yes);
        let note = match &self.update_file {
            Some(f) => format!("Using your copy: {}", install_flow::shorten_middle(&f.display().to_string(), NOTE_PATH_MAX)),
            None => NOTE_UPDATE_DOWNLOAD.to_string(),
        };
        win::set_text(h, IDC_INSTALL_UPD_NOTE, &note);
        win::visible(h, IDC_INSTALL_UPD_NOTE, yes);
        win::visible(h, IDC_INSTALL_UPD_FILE, yes);
    }

    /// "I already have the patch file...": pick, check, and remember the player's CSTORM11.EXE.
    fn pick_own_update(&mut self, h: HWND) {
        let Some(file) = pick_update_file(h) else { return };
        match crate::fetch::check_own_file(&file) {
            Ok(()) => {
                self.log(&format!("using the player's own update file {}", file.display()));
                self.update_file = Some(file);
            }
            Err(f) => {
                // The box leaves out the file's SHA-256; the log keeps it for a bug report.
                self.log(&format!("refused the player's update file: {f:?}"));
                self.update_file = None;
                win::error_box(Some(h), &f.message());
            }
        }
        self.render_update(h);
    }

    // ----- page 4: Installing ---------------------------------------------------------------

    fn enter_installing(&mut self, h: HWND) {
        self.buttons(h, &[IDC_INSTALL_CANCEL], 0);
        for &id in PAGES[Page::Installing as usize] {
            win::visible(h, id, true);
        }
        win::progress(h, IDC_INSTALL_PROGRESS, 0, 1);
        win::set_text(h, IDC_INSTALL_STATUS, "Starting...");
        // No default button and the focus on the progress bar, which takes no keys: Enter does
        // nothing while the install runs (on Cancel it would press it). Tab reaches Cancel.
        // SAFETY: SetFocus on a child window of our own dialog, on the dialog's thread.
        let _ = unsafe { SetFocus(Some(win::item(h, IDC_INSTALL_PROGRESS))) };
    }

    /// Start the worker and show the Installing page.
    fn start(&mut self, h: HWND) {
        let Some((source, _, from)) = self.source() else { return };
        let dest = PathBuf::from(&self.dest);
        // Installing into an existing install keeps the player's choices; a new one starts from
        // the recommended settings.
        let base = Settings::load(&dest).unwrap_or_else(|_| Settings::recommended());
        let choices = Settings { install_dir: dest.clone(), last_run: None, ..base };
        self.cancel = Arc::new(AtomicBool::new(false));
        let offered = self.needs_update_page();
        let official_update = offered && self.update == Some(true);
        let plan = Plan {
            cancel: Some(self.cancel.clone()),
            official_update,
            update_file: if official_update { self.update_file.clone() } else { None },
            ..Plan::from_settings(source, &choices)
        };
        let target = Target::new(h);
        let started = win::spawn("install", move || {
            let mut report = |p: Progress| {
                win::post(target, WM_WORK_PROGRESS, p);
            };
            let result: Result<Done> = install::run(&plan, &mut report).map(|o| Done {
                no_music: o.settings.music == Music::Tracks && install::music_track_count(&o.game_dir) == 0,
                update: o.update,
            });
            win::post(target, WM_WORK_DONE, result);
        });
        if !started {
            win::error_box(Some(h), "The install could not be started (no worker thread).");
            return;
        }
        let chosen = match (offered, official_update) {
            (false, _) => "not offered",
            (true, true) => "chosen",
            (true, false) => "not chosen",
        };
        self.log(&format!("install started to {} (Sierra's update {chosen})", dest.display()));
        self.from = from;
        self.installing_to = dest;
        self.running = true;
        self.show_page(h, Page::Installing);
    }

    /// Cancel, Esc or the close box while the install runs: stop after the current file.
    fn cancel_install(&mut self, h: HWND) {
        if self.cancel.swap(true, Ordering::Relaxed) {
            return;
        }
        win::enable(h, IDC_INSTALL_CANCEL, false);
        win::set_text(h, IDC_INSTALL_STATUS, "Stopping after the current file...");
    }

    /// The end of the install, once no warning box is open.
    fn finish(&mut self, h: HWND, r: Result<Done>) {
        self.running = false;
        match r {
            Ok(done) => {
                win::progress(h, IDC_INSTALL_PROGRESS, 1, 1);
                self.log("install finished");
                let failed = matches!(done.update, UpdateResult::Failed(_));
                win::set_text(h, IDC_INSTALL_DONE_NOTE, &install_flow::done_note(failed, done.no_music));
                self.show_page(h, Page::Done);
            }
            Err(e) if self.cancel.load(Ordering::Relaxed) => {
                self.log(&format!("install cancelled: {e}"));
                win::end(h, 0);
            }
            Err(e) => {
                if let Some(l) = &self.logger {
                    l.error("ui/install", &format!("install failed: {e}"));
                }
                win::set_text(h, IDC_INSTALL_STATUS, &format!("The install stopped: {e}"));
                let text = match &e {
                    Error::Refused(m) => m.clone(),
                    _ => format!(
                        "The install stopped:\n\n{e}\n\nPlease report it on the Revival project page (Project page on the first screen) and attach the newest file from %LOCALAPPDATA%\\CyberStormRevival\\logs."
                    ),
                };
                win::error_box(Some(h), &text);
                win::end(h, 0);
            }
        }
    }

    // ----- page 5: Done ---------------------------------------------------------------------

    fn enter_done(&mut self, h: HWND) {
        self.buttons(h, &[IDC_INSTALL_FINISH], IDC_INSTALL_FINISH);
        win::set_check(h, IDC_INSTALL_SHORTCUT, self.offer_shortcut == Some(true));
        win::visible(h, IDC_INSTALL_SHORTCUT, self.offer_shortcut.is_some());
        // Off until the player ticks it (design leg 12, C2); someone who already turned it on and
        // installs again sees it ticked.
        win::set_check(h, IDC_INSTALL_UPDATES, crate::update_check::Choice::load().check);
        win::set_text(h, IDC_INSTALL_UPDATES_NOTE, super::welcome::NOTE_UPDATES);
        win::visible(h, IDC_INSTALL_UPDATES, true);
        win::visible(h, IDC_INSTALL_UPDATES_NOTE, true);
        win::visible(h, IDC_INSTALL_DONE_NOTE, true);
        win::focus(h, IDC_INSTALL_FINISH);
    }

    /// Finish, or Esc and the close box on the Done page (which never make a shortcut).
    fn done(&mut self, h: HWND, finish_pressed: bool) {
        let wanted = finish_pressed && self.offer_shortcut.is_some() && win::is_checked(h, IDC_INSTALL_SHORTCUT);
        let updates = finish_pressed.then(|| win::is_checked(h, IDC_INSTALL_UPDATES));
        self.result = Some(Installed { dest: self.installing_to.clone(), shortcut_wanted: wanted, updates_wanted: updates });
        win::end(h, 1);
    }
}

impl Screen for InstallScreen {
    fn init(&mut self, h: HWND) {
        self.font = win::heading_font(h);
        if let Some(f) = self.font {
            win::set_font(h, IDC_INSTALL_HEAD, f);
        }
        self.look_again(h);
        self.show_page(h, Page::Where);
    }

    fn command(&mut self, h: HWND, id: u16, code: u16) {
        match (self.page, id) {
            (Page::Installing, IDC_INSTALL_CANCEL | win::ID_CANCEL) => self.cancel_install(h),
            (Page::Installing, _) => {}
            (Page::Done, IDC_INSTALL_FINISH) => self.done(h, true),
            (Page::Done, win::ID_CANCEL) => self.done(h, false),
            (Page::Done, _) => {}
            (_, IDC_INSTALL_CANCEL | win::ID_CANCEL) => win::end(h, 0),
            (Page::Where, IDC_INSTALL_LOOK) => self.look_again(h),
            (Page::Where, IDC_INSTALL_PICK) => self.pick_source_folder(h),
            (Page::Where, IDC_INSTALL_NEXT) => self.next_from_where(h),
            (Page::Where, r) if ROWS.contains(&r) => {
                let k = ROWS.iter().position(|&x| x == r).unwrap_or(0);
                self.choose_row(h, k);
            }
            (Page::Dest, IDC_INSTALL_DEST) if code == EN_CHANGE => {
                self.check_dest(h);
            }
            (Page::Dest, IDC_INSTALL_CHANGE) => self.change_dest(h),
            (Page::Dest, IDC_INSTALL_BACK) => self.show_page(h, Page::Where),
            (Page::Dest, IDC_INSTALL_NEXT) if self.needs_update_page() => {
                if self.check_dest(h) {
                    self.show_page(h, Page::Update);
                }
            }
            (Page::Dest, IDC_INSTALL_GO) if !self.needs_update_page() => {
                if self.check_dest(h) {
                    self.start(h);
                }
            }
            (Page::Update, IDC_INSTALL_UPD_NO) => {
                self.update = Some(false);
                self.render_update(h);
            }
            (Page::Update, IDC_INSTALL_UPD_YES) => {
                self.update = Some(true);
                self.render_update(h);
            }
            (Page::Update, IDC_INSTALL_UPD_FILE) => self.pick_own_update(h),
            (Page::Update, IDC_INSTALL_BACK) => self.show_page(h, Page::Dest),
            (Page::Update, IDC_INSTALL_GO) => self.start(h),
            _ => {}
        }
    }

    fn app_message(&mut self, h: HWND, msg: u32, _wp: WPARAM, lp: LPARAM) {
        match msg {
            WM_WORK_PROGRESS => {
                // SAFETY: WM_WORK_PROGRESS on this screen is posted only by the install worker
                // with a Progress payload.
                let p: Progress = unsafe { win::take(lp) };
                if let Some(w) = &p.warning {
                    // Shown over the running install; the box's own message loop keeps the
                    // progress moving behind it.
                    self.warning_open = true;
                    win::warning_box(Some(h), w);
                    self.warning_open = false;
                    if let Some(r) = self.pending_done.take() {
                        self.finish(h, r);
                    }
                    return;
                }
                let (done, total) = overall(&p);
                win::progress(h, IDC_INSTALL_PROGRESS, done, total);
                if !self.cancel.load(Ordering::Relaxed) {
                    let doing = install_flow::doing(p.step, self.from);
                    win::set_text(h, IDC_INSTALL_STATUS, &install_flow::status_line(doing, p.step, &p.detail));
                }
            }
            WM_WORK_DONE => {
                // SAFETY: WM_WORK_DONE on this screen is posted once by the install worker with
                // a Result<Done> payload.
                let r: Result<Done> = unsafe { win::take(lp) };
                if self.warning_open {
                    self.pending_done = Some(r);
                } else {
                    self.finish(h, r);
                }
            }
            _ => {}
        }
    }

    fn text_colour(&self, id: u16) -> Option<u32> {
        colour_for(id, self.dest_problem.is_some(), win::high_contrast())
    }
}

/// The text colour of control `id`: the heading's blue, the red of a folder note that names a
/// problem (`problem`), or `None` (the system's colour) for every other control and for every
/// control while high contrast is on, so the player's theme decides (design leg 22, rule 6).
/// The note says the problem in words either way; the red only adds to it.
fn colour_for(id: u16, problem: bool, high_contrast: bool) -> Option<u32> {
    if high_contrast {
        return None;
    }
    match id {
        IDC_INSTALL_HEAD => Some(HEADING_COLOUR),
        IDC_INSTALL_DEST_NOTE if problem => Some(PROBLEM_COLOUR),
        _ => None,
    }
}

/// Whether to offer the Desktop shortcut on the Done page, ticked or not: offered when Revival
/// has made none and none of that name is on the Desktop (leg 8, section 7); ticked on a first
/// install, unticked on a later one.
fn shortcut_offer(first_install: bool) -> Option<bool> {
    let recorded = crate::created::record_path()
        .and_then(|p| crate::created::Created::load(&p).ok())
        .is_some_and(|c| c.desktop_shortcut.is_some());
    let on_desktop = super::desktop_dir().is_ok_and(|d| d.join(crate::shortcut::FILE_NAME).exists());
    (!recorded && !on_desktop).then_some(first_install)
}

/// Show Install; returns what was installed when the player finished an install.
pub fn show(app: &App) -> Option<Installed> {
    let screen = InstallScreen {
        page: Page::Where,
        found: Vec::new(),
        else_folder: None,
        rows: Vec::new(),
        selected: None,
        edition: None,
        dest: String::new(),
        dest_set: false,
        dest_problem: None,
        need: None,
        update: None,
        update_file: None,
        offer_shortcut: shortcut_offer(app.install_dir.is_none()),
        running: false,
        cancel: Arc::new(AtomicBool::new(false)),
        from: From::Cd,
        warning_open: false,
        pending_done: None,
        installing_to: PathBuf::new(),
        logger: app.logger.clone(),
        font: None,
        result: None,
    };
    let mut ended = win::show(IDD_INSTALL, screen).1;
    if let Some(f) = ended.font.take() {
        win::delete_font(f);
    }
    ended.result
}

/// Steps of the bar: 1000 per install step.
const BAR_PER_STEP: usize = 1000;

/// Overall progress as (done, total) bar units: whole steps finished plus this step's fraction.
fn overall(p: &Progress) -> (usize, usize) {
    let steps = usize::from(p.steps.max(1));
    let before = usize::from(p.step.max(1) - 1).min(steps);
    let part = (p.fraction.clamp(0.0, 1.0) * BAR_PER_STEP as f32) as usize;
    (before * BAR_PER_STEP + part, steps * BAR_PER_STEP)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_control_belongs_to_one_page() {
        let all: Vec<u16> = PAGES.iter().flat_map(|p| p.iter().copied()).collect();
        let mut sorted = all.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), all.len(), "a control is on two pages");
        for id in BUTTONS.iter().chain([IDC_INSTALL_HEAD].iter()) {
            assert!(!all.contains(id), "{id} is shared, so it belongs to no page");
        }
    }

    #[test]
    fn the_progress_bar_counts_whole_steps() {
        let p = |step, fraction| Progress { step, steps: 12, name: "", detail: String::new(), fraction, warning: None };
        assert_eq!(overall(&p(1, 0.0)), (0, 12_000));
        assert_eq!(overall(&p(7, 0.5)), (6_500, 12_000));
    }

    #[test]
    fn high_contrast_leaves_every_colour_to_the_system() {
        for id in [IDC_INSTALL_HEAD, IDC_INSTALL_DEST_NOTE, IDC_INSTALL_HINT] {
            assert_eq!(colour_for(id, true, true), None, "{id} keeps a fixed colour in high contrast");
        }
        assert_eq!(colour_for(IDC_INSTALL_HEAD, false, false), Some(HEADING_COLOUR));
        assert_eq!(colour_for(IDC_INSTALL_DEST_NOTE, true, false), Some(PROBLEM_COLOUR));
        assert_eq!(colour_for(IDC_INSTALL_DEST_NOTE, false, false), None);
        assert_eq!(colour_for(IDC_INSTALL_HINT, true, false), None);
    }

    #[test]
    fn the_step_words_match_the_step_count() {
        assert_eq!(install_flow::STEP_DOING.len(), install::STEP_NAMES.len());
    }
}
