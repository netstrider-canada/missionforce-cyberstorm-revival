//! Thin wrappers over the Win32 dialog calls the screens use, so each screen is plain
//! Rust and every `unsafe` block lives here or next to a single system call with its reason.
//!
//! The dialog model: [`show`] runs one modal dialog from a template in this executable and
//! hands every message to a [`Screen`]. The screen's state sits in a `RefCell` whose address
//! travels in `GWLP_USERDATA`; a message that arrives while the screen is already borrowed
//! (a nested message loop such as a message box opened by a handler) is left to the default
//! dialog handling, except worker-thread messages, which are re-posted so none is lost.

use std::cell::RefCell;
use std::ffi::c_void;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    COLOR_3DFACE, CreateFontIndirectW, GetObjectW, GetSysColor, GetSysColorBrush, HDC, HFONT, HGDIOBJ, LOGFONTW,
    SetBkColor, SetTextColor,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
use windows::Win32::UI::Controls::{
    BST_CHECKED, BST_UNCHECKED, CheckDlgButton, IsDlgButtonChecked, NM_CLICK, NM_RETURN, NMHDR, PBM_SETPOS,
    PBM_SETRANGE32,
};
use windows::Win32::UI::Controls::RichEdit::{
    CFE_LINK, CFM_LINK, CHARFORMAT2W, CHARRANGE, EM_EXLIMITTEXT, EM_EXSETSEL, EM_GETTEXTRANGE, EM_SETBKGNDCOLOR,
    EM_SETCHARFORMAT, EM_SETEVENTMASK, EN_LINK, ENLINK, ENM_LINK, SCF_SELECTION, TEXTRANGEW,
};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    CB_ADDSTRING, CB_ERR, CB_GETCURSEL, CB_SETCURSEL, DM_SETDEFID, DialogBoxParamW,
    EndDialog, GWLP_USERDATA, IsChild, GetDlgItem, GetDlgItemTextW, GetSystemMetrics, GetWindowLongPtrW,
    GetWindowTextLengthW, ICON_BIG, ICON_SMALL, IMAGE_ICON, KillTimer, LR_DEFAULTCOLOR, LoadImageW,
    MB_ICONERROR, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND,
    MESSAGEBOX_STYLE,
    MessageBoxW, PostMessageW, SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW, SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON, SW_HIDE, SW_SHOW,
    SendDlgItemMessageW, SendMessageW, SetDlgItemTextW, SetWindowTextW, SetTimer, SetWindowLongPtrW, ShowWindow,
    WM_APP, WM_COMMAND, WM_CTLCOLORSTATIC, WM_DRAWITEM, WM_LBUTTONUP, WM_GETFONT, WM_INITDIALOG, WM_NOTIFY, WM_SETFONT, WM_SETICON, WM_TIMER,
    BM_SETSTYLE, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, DM_GETDEFID, GetDlgCtrlID,
};
use windows::core::{PCWSTR, w};

use super::ids::IDI_APP;

/// The caption every message box carries.
pub const CAPTION: &str = "MissionForce: CyberStorm Revival";

/// `IDCANCEL`: the command id Esc and the title-bar close box send.
pub const ID_CANCEL: u16 = 2;

/// First private message id past the range [`show`] forwards to [`Screen::app_message`].
const WM_APP_END: u32 = 0xC000;

/// NUL-terminated UTF-16 copy of `s`, for the `W` calls.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// `MAKEINTRESOURCEW(id)`: an integer resource id in the pointer slot.
pub fn res_id(id: u16) -> PCWSTR {
    PCWSTR(id as usize as *const u16)
}

/// This executable's module handle (the dialog templates and icon live in it).
pub fn instance() -> HINSTANCE {
    // SAFETY: a NULL module name asks for the running executable's handle; nothing is freed.
    unsafe { GetModuleHandleW(PCWSTR::null()) }.map(HINSTANCE::from).unwrap_or_default()
}

/// What a dialog's state implements. Every method gets the dialog's window handle.
pub trait Screen {
    /// `WM_INITDIALOG`: fill the controls.
    fn init(&mut self, h: HWND);
    /// `WM_COMMAND` from control `id` with notification `code` (`IDCANCEL` = 2 for Esc and
    /// the title-bar close button).
    fn command(&mut self, h: HWND, id: u16, code: u16);
    /// A `WM_APP`-range message, normally posted by a worker thread with [`post`].
    fn app_message(&mut self, _h: HWND, _msg: u32, _wp: WPARAM, _lp: LPARAM) {}
    /// `WM_TIMER` for timer `id`.
    fn timer(&mut self, _h: HWND, _id: usize) {}
    /// The text colour (a `COLORREF`, `0x00BBGGRR`) of static control `id`, or `None` for the
    /// system's. Asked on `WM_CTLCOLORSTATIC`.
    fn text_colour(&self, _id: u16) -> Option<u32> {
        None
    }
    /// The link in link control `id` was clicked, or Enter was pressed on it (`WM_NOTIFY`'s
    /// `NM_CLICK` / `NM_RETURN`; Welcome's music credit).
    fn link(&mut self, _h: HWND, _id: u16) {}
    /// A link inside rich edit `id` (marked with [`mark_links`]) was clicked; `url` is its text.
    fn text_link(&mut self, _h: HWND, _id: u16, _url: &str) {}
    /// Any other `WM_NOTIFY` from control `id` with notification `code` (Settings' tab control
    /// sends `TCN_SELCHANGE` when a tab is chosen).
    fn notify(&mut self, _h: HWND, _id: u16, _code: u32) {}
}

/// Run dialog `template` modally until the screen calls [`end`]; returns the end code (or -1
/// when the template could not be loaded) and the screen's final state.
pub fn show<S: Screen>(template: u16, screen: S) -> (isize, S) {
    let cell = RefCell::new(screen);
    let param = LPARAM(&cell as *const RefCell<S> as isize);
    // SAFETY: the template id names a resource linked into this executable (checked by the
    // ids tests); `cell` outlives the call, which returns only after the dialog is destroyed,
    // and `dialog_proc::<S>` reads the pointer as exactly this type.
    let code = unsafe { DialogBoxParamW(Some(instance()), res_id(template), None, Some(dialog_proc::<S>), param) };
    (code, cell.into_inner())
}

