//! Screen 7, Credits (IDD_CREDITS, design leg 10): who made Revival, the disclaimer, thanks, the
//! artwork, and every licence in full, in one read-only scrolling box (a rich edit, so every web
//! address in it is a link: the maintainer, 2026-11-24). The project page link also sits above the box.
//! Close has the focus, so Esc or Enter leaves at once.

use super::App;
use super::ids::*;
use super::win::{self, Screen};
use windows::Win32::Foundation::HWND;

/// `EN_SETFOCUS` / `EN_KILLFOCUS`: an edit control got or lost the keyboard focus.
const EN_SETFOCUS: u16 = 0x0100;
const EN_KILLFOCUS: u16 = 0x0200;
/// The timer that puts the reader back after Tab brought the focus into the text box.
const RESTORE_TIMER: usize = 1;

/// The screen: where the reader was in the text box when it last lost the focus.
struct Credits {
    top: usize,
}

impl Screen for Credits {
    fn init(&mut self, h: HWND) {
        win::set_text(h, IDC_CREDITS_HEAD, &crate::credits::head());
        let text = crate::credits::for_edit();
        win::prepare_reader(h, IDC_CREDITS_TEXT, text.len() * 2);
        win::set_text(h, IDC_CREDITS_TEXT, &text);
        win::mark_links(h, IDC_CREDITS_TEXT, &crate::credits::url_ranges(&text));
        win::focus(h, IDC_CREDITS_CLOSE);
    }

    fn command(&mut self, h: HWND, id: u16, code: u16) {
        match (id, code) {
            (IDC_CREDITS_CLOSE, _) | (win::ID_CANCEL, _) => win::end(h, 1),
            (IDC_CREDITS_TEXT, EN_KILLFOCUS) => self.top = win::first_visible_line(h, IDC_CREDITS_TEXT),
            // Tab into the box makes the dialog manager select the whole text and scroll to its
            // end; a highlighted licence reads as a fault, so once that is done (a timer, which
            // also covers either order of the two steps) the reader is put back where they were
            // with nothing selected (design leg 10, D8). A mouse click selects nothing.
            (IDC_CREDITS_TEXT, EN_SETFOCUS) if win::tab_is_down() => win::set_timer(h, RESTORE_TIMER, 1),
            _ => {}
        }
    }

    fn timer(&mut self, h: HWND, id: usize) {
        if id == RESTORE_TIMER {
            win::kill_timer(h, RESTORE_TIMER);
            win::show_from_line(h, IDC_CREDITS_TEXT, self.top);
        }
    }

    /// The project page link above the box.
    fn link(&mut self, h: HWND, id: u16) {
        if id != IDC_CREDITS_HEAD {
            return;
        }
        let url = crate::credits::PROJECT_URL;
        if let Err(e) = crate::report::open_in_browser(url) {
            win::error_box(Some(h), &format!("The project page could not be opened: {e}\n\n{url}"));
        }
    }

    /// A web address in the text: open it in the browser (only http and https addresses are
    /// marked, see `credits::url_ranges`).
    fn text_link(&mut self, h: HWND, id: u16, url: &str) {
        if id != IDC_CREDITS_TEXT || !(url.starts_with("https://") || url.starts_with("http://")) {
            return;
        }
        if let Err(e) = crate::report::open_in_browser(url) {
            win::error_box(Some(h), &format!("The page could not be opened: {e}\n\n{url}"));
        }
    }
}

/// Show Credits until the player closes it. The music, if playing, carries on.
pub fn show(_app: &App) {
    if !win::load_rich_edit() {
        win::error_box(None, "The Credits text box could not be loaded (Msftedit.dll is missing from Windows).");
        return;
    }
    let (code, _) = win::show(IDD_CREDITS, Credits { top: 0 });
    if code == -1 {
        win::error_box(None, "Revival's window could not be created (its dialog resources are missing).");
    }
}