/// The one dialog procedure, monomorphised per screen type.
unsafe extern "system" fn dialog_proc<S: Screen>(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
    // An owner-drawn list's lines are drawn the same way on every screen, whatever it is doing.
    if msg == WM_DRAWITEM && draw_list_line(lp) {
        return 1;
    }
    if msg == WM_INITDIALOG {
        // SAFETY: h is the dialog being created; lp is the &RefCell<S> that show() passed
        // through DialogBoxParamW and that lives until the dialog is gone.
        unsafe { SetWindowLongPtrW(h, GWLP_USERDATA, lp.0) };
        set_icons(h);
    }
    // SAFETY: reading our own window's user data, which is 0 or the pointer stored above.
    let ptr = unsafe { GetWindowLongPtrW(h, GWLP_USERDATA) } as *const RefCell<S>;
    if ptr.is_null() {
        return 0; // messages before WM_INITDIALOG (WM_SETFONT): default handling
    }
    // SAFETY: the pointer was stored at WM_INITDIALOG and the RefCell outlives the dialog.
    let cell = unsafe { &*ptr };
    let Ok(mut screen) = cell.try_borrow_mut() else {
        if (WM_APP..WM_APP_END).contains(&msg) {
            // A worker message arrived inside a nested loop: deliver it again afterwards.
            // SAFETY: re-posting the same message to our own live window.
            let _ = unsafe { PostMessageW(Some(h), msg, wp, lp) };
            return 1;
        }
        return 0;
    };
    match msg {
        WM_INITDIALOG => {
            screen.init(h);
            // A screen that put the focus on one of its controls (Play, Cancel) keeps it: the
            // dialog manager moves it to the first tab stop only when we return nonzero, which
            // made Enter press the first button instead of the chosen one.
            // SAFETY: plain focus queries on the calling thread and our own dialog.
            let chose = unsafe { IsChild(h, GetFocus()).as_bool() };
            if chose { 0 } else { 1 }
        }
        WM_COMMAND => {
            screen.command(h, (wp.0 & 0xFFFF) as u16, ((wp.0 >> 16) & 0xFFFF) as u16);
            1
        }
        WM_TIMER => {
            screen.timer(h, wp.0);
            1
        }
        WM_NOTIFY => {
            // SAFETY: lParam of WM_NOTIFY points at an NMHDR (the head of every notification)
            // that lives for the duration of this message.
            let hdr = unsafe { &*(lp.0 as *const NMHDR) };
            if hdr.code == NM_CLICK || hdr.code == NM_RETURN {
                screen.link(h, hdr.idFrom as u16);
            } else if hdr.code == EN_LINK {
                // SAFETY: an EN_LINK notification's NMHDR heads an ENLINK, alive for this message.
                let link = unsafe { std::ptr::read_unaligned(lp.0 as *const ENLINK) };
                // Act on the button's release, as a browser does, so a press-and-drag that
                // selects text over a link does not open it.
                if link.msg == WM_LBUTTONUP {
                    let url = text_range(hdr.hwndFrom, link.chrg);
                    screen.text_link(h, hdr.idFrom as u16, &url);
                }
            } else {
                screen.notify(h, hdr.idFrom as u16, hdr.code);
            }
            0
        }
        m if (WM_APP..WM_APP_END).contains(&m) => {
            screen.app_message(h, m, wp, lp);
            1
        }
        WM_CTLCOLORSTATIC => {
            let ctl = HWND(lp.0 as *mut c_void);
            // SAFETY: lParam of WM_CTLCOLORSTATIC is the child control's handle.
            let id = unsafe { GetDlgCtrlID(ctl) } as u16;
            match screen.text_colour(id) {
                Some(c) => {
                    let hdc = HDC(wp.0 as *mut c_void);
                    // SAFETY: wParam is the control's device context for this paint; the brush
                    // is the system's own dialog-face brush, never deleted by us.
                    unsafe {
                        SetTextColor(hdc, COLORREF(c));
                        SetBkColor(hdc, COLORREF(GetSysColor(COLOR_3DFACE)));
                        GetSysColorBrush(COLOR_3DFACE).0 as isize
                    }
                }
                None => 0,
            }
        }
        _ => 0,
    }
}

/// Close the dialog, making [`show`] return `code`.
pub fn end(h: HWND, code: isize) {
    // SAFETY: h is a live dialog created by DialogBoxParamW.
    let _ = unsafe { EndDialog(h, code) };
}

/// Put the launcher's icon on the title bar and the taskbar button.
fn set_icons(h: HWND) {
    for (kind, cx, cy) in [(ICON_BIG, SM_CXICON, SM_CYICON), (ICON_SMALL, SM_CXSMICON, SM_CYSMICON)] {
        // SAFETY: plain metric queries.
        let (w, hgt) = unsafe { (GetSystemMetrics(cx), GetSystemMetrics(cy)) };
        // SAFETY: IDI_APP is an icon resource in this executable; the (unshared) handle lives
        // as long as the process, which is how long the window uses it.
        let icon = unsafe { LoadImageW(Some(instance()), res_id(IDI_APP), IMAGE_ICON, w, hgt, LR_DEFAULTCOLOR) };
        if let Ok(icon) = icon {
            // SAFETY: WM_SETICON takes the icon handle in lParam; h is our dialog.
            unsafe { SendMessageW(h, WM_SETICON, Some(WPARAM(kind as usize)), Some(LPARAM(icon.0 as isize))) };
        }
    }
}

/// Whether Windows' high-contrast mode is on. A screen that colours its own text gives the
/// system's colours back while it is, so the player's chosen theme decides every colour
/// (system colours, tested in high contrast). Asked afresh on each paint, so
/// turning the mode on or off with the window open takes effect at the next repaint.
pub fn high_contrast() -> bool {
    let mut hc = HIGHCONTRASTW { cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    // SAFETY: SPI_GETHIGHCONTRAST fills the HIGHCONTRASTW whose size is in both cbSize and
    // uiParam; hc lives for the call, and its scheme-name pointer, owned by the system, is not
    // read or freed.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            Some(&mut hc as *mut HIGHCONTRASTW as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    read.is_ok() && hc.dwFlags.contains(HCF_HIGHCONTRASTON)
}

/// The handle of control `id` (a null handle when there is none, which every call ignores).
pub fn item(h: HWND, id: u16) -> HWND {
    // SAFETY: h is a live dialog; an unknown id returns an error, mapped to a null handle.
    unsafe { GetDlgItem(Some(h), i32::from(id)) }.unwrap_or_default()
}

/// Set the title bar text of window `h` (a dialog's caption).
pub fn set_title(h: HWND, text: &str) {
    let w = wide(text);
    // SAFETY: w is NUL-terminated and outlives the call, which copies it.
    let _ = unsafe { SetWindowTextW(h, PCWSTR(w.as_ptr())) };
}

/// The first screen's title: Revival's name and its version, so the version is always in sight
/// and on the taskbar. Message boxes keep the bare [`CAPTION`].
pub fn main_title() -> String {
    format!("{CAPTION} {}", crate::install::LAUNCHER_VERSION)
}

/// Set control `id`'s text.
pub fn set_text(h: HWND, id: u16, text: &str) {
    let w = wide(text);
    // SAFETY: w is NUL-terminated and outlives the call, which copies it.
    let _ = unsafe { SetDlgItemTextW(h, i32::from(id), PCWSTR(w.as_ptr())) };
}

/// Control `id`'s text.
pub fn text(h: HWND, id: u16) -> String {
    // SAFETY: querying the length of a control's text.
    let len = unsafe { GetWindowTextLengthW(item(h, id)) }.max(0) as usize;
    let mut buf = vec![0u16; len + 1];
    // SAFETY: buf is writable for its whole length, which the slice carries.
    let got = unsafe { GetDlgItemTextW(h, i32::from(id), &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..got.min(len)])
}

/// Enable or disable control `id`.
pub fn enable(h: HWND, id: u16, on: bool) {
    // SAFETY: EnableWindow on a child control handle (a null handle is a no-op failure).
    let _ = unsafe { EnableWindow(item(h, id), on) };
}

/// Show or hide control `id`.
pub fn visible(h: HWND, id: u16, on: bool) {
    // SAFETY: ShowWindow on a child control handle.
    let _ = unsafe { ShowWindow(item(h, id), if on { SW_SHOW } else { SW_HIDE }) };
}

/// Hide dialog `h` itself (no taskbar button while hidden), or show it again where it was and
/// bring it to the front.
pub fn show_dialog(h: HWND, on: bool) {
    use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;
    // SAFETY: ShowWindow and SetForegroundWindow on our own live dialog; ShowWindow keeps the
    // window's position, and a refused foreground request only leaves it behind other windows.
    unsafe {
        let _ = ShowWindow(h, if on { SW_SHOW } else { SW_HIDE });
        if on {
            let _ = SetForegroundWindow(h);
        }
    }
}

/// Give control `id` a Tab stop, or take it away (Welcome's notice line has one only while it
/// carries a link).
pub fn set_tabstop(h: HWND, id: u16, on: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{GWL_STYLE, WS_TABSTOP};
    let c = item(h, id);
    // SAFETY: reading and writing the style word of one of the dialog's own child controls.
    unsafe {
        let style = GetWindowLongPtrW(c, GWL_STYLE);
        let new = if on { style | WS_TABSTOP.0 as isize } else { style & !(WS_TABSTOP.0 as isize) };
        if new != style {
            SetWindowLongPtrW(c, GWL_STYLE, new);
        }
    }
}

/// Move the keyboard focus to control `id`.
pub fn focus(h: HWND, id: u16) {
    // SAFETY: SetFocus on a control of the dialog that owns the calling thread's focus.
    let _ = unsafe { SetFocus(Some(item(h, id))) };
}

/// Make push button `id` the default (the one Enter presses), and move the thick border to it;
/// `id == 0` leaves no default, so Enter does nothing.
pub fn set_default(h: HWND, id: u16) {
    // SAFETY: DM_GETDEFID returns the default id in its low word (high word DC_HASDEFID).
    let old = unsafe { SendMessageW(h, DM_GETDEFID, None, None) }.0;
    if (old >> 16) & 0xFFFF == 0x534B {
        let old_id = (old & 0xFFFF) as u16;
        if old_id != id && old_id != 0 {
            // SAFETY: BM_SETSTYLE takes the style in wParam and a redraw flag in lParam.
            unsafe { SendMessageW(item(h, old_id), BM_SETSTYLE, Some(WPARAM(BS_PUSHBUTTON as usize)), Some(LPARAM(1))) };
        }
    }
    // SAFETY: DM_SETDEFID takes the control id in wParam (0: none).
    unsafe { SendMessageW(h, DM_SETDEFID, Some(WPARAM(usize::from(id))), None) };
    if id != 0 {
        // SAFETY: as above.
        unsafe { SendMessageW(item(h, id), BM_SETSTYLE, Some(WPARAM(BS_DEFPUSHBUTTON as usize)), Some(LPARAM(1))) };
    }
}

/// Ask for control `id` to be painted again once the current message is handled. A static
/// control repaints at once when its text is set, while its screen is still busy with the
/// message that set it; the colour the screen gives in [`Screen::text_colour`] is only asked
/// for when the screen is free, so a screen that colours a control repaints it this way.
pub fn repaint(h: HWND, id: u16) {
    use windows::Win32::Graphics::Gdi::InvalidateRect;
    // SAFETY: InvalidateRect on a child control handle; None means the whole control.
    let _ = unsafe { InvalidateRect(Some(item(h, id)), None, true) };
}

/// Select all the text of edit box `id`.
pub fn select_all(h: HWND, id: u16) {
    const EM_SETSEL: u32 = 0x00B1;
    // SAFETY: EM_SETSEL takes the start and end positions; -1 is the end.
    unsafe { SendDlgItemMessageW(h, i32::from(id), EM_SETSEL, WPARAM(0), LPARAM(-1)) };
}

/// Load Windows' rich edit control (Msftedit.dll), whose `RICHEDIT50W` class the Credits template
/// uses. It stays loaded for the life of the program; false when Windows could not load it.
pub fn load_rich_edit() -> bool {
    // SAFETY: loading a system library by name; the handle is deliberately never freed.
    unsafe { LoadLibraryW(w!("Msftedit.dll")) }.is_ok()
}

/// Make rich edit `id` ready to show a long read-only text: room for `chars` characters, the
/// dialog's own face colour behind the text (the look of a read-only box), and a notification
/// to the dialog when one of its links is clicked. Call before setting the text.
pub fn prepare_reader(h: HWND, id: u16, chars: usize) {
    // SAFETY: plain settings messages to our own dialog's rich edit control.
    unsafe {
        SendDlgItemMessageW(h, i32::from(id), EM_EXLIMITTEXT, WPARAM(0), LPARAM(chars as isize));
        SendDlgItemMessageW(h, i32::from(id), EM_SETBKGNDCOLOR, WPARAM(0), LPARAM(GetSysColor(COLOR_3DFACE) as isize));
        SendDlgItemMessageW(h, i32::from(id), EM_SETEVENTMASK, WPARAM(0), LPARAM(ENM_LINK as isize));
    }
}

/// Mark each (start, end) character range of rich edit `id` as a link (blue, underlined, and
/// reported to [`Screen::text_link`] when clicked), then leave the caret at the top with nothing
/// selected.
pub fn mark_links(h: HWND, id: u16, ranges: &[(usize, usize)]) {
    let mut cf = CHARFORMAT2W::default();
    cf.Base.cbSize = std::mem::size_of::<CHARFORMAT2W>() as u32;
    cf.Base.dwMask = CFM_LINK;
    cf.Base.dwEffects = CFE_LINK;
    let select = |a: i32, b: i32| {
        let r = CHARRANGE { cpMin: a, cpMax: b };
        // SAFETY: r lives for the call, which only reads it.
        unsafe { SendDlgItemMessageW(h, i32::from(id), EM_EXSETSEL, WPARAM(0), LPARAM(&r as *const CHARRANGE as isize)) };
    };
    for &(a, b) in ranges {
        select(a as i32, b as i32);
        // SAFETY: cf is a whole CHARFORMAT2W with its size set; the control reads it during the call.
        unsafe {
            SendDlgItemMessageW(h, i32::from(id), EM_SETCHARFORMAT, WPARAM(SCF_SELECTION as usize), LPARAM(&cf as *const CHARFORMAT2W as isize))
        };
    }
    select(0, 0);
}

/// The text of rich edit `ctl` between the range's two character positions.
fn text_range(ctl: HWND, r: CHARRANGE) -> String {
    let len = (r.cpMax - r.cpMin).clamp(0, 4096) as usize;
    let mut buf = vec![0u16; len + 1];
    let mut tr = TEXTRANGEW { chrg: CHARRANGE { cpMin: r.cpMin, cpMax: r.cpMin + len as i32 }, lpstrText: windows::core::PWSTR(buf.as_mut_ptr()) };
    // SAFETY: buf has room for the range plus its NUL, and tr points at it for the call only.
    let got = unsafe { SendMessageW(ctl, EM_GETTEXTRANGE, Some(WPARAM(0)), Some(LPARAM(&mut tr as *mut TEXTRANGEW as isize))) }.0;
    String::from_utf16_lossy(&buf[..(got.max(0) as usize).min(len)])
}

/// The first line shown in edit control `id` (0 at the top).
pub fn first_visible_line(h: HWND, id: u16) -> usize {
    const EM_GETFIRSTVISIBLELINE: u32 = 0x00CE;
    // SAFETY: a plain query of our own dialog's edit control.
    unsafe { SendDlgItemMessageW(h, i32::from(id), EM_GETFIRSTVISIBLELINE, WPARAM(0), LPARAM(0)).0.max(0) as usize }
}

/// Show edit control `id` from line `line` on, with the caret at that line's start and nothing
/// selected. Used after the dialog manager selected the whole text (and scrolled to its end) when
/// Tab moved the focus into the box, so the reader is back where they were.
pub fn show_from_line(h: HWND, id: u16, line: usize) {
    const EM_SETSEL: u32 = 0x00B1;
    const EM_LINEINDEX: u32 = 0x00BB;
    const EM_LINESCROLL: u32 = 0x00B6;
    // SAFETY: edit-control queries, a selection change and a scroll on our own dialog's control.
    unsafe {
        let at = SendDlgItemMessageW(h, i32::from(id), EM_LINEINDEX, WPARAM(line), LPARAM(0)).0.max(0);
        SendDlgItemMessageW(h, i32::from(id), EM_SETSEL, WPARAM(at as usize), LPARAM(at));
        let now = first_visible_line(h, id) as isize;
        SendDlgItemMessageW(h, i32::from(id), EM_LINESCROLL, WPARAM(0), LPARAM(line as isize - now));
    }
}

/// Whether the Tab key is down in the message being handled (focus moved by the keyboard).
pub fn tab_is_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_TAB};
    // SAFETY: reads this thread's key state for the message being handled.
    unsafe { GetKeyState(i32::from(VK_TAB.0)) < 0 }
}

/// A font a third larger than the dialog's own (same face and weight), for a page heading. It
/// is derived from the font Windows already scaled for the monitor, so it scales too. The
/// caller owns it and frees it with [`delete_font`] once the dialog is gone.
pub fn heading_font(h: HWND) -> Option<HFONT> {
    // SAFETY: WM_GETFONT takes no parameters and returns the dialog's font handle (or 0).
    let f = HFONT(unsafe { SendMessageW(h, WM_GETFONT, None, None) }.0 as *mut c_void);
    if f.0.is_null() {
        return None;
    }
    let mut lf = LOGFONTW::default();
    // SAFETY: lf is a LOGFONTW of the size passed; f is a live font handle.
    let got = unsafe { GetObjectW(HGDIOBJ(f.0), std::mem::size_of::<LOGFONTW>() as i32, Some(&mut lf as *mut _ as *mut c_void)) };
    if got == 0 {
        return None;
    }
    lf.lfHeight = if lf.lfHeight < 0 { (lf.lfHeight * 4 - 2) / 3 } else { (lf.lfHeight * 4 + 2) / 3 };
    // SAFETY: lf is a fully initialised LOGFONTW.
    let big = unsafe { CreateFontIndirectW(&lf) };
    (!big.0.is_null()).then_some(big)
}

/// Give control `id` font `f` (it keeps using it; the caller keeps owning it).
pub fn set_font(h: HWND, id: u16, f: HFONT) {
    // SAFETY: WM_SETFONT takes the font in wParam and a redraw flag in lParam.
    unsafe { SendMessageW(item(h, id), WM_SETFONT, Some(WPARAM(f.0 as usize)), Some(LPARAM(1))) };
}

/// Free a font made by [`heading_font`], once no window uses it.
pub fn delete_font(f: HFONT) {
    use windows::Win32::Graphics::Gdi::DeleteObject;
    // SAFETY: f was created by CreateFontIndirectW and is no longer selected anywhere.
    let _ = unsafe { DeleteObject(HGDIOBJ(f.0)) };
}

/// Whether control `id` is enabled.
pub fn is_enabled(h: HWND, id: u16) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
    // SAFETY: a plain state query on a child control handle (a null handle reads as false).
    unsafe { IsWindowEnabled(item(h, id)).as_bool() }
}

/// Whether window `w` is dialog `h` itself or one of its controls (so a message box the dialog
/// opened, which runs its own loop, is told apart from the dialog).
pub fn is_own(h: HWND, w: HWND) -> bool {
    // SAFETY: IsChild only compares window handles; a stale handle reads as false.
    w == h || unsafe { IsChild(h, w).as_bool() }
}

/// The control that has the keyboard focus, as its id (0 when the focus is elsewhere).
pub fn focused_id(h: HWND) -> u16 {
    // SAFETY: plain focus query on the calling thread, then the control id of that window.
    unsafe {
        let f = GetFocus();
        if f.0.is_null() || !IsChild(h, f).as_bool() { 0 } else { GetDlgCtrlID(f) as u16 }
    }
}

/// Move the focus to the first control that Tab reaches after control `id` (visible, enabled
/// and a tab stop), as the Tab key would.
pub fn focus_after(h: HWND, id: u16) {
    use windows::Win32::UI::WindowsAndMessaging::GetNextDlgTabItem;
    // SAFETY: GetNextDlgTabItem walks our own dialog's controls; SetFocus on one of them.
    unsafe {
        if let Ok(next) = GetNextDlgTabItem(h, Some(item(h, id)), false) {
            let _ = SetFocus(Some(next));
        }
    }
}

/// Whether virtual key `vk` (`VK_CONTROL`, `VK_SHIFT`) is held in the message being handled.
pub fn key_held(vk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState;
    // SAFETY: reads this thread's key state for the message being handled.
    unsafe { GetKeyState(i32::from(vk.0)) < 0 }
}

/// Paint dialog `h`'s background, and the background of its text and tick-box controls, with
/// the visual style's tab-page texture (`EnableThemeDialogTexture`, `ETDT_ENABLETAB`), so
/// controls laid on a tab control's page match the page instead of showing the plain dialog
/// colour in a band behind each one (white page, grey bands on Windows 10 and 11 and Wine's
/// light theme, found when the screens were reviewed). Without a visual style it changes nothing.
pub fn use_tab_page_texture(h: HWND) {
    use windows::Win32::UI::Controls::{ETDT_ENABLE, ETDT_USETABTEXTURE, EnableThemeDialogTexture};
    // SAFETY: a flag set on our own live dialog; a failure (no visual style) is harmless.
    let _ = unsafe { EnableThemeDialogTexture(h, ETDT_ENABLE | ETDT_USETABTEXTURE) };
}

/// Add a tab labelled `text` at the end of tab control `id`.
pub fn tab_add(h: HWND, id: u16, text: &str) {
    use windows::Win32::UI::Controls::{TCIF_TEXT, TCITEMW, TCM_GETITEMCOUNT, TCM_INSERTITEMW};
    let mut w = wide(text);
    let it = TCITEMW { mask: TCIF_TEXT, pszText: windows::core::PWSTR(w.as_mut_ptr()), ..Default::default() };
    // SAFETY: TCM_GETITEMCOUNT takes no parameters; TCM_INSERTITEMW copies the item (and its
    // NUL-terminated text, which w keeps alive) during the call.
    unsafe {
        let n = SendDlgItemMessageW(h, i32::from(id), TCM_GETITEMCOUNT, WPARAM(0), LPARAM(0)).0.max(0) as usize;
        SendDlgItemMessageW(h, i32::from(id), TCM_INSERTITEMW, WPARAM(n), LPARAM(&it as *const TCITEMW as isize));
    }
}

/// The chosen tab of tab control `id` (0 when none is).
pub fn tab_selected(h: HWND, id: u16) -> usize {
    use windows::Win32::UI::Controls::TCM_GETCURSEL;
    // SAFETY: TCM_GETCURSEL takes no parameters and returns an index or -1.
    unsafe { SendDlgItemMessageW(h, i32::from(id), TCM_GETCURSEL, WPARAM(0), LPARAM(0)) }.0.max(0) as usize
}

/// Choose tab `i` of tab control `id`. Like the control itself, this sends no `TCN_SELCHANGE`:
/// the caller shows the page.
pub fn tab_select(h: HWND, id: u16, i: usize) {
    use windows::Win32::UI::Controls::TCM_SETCURSEL;
    // SAFETY: TCM_SETCURSEL takes the index in wParam.
    unsafe { SendDlgItemMessageW(h, i32::from(id), TCM_SETCURSEL, WPARAM(i), LPARAM(0)) };
}

/// What [`set_msg_filter`] calls with each message of a modal loop on this thread; true eats
/// the message.
type MsgFilter = Box<dyn FnMut(&windows::Win32::UI::WindowsAndMessaging::MSG) -> bool>;

thread_local! {
    /// The message-filter hook set on this thread, and what it calls.
    static MSG_FILTER: RefCell<Option<(windows::Win32::UI::WindowsAndMessaging::HHOOK, MsgFilter)>> = const { RefCell::new(None) };
}

/// Hook the dialog boxes' own message loop on this thread (`WH_MSGFILTER`, code
/// `MSGF_DIALOGBOX`): `f` sees every message before the dialog manager does, and returning
/// true eats it. A modal dialog's loop handles Tab itself, so this is the documented way in for
/// keys such as Ctrl+Tab. One hook at a time: a new one replaces the old. False
/// when Windows refused the hook. Remove it with [`clear_msg_filter`] when the window ends.
pub fn set_msg_filter(f: impl FnMut(&windows::Win32::UI::WindowsAndMessaging::MSG) -> bool + 'static) -> bool {
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowsHookExW, WH_MSGFILTER};
    clear_msg_filter();
    // SAFETY: a thread hook (no module handle) on the calling thread, whose procedure lives in
    // this executable for the life of the program.
    let hook = unsafe { SetWindowsHookExW(WH_MSGFILTER, Some(msg_filter_proc), None, GetCurrentThreadId()) };
    let Ok(hook) = hook else { return false };
    MSG_FILTER.with(|m| *m.borrow_mut() = Some((hook, Box::new(f))));
    true
}

/// Remove the hook [`set_msg_filter`] set on this thread, if any.
pub fn clear_msg_filter() {
    use windows::Win32::UI::WindowsAndMessaging::UnhookWindowsHookEx;
    if let Some((hook, _)) = MSG_FILTER.with(|m| m.borrow_mut().take()) {
        // SAFETY: the handle came from SetWindowsHookExW on this thread and is removed once.
        let _ = unsafe { UnhookWindowsHookEx(hook) };
    }
}

/// The `WH_MSGFILTER` procedure: hands dialog-loop messages to the filter, then to the next hook.
unsafe extern "system" fn msg_filter_proc(code: i32, wp: WPARAM, lp: LPARAM) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{CallNextHookEx, MSG, MSGF_DIALOGBOX};
    if code == MSGF_DIALOGBOX as i32 && lp.0 != 0 {
        // SAFETY: for WH_MSGFILTER, lParam points at the MSG being processed, alive for this call.
        let msg = unsafe { &*(lp.0 as *const MSG) };
        // A filter that opens a dialog would re-enter here; the busy filter is then skipped.
        let eaten = MSG_FILTER.with(|m| m.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(|(_, f)| f(msg)))).unwrap_or(false);
        if eaten {
            return windows::Win32::Foundation::LRESULT(1);
        }
    }
    // SAFETY: passing the same hook arguments on, as every hook procedure must.
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

/// Control `id`'s rectangle in dialog `h`'s client pixels: (left, top, width, height).
pub(crate) fn client_rect(h: HWND, id: u16) -> (i32, i32, i32, i32) {
    use windows::Win32::Foundation::{POINT, RECT};
    use windows::Win32::Graphics::Gdi::MapWindowPoints;
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    let mut r = RECT::default();
    // SAFETY: r is a RECT for the call to fill; the control is one of our dialog's.
    let _ = unsafe { GetWindowRect(item(h, id), &mut r) };
    let mut p = [POINT { x: r.left, y: r.top }, POINT { x: r.right, y: r.bottom }];
    // SAFETY: two points mapped from the screen into our own dialog's client area.
    unsafe { MapWindowPoints(None, Some(h), &mut p) };
    (p[0].x, p[0].y, p[1].x - p[0].x, p[1].y - p[0].y)
}

/// The height in pixels static control `id`'s text takes, wrapped at the control's width in the
/// control's own font, as Windows draws it.
fn text_height(h: HWND, id: u16) -> i32 {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{DT_CALCRECT, DT_EDITCONTROL, DT_NOPREFIX, DT_WORDBREAK, DrawTextW, GetDC, ReleaseDC, SelectObject};
    let (_, _, w, _) = client_rect(h, id);
    let ctl = item(h, id);
    let mut text: Vec<u16> = text(h, id).encode_utf16().collect();
    let mut r = RECT { left: 0, top: 0, right: w, bottom: 0 };
    // SAFETY: a device context of our own control, with the control's own font selected while the
    // text is measured (DT_CALCRECT draws nothing), then the old font put back and the DC released.
    unsafe {
        let dc = GetDC(Some(ctl));
        let font = HGDIOBJ(SendMessageW(ctl, WM_GETFONT, None, None).0 as *mut c_void);
        let old = SelectObject(dc, font);
        DrawTextW(dc, &mut text, &mut r, DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL);
        SelectObject(dc, old);
        ReleaseDC(Some(ctl), dc);
    }
    r.bottom - r.top
}

/// Lay static controls `ids` out top to bottom from the first one's place: each made exactly as
/// tall as its text as Windows wraps it, with `gap` dialog units between one's last line and the
/// next one's first. So the gaps stay even whatever the font does: the same note takes one line on
/// Windows and two under Wine, and a long edition name wraps the version line (the
/// Your game tab; 2026-12-10, after a one-line note left a double gap on Windows 11).
pub fn stack_to_text(h: HWND, ids: &[u16], gap: i32) {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{MapDialogRect, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};
    let mut g = RECT { left: 0, top: 0, right: 0, bottom: gap };
    // SAFETY: converting dialog units to this dialog's pixels in a RECT we own.
    let _ = unsafe { MapDialogRect(h, &mut g) };
    let Some(&first) = ids.first() else { return };
    let (_, mut top, _, _) = client_rect(h, first);
    for &id in ids {
        let (x, _, w, _) = client_rect(h, id);
        let need = text_height(h, id).max(1);
        // SAFETY: moving and sizing one of our own dialog's controls, keeping its z-order.
        let _ = unsafe { SetWindowPos(item(h, id), None, x, top, w, need, SWP_NOZORDER | SWP_NOACTIVATE) };
        top += need + g.bottom;
    }
}

/// Post `WM_COMMAND` from control `id` with notification `code` to dialog `h`, to be handled
/// once the current message is done (the screen may be busy with it).
pub fn post_command(h: HWND, id: u16, code: u16) {
    let wp = WPARAM(usize::from(id) | (usize::from(code) << 16));
    // SAFETY: posting a plain command message to our own live dialog.
    let _ = unsafe { PostMessageW(Some(h), WM_COMMAND, wp, LPARAM(0)) };
}

/// How many tabs tab control `id` has.
pub fn tab_count(h: HWND, id: u16) -> usize {
    use windows::Win32::UI::Controls::TCM_GETITEMCOUNT;
    // SAFETY: TCM_GETITEMCOUNT takes no parameters.
    unsafe { SendDlgItemMessageW(h, i32::from(id), TCM_GETITEMCOUNT, WPARAM(0), LPARAM(0)) }.0.max(0) as usize
}

/// Fill list box `id` with `lines` (each may hold one tab), keeping the chosen line. The list is
/// owner-drawn ([`draw_list_line`]): the text before the tab at the left, the text after it
/// against the right edge, so counts of different widths line up on their right (a list box's own
/// tab stops are left stops only). Each line is as tall as the list's font.
pub fn list_fill(h: HWND, id: u16, lines: &[String]) {
    use windows::Win32::Graphics::Gdi::{GetDC, GetTextMetricsW, ReleaseDC, SelectObject, TEXTMETRICW};
    use windows::Win32::UI::WindowsAndMessaging::{LB_ADDSTRING, LB_RESETCONTENT, LB_SETITEMHEIGHT};
    let ctl = item(h, id);
    let was = list_selected(h, id);
    let mut tm = TEXTMETRICW::default();
    // SAFETY: a device context of our own list with its font selected while the font's height is
    // read, the old font put back and the DC released.
    unsafe {
        let dc = GetDC(Some(ctl));
        let font = HGDIOBJ(SendMessageW(ctl, WM_GETFONT, None, None).0 as *mut c_void);
        let old = SelectObject(dc, font);
        let _ = GetTextMetricsW(dc, &mut tm);
        SelectObject(dc, old);
        ReleaseDC(Some(ctl), dc);
    }
    // SAFETY: LB_SETITEMHEIGHT takes the height in lParam; LB_ADDSTRING copies each NUL-terminated
    // string, which outlives its call.
    unsafe {
        if tm.tmHeight > 0 {
            SendMessageW(ctl, LB_SETITEMHEIGHT, Some(WPARAM(0)), Some(LPARAM(tm.tmHeight as isize)));
        }
        SendMessageW(ctl, LB_RESETCONTENT, None, None);
        for l in lines {
            let w = wide(l);
            SendMessageW(ctl, LB_ADDSTRING, None, Some(LPARAM(w.as_ptr() as isize)));
        }
    }
    list_select(h, id, was.unwrap_or(0).min(lines.len().saturating_sub(1)));
}

/// The two parts of an owner-drawn list line: the text before its first tab, and the text after
/// it (empty when it has none).
pub(crate) fn list_line_parts(line: &str) -> (&str, &str) {
    line.split_once('\t').unwrap_or((line, ""))
}

/// `WM_DRAWITEM` for an owner-drawn list box with strings (Settings' Mods group list): the line's
/// background in the system's colours (highlighted when chosen, plain while the list is greyed),
/// the text before the tab at the left and the text after it against the right edge, each a few
/// pixels in from the edge as a list box draws its text, and the focus rectangle. Returns false
/// for anything that is not a list box, which is left to the default handling.
fn draw_list_line(lp: LPARAM) -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        COLOR_GRAYTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, DT_CALCRECT, DT_END_ELLIPSIS, DT_LEFT,
        DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DrawFocusRect, DrawTextW, FillRect, SelectObject, SetBkMode,
        TRANSPARENT,
    };
    use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_NOFOCUSRECT, ODS_SELECTED, ODT_LISTBOX};
    use windows::Win32::UI::WindowsAndMessaging::{LB_GETTEXT, LB_GETTEXTLEN};
    if lp.0 == 0 {
        return false;
    }
    // SAFETY: lParam of WM_DRAWITEM points at a DRAWITEMSTRUCT alive for this message.
    let d = unsafe { &*(lp.0 as *const DRAWITEMSTRUCT) };
    if d.CtlType != ODT_LISTBOX {
        return false;
    }
    let st = d.itemState.0;
    let focus = st & ODS_FOCUS.0 != 0 && st & ODS_NOFOCUSRECT.0 == 0;
    if d.itemID == u32::MAX {
        // An empty list: only the focus rectangle.
        if focus {
            // SAFETY: drawing on the DC the list handed us for this message.
            let _ = unsafe { DrawFocusRect(d.hDC, &d.rcItem) };
        }
        return true;
    }
    // SAFETY: LB_GETTEXTLEN takes the index; LB_GETTEXT copies the line into a buffer one longer.
    let line = unsafe {
        let n = SendMessageW(d.hwndItem, LB_GETTEXTLEN, Some(WPARAM(d.itemID as usize)), None).0.max(0) as usize;
        let mut buf = vec![0u16; n + 1];
        let got = SendMessageW(d.hwndItem, LB_GETTEXT, Some(WPARAM(d.itemID as usize)), Some(LPARAM(buf.as_mut_ptr() as isize))).0;
        String::from_utf16_lossy(&buf[..got.clamp(0, n as isize) as usize])
    };
    let (left, right) = list_line_parts(&line);
    let disabled = st & ODS_DISABLED.0 != 0;
    let chosen = st & ODS_SELECTED.0 != 0 && !disabled;
    let (bg, fg) = match (chosen, disabled) {
        (_, true) => (COLOR_WINDOW, COLOR_GRAYTEXT),
        (true, _) => (COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT),
        _ => (COLOR_WINDOW, COLOR_WINDOWTEXT),
    };
    let r = d.rcItem;
    let pad = 2;
    // SAFETY: drawing on the DC the list handed us for this message, with the list's own font
    // selected for the text and the old font put back; the brushes are the system's, never deleted.
    unsafe {
        FillRect(d.hDC, &r, GetSysColorBrush(bg));
        let font = HGDIOBJ(SendMessageW(d.hwndItem, WM_GETFONT, None, None).0 as *mut c_void);
        let old = SelectObject(d.hDC, font);
        SetBkMode(d.hDC, TRANSPARENT);
        SetTextColor(d.hDC, COLORREF(GetSysColor(fg)));
        let mut rr = RECT { left: r.left + pad, top: r.top, right: r.right - pad, bottom: r.bottom };
        let mut rt: Vec<u16> = right.encode_utf16().collect();
        let mut used = 0;
        if !rt.is_empty() {
            let mut m = rr;
            DrawTextW(d.hDC, &mut rt, &mut m, DT_SINGLELINE | DT_NOPREFIX | DT_CALCRECT);
            used = m.right - m.left;
            DrawTextW(d.hDC, &mut rt, &mut rr, DT_RIGHT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
        }
        let mut lr = RECT { left: r.left + pad, top: r.top, right: r.right - pad - used - if used > 0 { 2 * pad } else { 0 }, bottom: r.bottom };
        let mut lt: Vec<u16> = left.encode_utf16().collect();
        DrawTextW(d.hDC, &mut lt, &mut lr, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
        SelectObject(d.hDC, old);
        if focus {
            let _ = DrawFocusRect(d.hDC, &r);
        }
    }
    true
}

/// The chosen line of list box `id`.
pub fn list_selected(h: HWND, id: u16) -> Option<usize> {
    use windows::Win32::UI::WindowsAndMessaging::LB_GETCURSEL;
    // SAFETY: LB_GETCURSEL takes no parameters and returns an index or LB_ERR (-1).
    let i = unsafe { SendDlgItemMessageW(h, i32::from(id), LB_GETCURSEL, WPARAM(0), LPARAM(0)) }.0;
    (i >= 0).then_some(i as usize)
}

/// Choose line `i` of list box `id` (no notification is sent).
pub fn list_select(h: HWND, id: u16, i: usize) {
    use windows::Win32::UI::WindowsAndMessaging::LB_SETCURSEL;
    // SAFETY: LB_SETCURSEL takes the index in wParam.
    unsafe { SendDlgItemMessageW(h, i32::from(id), LB_SETCURSEL, WPARAM(i), LPARAM(0)) };
}

/// Tick or clear check box / radio button `id`.
pub fn set_check(h: HWND, id: u16, on: bool) {
    // SAFETY: plain button-state call on our dialog.
    let _ = unsafe { CheckDlgButton(h, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
}

/// Whether check box / radio button `id` is ticked.
pub fn is_checked(h: HWND, id: u16) -> bool {
    // SAFETY: plain button-state query on our dialog.
    unsafe { IsDlgButtonChecked(h, i32::from(id)) == BST_CHECKED.0 }
}

/// Append `label` to combo box `id`.
pub fn combo_add(h: HWND, id: u16, label: &str) {
    let w = wide(label);
    // SAFETY: CB_ADDSTRING copies the NUL-terminated string lParam points at; w outlives it.
    unsafe { SendDlgItemMessageW(h, i32::from(id), CB_ADDSTRING, WPARAM(0), LPARAM(w.as_ptr() as isize)) };
}

/// The selected row of combo box `id`.
pub fn combo_selected(h: HWND, id: u16) -> Option<usize> {
    // SAFETY: CB_GETCURSEL takes no parameters and returns an index or CB_ERR.
    let i = unsafe { SendDlgItemMessageW(h, i32::from(id), CB_GETCURSEL, WPARAM(0), LPARAM(0)) }.0;
    (i != CB_ERR as isize && i >= 0).then_some(i as usize)
}

/// Select row `i` of combo box `id`.
pub fn combo_select(h: HWND, id: u16, i: usize) {
    // SAFETY: CB_SETCURSEL takes the index in wParam.
    unsafe { SendDlgItemMessageW(h, i32::from(id), CB_SETCURSEL, WPARAM(i), LPARAM(0)) };
}

/// Set progress bar `id` to `done` of `total`.
pub fn progress(h: HWND, id: u16, done: usize, total: usize) {
    let total = total.clamp(1, i32::MAX as usize);
    // SAFETY: PBM_SETRANGE32 takes (min, max) as plain integers; PBM_SETPOS the position.
    unsafe {
        SendDlgItemMessageW(h, i32::from(id), PBM_SETRANGE32, WPARAM(0), LPARAM(total as isize));
        SendDlgItemMessageW(h, i32::from(id), PBM_SETPOS, WPARAM(done.min(total)), LPARAM(0));
    }
}

/// Start (or restart) timer `id` on dialog `h`, firing every `ms` milliseconds.
pub fn set_timer(h: HWND, id: usize, ms: u32) {
    // SAFETY: a window timer with no callback; WM_TIMER arrives at our dialog procedure.
    unsafe { SetTimer(Some(h), id, ms, None) };
}

/// Stop timer `id`.
pub fn kill_timer(h: HWND, id: usize) {
    // SAFETY: stopping a timer this dialog started (an unknown id is a harmless failure).
    let _ = unsafe { KillTimer(Some(h), id) };
}

/// A message box owned by `parent` (or none), returning when the user closes it.
fn message(parent: Option<HWND>, text: &str, icon: MESSAGEBOX_STYLE) {
    let (t, c) = (wide(text), wide(CAPTION));
    // SAFETY: both strings are NUL-terminated and outlive the modal call.
    unsafe { MessageBoxW(parent, PCWSTR(t.as_ptr()), PCWSTR(c.as_ptr()), MB_OK | icon | MB_SETFOREGROUND) };
}

/// A warning box with OK and Cancel; true when the player pressed OK.
pub fn ask_ok_cancel(parent: Option<HWND>, text: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{IDOK, MB_OKCANCEL};
    let (t, c) = (wide(text), wide(CAPTION));
    // SAFETY: both strings are NUL-terminated and outlive the modal call.
    unsafe { MessageBoxW(parent, PCWSTR(t.as_ptr()), PCWSTR(c.as_ptr()), MB_OKCANCEL | MB_ICONWARNING | MB_SETFOREGROUND) == IDOK }
}

/// An error message box.
pub fn error_box(parent: Option<HWND>, text: &str) {
    message(parent, text, MB_ICONERROR);
}

/// A warning message box.
pub fn warning_box(parent: Option<HWND>, text: &str) {
    message(parent, text, MB_ICONWARNING);
}

/// An information message box.
pub fn info_box(parent: Option<HWND>, text: &str) {
    message(parent, text, MB_ICONINFORMATION);
}

/// A dialog handle that may cross to a worker thread, which only ever posts messages to it.
/// `HWND` holds a raw pointer and so is not `Send`; a window handle is a plain value that
/// any thread may post to.
#[derive(Clone, Copy)]
pub struct Target(isize);

impl Target {
    /// Wrap dialog `h`.
    pub fn new(h: HWND) -> Target {
        Target(h.0 as isize)
    }
}

/// Post `payload` to the dialog as message `msg`; the dialog takes it back with [`take`].
/// Returns false (and drops the payload) when the window is gone.
pub fn post<T: Send + 'static>(to: Target, msg: u32, payload: T) -> bool {
    let raw = Box::into_raw(Box::new(payload));
    let hwnd = HWND(to.0 as *mut c_void);
    // SAFETY: PostMessageW is safe to call from any thread on any window handle; ownership
    // of the box passes to the receiver only when the post succeeds.
    let ok = unsafe { PostMessageW(Some(hwnd), msg, WPARAM(0), LPARAM(raw as isize)) }.is_ok();
    if !ok {
        // SAFETY: the post failed, so nobody else holds the pointer.
        drop(unsafe { Box::from_raw(raw) });
    }
    ok
}

/// Take back a payload sent with [`post`].
///
/// # Safety
/// `lp` must come from a message posted by [`post`] with a payload of type `T`, and be taken
/// exactly once.
pub unsafe fn take<T>(lp: LPARAM) -> T {
    // SAFETY: the caller guarantees lp is a Box<T> leaked by post() and not yet taken.
    *unsafe { Box::from_raw(lp.0 as *mut T) }
}

/// Run `f` on a new worker thread; false when the thread could not be started.
pub fn spawn(name: &str, f: impl FnOnce() + Send + 'static) -> bool {
    std::thread::Builder::new().name(name.to_string()).spawn(f).is_ok()
}

/// `m:ss`, or `h:mm:ss` past an hour (the rule is in `screen_rules`, where the host tests check it).
pub use crate::screen_rules::clock;
