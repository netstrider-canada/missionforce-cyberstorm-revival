//! The Mods tab's scrolling pane: a child dialog
//! (`IDD_MODS_PANE`) in the Settings window, holding the chosen group's mods top to bottom. For
//! each mod: a tick box with its title; its note, indented 12 dialog units and wrapped to the
//! pane's width; each of its settings, indented 12 units, as a tick box labelled with its help or
//! as its help beside a drop-down list; then 6 units of space before the next mod.
//!
//! The controls come from data, so they are made here at run time with standard classes and the
//! dialog's own font, and measured with the font before they are placed, so no text is clipped.
//! The pane shows its standard vertical scroll bar only when the content is taller than it, and
//! scrolls by the bar, by the mouse wheel and to bring the control that takes the focus into view.
//! Every scroll lands on a whole mod: the pane's top is always a mod's first line (or, inside a
//! mod taller than the pane, one of its lines), never a line cut in half (`modlayer::pane_scroll`, where the arithmetic is tested on any host). So that the
//! end can be reached from such a position, the content ends with blank space when it has to.
//! Every notification from its controls goes on to the Settings window, which keeps the values.
//!
//! Each control's id says which mod and which part it is ([`id`], [`part`]), starting at
//! [`FIRST_ID`], above every id in `ids.rs`.

use super::ids::{IDC_SET_MODS_PANE, IDD_MODS_PANE};
use super::win;
use crate::modlayer::ModsTab;
use crate::modlayer::pane_scroll::{into_view_pos, nearest, page_step, step, stops, whole_mod};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    DT_CALCRECT, DT_EDITCONTROL, DT_NOPREFIX, DT_SINGLELINE, DT_WORDBREAK, DrawTextW, GetDC, HGDIOBJ, ReleaseDC, SelectObject,
};
use windows::Win32::UI::Controls::{ETDT_ENABLE, ETDT_USETABTEXTURE, EnableThemeDialogTexture, SetScrollInfo};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    BS_AUTOCHECKBOX, BS_MULTILINE, BS_NOTIFY, CBS_DROPDOWNLIST, CreateDialogParamW, CreateWindowExW, DestroyWindow,
    GW_CHILD, GWLP_ID, GetClientRect, GetDlgItem, GetParent, GetScrollInfo, GetWindow, GetWindowRect, HMENU, MapDialogRect,
    SB_BOTTOM, SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP, SB_THUMBTRACK, SB_TOP, SB_VERT, SCROLLINFO, SIF_ALL, SIF_PAGE,
    SIF_POS, SIF_RANGE, SW_ERASE, SW_INVALIDATE, SW_SCROLLCHILDREN, SWP_NOACTIVATE, SWP_NOZORDER, ScrollWindowEx,
    SendMessageW, SetWindowLongPtrW, SetWindowPos, WINDOW_EX_STYLE, WINDOW_STYLE, WM_COMMAND, WM_GETFONT, WM_INITDIALOG,
    WM_MOUSEWHEEL, WM_SETFONT, WM_VSCROLL, WS_CHILD, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{PCWSTR, w};

/// A static control's style that shows an ampersand as text (`SS_NOPREFIX`; the windows crate has
/// it only behind a feature Revival does not otherwise need).
const SS_NOPREFIX: u32 = 0x80;

/// The first id of the pane's controls; every id in `ids.rs` is below it.
pub const FIRST_ID: u16 = 3000;
/// Ids per mod: its tick box, its note, and two per setting (label, control), so up to 31 settings.
const PER_MOD: u16 = 64;

thread_local! {
    /// The pane's scroll positions, in content pixels from the top, ascending from 0: where each
    /// shown mod starts (`pane_scroll::stops`). Settings is modal and has one pane, so one list serves.
    static STOPS: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
    /// The mouse wheel's movement not yet turned into a scroll (a touchpad sends small steps).
    static WHEEL: Cell<i32> = const { Cell::new(0) };
    /// Each shown mod's top and the content's height (without the blank space at the end), for
    /// bringing a whole mod into view when one of its controls takes the focus.
    static BLOCKS: RefCell<(Vec<i32>, i32)> = const { RefCell::new((Vec::new(), 0)) };
}

/// Which part of a mod a pane control is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The mod's tick box.
    Tick,
    /// The line under it.
    Note,
    /// Setting `k`'s label (a list setting only; a tick-box setting is its own label).
    Label(usize),
    /// Setting `k`'s tick box or drop-down list.
    Setting(usize),
}

/// The id of part `p` of mod `i` (an index into [`ModsTab::mods`]).
pub fn id(i: usize, p: Part) -> u16 {
    let off = match p {
        Part::Tick => 0,
        Part::Note => 1,
        Part::Label(k) => 2 + 2 * k as u16,
        Part::Setting(k) => 3 + 2 * k as u16,
    };
    FIRST_ID + i as u16 * PER_MOD + off
}

/// The mod and part of pane control `id`, or `None` for any other control.
pub fn part(id: u16) -> Option<(usize, Part)> {
    let r = id.checked_sub(FIRST_ID)?;
    let (i, off) = (usize::from(r / PER_MOD), r % PER_MOD);
    Some((
        i,
        match off {
            0 => Part::Tick,
            1 => Part::Note,
            o if o % 2 == 0 => Part::Label(usize::from((o - 2) / 2)),
            o => Part::Setting(usize::from((o - 3) / 2)),
        },
    ))
}

/// A choice as the list shows it: the word as the settings file writes it, with a capital first
/// letter ("movement cost" shows as "Movement cost").
pub fn shown_choice(c: &str) -> String {
    let mut it = c.chars();
    it.next().map(|f| f.to_uppercase().chain(it).collect()).unwrap_or_default()
}

/// Make the pane in Settings `h` at the place of `IDC_SET_MODS_PANE`, which it replaces (same
/// place in the Tab order, same id, hidden until its page is shown). Returns it, or `None` when
/// Windows could not make it.
pub fn create(h: HWND) -> Option<HWND> {
    let holder = win::item(h, IDC_SET_MODS_PANE);
    let (x, y, cx, cy) = win::client_rect(h, IDC_SET_MODS_PANE);
    // SAFETY: IDD_MODS_PANE is a template in this executable (checked by the ids tests); the
    // pane's procedure lives for the program; the parent is our live dialog.
    let pane = unsafe { CreateDialogParamW(Some(win::instance()), win::res_id(IDD_MODS_PANE), Some(h), Some(pane_proc), LPARAM(0)) }.ok()?;
    // SAFETY: placing our new child just after the holder in the Tab order and at its place, then
    // destroying the holder (an empty static) and giving the pane its id.
    unsafe {
        let _ = SetWindowPos(pane, Some(holder), x, y, cx, cy, SWP_NOACTIVATE);
        let _ = DestroyWindow(holder);
        SetWindowLongPtrW(pane, GWLP_ID, IDC_SET_MODS_PANE as isize);
    }
    Some(pane)
}

/// The pane's dialog procedure: the tab page's background, the scroll bar and the mouse wheel,
/// scrolling a control into view when it takes the focus, and every control notification passed
/// on to the Settings window.
unsafe extern "system" fn pane_proc(p: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
    const BN_SETFOCUS: u16 = 6;
    const CBN_SETFOCUS: u16 = 3;
    match msg {
        WM_INITDIALOG => {
            // SAFETY: a flag set on our own live child dialog; a failure (no visual style) is harmless.
            let _ = unsafe { EnableThemeDialogTexture(p, ETDT_ENABLE | ETDT_USETABTEXTURE) };
            0 // the focus stays where Settings puts it
        }
        WM_COMMAND => {
            let code = ((wp.0 >> 16) & 0xFFFF) as u16;
            if code == BN_SETFOCUS || code == CBN_SETFOCUS {
                into_view(p, HWND(lp.0 as *mut c_void));
            }
            // SAFETY: passing the same notification on to our parent, the Settings dialog.
            unsafe {
                if let Ok(parent) = GetParent(p) {
                    SendMessageW(parent, WM_COMMAND, Some(wp), Some(lp));
                }
            }
            1
        }
        WM_VSCROLL => {
            let si = scroll_info(p);
            let (pos, page) = (si.nPos, si.nPage as i32);
            let to = STOPS.with_borrow(|st| match windows::Win32::UI::WindowsAndMessaging::SCROLLBAR_COMMAND((wp.0 & 0xFFFF) as i32) {
                SB_LINEUP => step(st, pos, -1),
                SB_LINEDOWN => step(st, pos, 1),
                SB_PAGEUP => page_step(st, pos, page, -1),
                SB_PAGEDOWN => page_step(st, pos, page, 1),
                SB_THUMBTRACK => nearest(st, si.nTrackPos),
                windows::Win32::UI::WindowsAndMessaging::SB_THUMBPOSITION => nearest(st, si.nTrackPos),
                SB_TOP => 0,
                SB_BOTTOM => st.last().copied().unwrap_or(0),
                _ => pos,
            });
            scroll_to(p, to);
            1
        }
        WM_MOUSEWHEEL => {
            // One mod per notch of the wheel (120), up for a positive turn.
            let delta = ((wp.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
            let mut acc = WHEEL.get() + delta;
            let mut to = scroll_info(p).nPos;
            STOPS.with_borrow(|st| {
                while acc.abs() >= 120 {
                    to = step(st, to, -acc.signum());
                    acc -= 120 * acc.signum();
                }
            });
            WHEEL.set(acc);
            scroll_to(p, to);
            1
        }
        _ => 0,
    }
}

/// `x` by `y` dialog units in pane `p`'s pixels.
fn du(p: HWND, x: i32, y: i32) -> (i32, i32) {
    let mut r = RECT { left: 0, top: 0, right: x, bottom: y };
    // SAFETY: converting dialog units to this dialog's pixels in a RECT we own.
    let _ = unsafe { MapDialogRect(p, &mut r) };
    (r.right, r.bottom)
}

/// The pane's vertical scroll state.
fn scroll_info(p: HWND) -> SCROLLINFO {
    let mut si = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_ALL, ..Default::default() };
    // SAFETY: si is a SCROLLINFO of the size given, for the call to fill.
    let _ = unsafe { GetScrollInfo(p, SB_VERT, &mut si) };
    si
}

/// Scroll pane `p` so that its content's pixel row `to` (kept within the range) is at its top,
/// moving the controls with it.
fn scroll_to(p: HWND, to: i32) {
    let mut si = scroll_info(p);
    let last = (si.nMax - si.nPage as i32 + 1).max(0);
    let to = to.clamp(0, last);
    if to == si.nPos {
        return;
    }
    // SAFETY: scrolling our own pane's client area and its child controls by the difference, then
    // recording the new position in its scroll bar.
    unsafe {
        let _ = ScrollWindowEx(p, 0, si.nPos - to, None, None, None, None, SW_SCROLLCHILDREN | SW_INVALIDATE | SW_ERASE);
        si.fMask = SIF_POS;
        si.nPos = to;
        SetScrollInfo(p, SB_VERT, &si, true);
    }
}

/// Scroll pane `p` so that control `c` is wholly in view, with the rest of its mod when that fits
/// ([`whole_mod`]; its top when it is taller than the pane), landing on one of the pane's stops
/// ([`into_view_pos`]).
fn into_view(p: HWND, c: HWND) {
    let mut r = RECT::default();
    let mut pr = RECT::default();
    // SAFETY: plain rectangle queries on our own pane and one of its controls.
    unsafe {
        let _ = GetWindowRect(c, &mut r);
        let _ = GetWindowRect(p, &mut pr);
    }
    let mut client = RECT::default();
    // SAFETY: as above.
    let _ = unsafe { GetClientRect(p, &mut client) };
    // The control's rows in content pixels (its place in the pane plus the scroll position).
    let pos = scroll_info(p).nPos;
    let (top, bottom) = (r.top - pr.top + pos, r.bottom - pr.top + pos);
    let (top, bottom) = BLOCKS.with_borrow(|(b, h)| whole_mod(b, *h, client.bottom, top, bottom));
    if let Some(to) = STOPS.with_borrow(|st| into_view_pos(st, pos, client.bottom, top, bottom)) {
        scroll_to(p, to);
    }
}

/// One placed thing in the pane.
enum Item {
    /// A tick box (a mod's or a setting's) at indent `x` dialog units, wrapping its label.
    Tick(HWND, i32, String),
    /// A note at 12 units, wrapping.
    Note(HWND, String),
    /// A list setting: its label at 12 units, the list beside it, the list's open height and its
    /// choices as shown.
    List(HWND, String, HWND, i32, Vec<String>),
    /// Space in dialog units.
    Gap(i32),
    /// Where a mod starts (its tick box follows).
    Block,
}

/// Where [`place`] put things: the content's height, each mod's top and each line's top, in
/// content pixels.
struct Layout {
    height: i32,
    blocks: Vec<i32>,
    rows: Vec<i32>,
}

/// Fill pane `p` with the mods `shown` (indexes into `tab.mods`): each one's controls, their
/// values and greyed states ([`refresh`]), placed and measured, the scroll bar set and the pane
/// scrolled to its top. `not_for` is the note of a mod that is not for the player's game.
pub fn fill(p: HWND, tab: &ModsTab, shown: &[usize], not_for: &str) {
    // The old controls go, and the pane goes back to its top.
    // SAFETY: walking and destroying our own pane's child controls.
    unsafe {
        while let Ok(c) = GetWindow(p, GW_CHILD) {
            if c.0.is_null() || DestroyWindow(c).is_err() {
                break;
            }
        }
    }
    set_extent(p, 0);
    // SAFETY: WM_GETFONT takes no parameters and returns the pane's font (the dialog's).
    let font = unsafe { SendMessageW(p, WM_GETFONT, None, None) }.0;
    let make = |class: PCWSTR, text: &str, style: WINDOW_STYLE, id: u16, h: i32| -> HWND {
        let t = win::wide(text);
        // SAFETY: a standard control as a child of our own pane, with a NUL-terminated text that
        // outlives the call; the font is the pane's own, which outlives its controls.
        unsafe {
            let c = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                PCWSTR(t.as_ptr()),
                WS_CHILD | WS_VISIBLE | style,
                0,
                0,
                10,
                h,
                Some(p),
                Some(HMENU(usize::from(id) as *mut c_void)),
                Some(win::instance()),
                None,
            )
            .unwrap_or_default();
            SendMessageW(c, WM_SETFONT, Some(WPARAM(font as usize)), Some(LPARAM(0)));
            c
        }
    };
    let tick_style = WINDOW_STYLE((BS_AUTOCHECKBOX | BS_MULTILINE | BS_NOTIFY) as u32) | WS_TABSTOP;
    let mut items: Vec<Item> = Vec::new();
    for (n, &i) in shown.iter().enumerate() {
        let d = &tab.mods[i];
        if n > 0 {
            items.push(Item::Gap(6));
        }
        items.push(Item::Block);
        // A label from data carries no Alt letter: an ampersand is shown as one.
        let title = d.title().replace('&', "&&");
        items.push(Item::Tick(make(w!("Button"), &title, tick_style, id(i, Part::Tick), 10), 0, d.title().to_string()));
        let note = if tab.is_for_game(i) { d.note().to_string() } else { not_for.to_string() };
        items.push(Item::Gap(1));
        items.push(Item::Note(make(w!("Static"), &note, WINDOW_STYLE(SS_NOPREFIX), id(i, Part::Note), 8), note));
        for (k, s) in d.settings.iter().enumerate() {
            items.push(Item::Gap(3));
            if s.is_yes_or_no() {
                let label = s.help.replace('&', "&&");
                items.push(Item::Tick(make(w!("Button"), &label, tick_style, id(i, Part::Setting(k)), 10), 12, s.help.clone()));
            } else {
                let rows = s.choices.len().min(8) as i32;
                let open = du(p, 0, 12 + 10 * rows).1;
                let label = make(w!("Static"), &s.help, WINDOW_STYLE(SS_NOPREFIX), id(i, Part::Label(k)), 8);
                let list = make(
                    w!("ComboBox"),
                    "",
                    WINDOW_STYLE(CBS_DROPDOWNLIST as u32) | WS_VSCROLL | WS_TABSTOP,
                    id(i, Part::Setting(k)),
                    open,
                );
                let shown: Vec<String> = s.choices.iter().map(|c| shown_choice(c)).collect();
                for c in &shown {
                    win::combo_add(p, id(i, Part::Setting(k)), c);
                }
                items.push(Item::List(label, s.help.clone(), list, open, shown));
            }
        }
    }
    refresh(p, tab, shown);
    // Place everything at the pane's width; when that is taller than the pane the scroll bar
    // appears and takes some width, so place again at the narrower width. Then the scroll stops
    // (each mod's top) and the height that lets the last one reach the pane's top.
    let first = place(p, &items);
    set_extent(p, first.height);
    let l = place(p, &items);
    let mut client = RECT::default();
    // SAFETY: a rectangle query on our own pane.
    let _ = unsafe { GetClientRect(p, &mut client) };
    let (st, extent) = stops(&l.blocks, &l.rows, l.height, client.bottom);
    STOPS.with_borrow_mut(|s| *s = st);
    BLOCKS.with_borrow_mut(|b| *b = (l.blocks, l.height));
    WHEEL.set(0);
    set_extent(p, extent);
}

/// Set pane `p`'s scroll range to `height` pixels of content, at the top; the bar shows only when
/// that is taller than the pane.
fn set_extent(p: HWND, height: i32) {
    let mut client = RECT::default();
    // SAFETY: a rectangle query on our own pane.
    let _ = unsafe { GetClientRect(p, &mut client) };
    let si = SCROLLINFO {
        cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
        fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
        nMin: 0,
        nMax: (height - 1).max(0),
        nPage: client.bottom.max(0) as u32,
        nPos: 0,
        nTrackPos: 0,
    };
    // SAFETY: si is a whole SCROLLINFO for our own pane's standard scroll bar.
    unsafe { SetScrollInfo(p, SB_VERT, &si, true) };
}

/// The height in pixels `text` takes in pane `p`'s font wrapped at `width` pixels (one line's
/// height for an empty text), and the width of its widest line.
fn measure(p: HWND, text: &str, width: i32, one_line: bool) -> (i32, i32) {
    let mut t: Vec<u16> = if text.is_empty() { "Ag".encode_utf16().collect() } else { text.encode_utf16().collect() };
    let mut r = RECT { left: 0, top: 0, right: width.max(1), bottom: 0 };
    let flags = if one_line { DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX } else { DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL };
    // SAFETY: a device context of our own pane with its font selected while the text is measured
    // (DT_CALCRECT draws nothing), then the old font put back and the DC released.
    unsafe {
        let dc = GetDC(Some(p));
        let font = HGDIOBJ(SendMessageW(p, WM_GETFONT, None, None).0 as *mut c_void);
        let old = SelectObject(dc, font);
        DrawTextW(dc, &mut t, &mut r, flags);
        SelectObject(dc, old);
        ReleaseDC(Some(p), dc);
    }
    (r.bottom - r.top, r.right - r.left)
}

/// Place `items` top to bottom at pane `p`'s current client width, from the content's top (the
/// pane is at its top when this runs); returns the content's height and where each mod and each
/// line starts, in pixels.
fn place(p: HWND, items: &[Item]) -> Layout {
    let mut client = RECT::default();
    // SAFETY: a rectangle query on our own pane.
    let _ = unsafe { GetClientRect(p, &mut client) };
    let width = client.right;
    let (indent, _) = du(p, 12, 0);
    let (gap4, min_tick) = (du(p, 4, 0).0, du(p, 0, 10).1);
    let mut y = 0;
    let (mut blocks, mut rows) = (Vec::new(), Vec::new());
    let put = |c: HWND, x: i32, y: i32, w: i32, h: i32| {
        // SAFETY: moving and sizing one of our own pane's controls, keeping its z-order.
        let _ = unsafe { SetWindowPos(c, None, x, y, w.max(1), h.max(1), SWP_NOZORDER | SWP_NOACTIVATE) };
    };
    for it in items {
        match it {
            Item::Gap(units) => y += du(p, 0, *units).1,
            Item::Block => blocks.push(y),
            Item::Tick(c, x, text) => {
                rows.push(y);
                let x = du(p, *x, 0).0;
                let w = width - x;
                // The label starts about 12 units right of the box's left edge, as the notes do.
                let h = (measure(p, text, w - indent, false).0 + 2).max(min_tick);
                put(*c, x, y, w, h);
                y += h;
            }
            Item::Note(c, text) => {
                rows.push(y);
                let h = measure(p, text, width - indent, false).0;
                put(*c, indent, y, width - indent, h);
                y += h;
            }
            Item::List(label, text, list, open, choices) => {
                rows.push(y);
                let widest = choices.iter().map(|c| measure(p, c, 10_000, true).1).max().unwrap_or(0);
                let list_w = (widest + du(p, 20, 0).0).max(du(p, 50, 0).0).min(width - indent);
                let label_w = (width - indent - list_w - gap4).max(1);
                let (lh, lw) = measure(p, text, label_w, false);
                let mut lr = RECT::default();
                // SAFETY: a rectangle query on one of our own pane's controls.
                let _ = unsafe { GetWindowRect(*list, &mut lr) };
                let closed = lr.bottom - lr.top;
                let row = closed.max(lh);
                put(*label, indent, y + (row - lh) / 2, lw.min(label_w), lh);
                put(*list, indent + lw.min(label_w) + gap4, y + (row - closed) / 2, list_w, *open);
                y += row;
            }
        }
    }
    Layout { height: y, blocks, rows }
}

/// Show `tab`'s values in pane `p`'s controls for the mods `shown`, greyed by this rule: a
/// mod that is not for the player's game wholly, and a mod's settings while it is not ticked.
pub fn refresh(p: HWND, tab: &ModsTab, shown: &[usize]) {
    let enable = |id: u16, on: bool| {
        // SAFETY: GetDlgItem and EnableWindow on our own pane's controls (a missing one is null).
        unsafe {
            if let Ok(c) = GetDlgItem(Some(p), i32::from(id)) {
                let _ = EnableWindow(c, on);
            }
        }
    };
    for &i in shown {
        let for_game = tab.is_for_game(i);
        win::set_check(p, id(i, Part::Tick), tab.ticked(i));
        enable(id(i, Part::Tick), for_game);
        enable(id(i, Part::Note), for_game);
        let live = for_game && tab.now[i].on;
        for (k, s) in tab.mods[i].settings.iter().enumerate() {
            let v = tab.now[i].settings[k];
            if s.is_yes_or_no() {
                win::set_check(p, id(i, Part::Setting(k)), s.choices[v] == "true");
            } else {
                win::combo_select(p, id(i, Part::Setting(k)), v);
                enable(id(i, Part::Label(k)), live);
            }
            enable(id(i, Part::Setting(k)), live);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_name_their_mod_and_part() {
        for i in [0, 1, 13, 200] {
            for p in [Part::Tick, Part::Note, Part::Label(0), Part::Setting(0), Part::Label(30), Part::Setting(30)] {
                assert_eq!(part(id(i, p)), Some((i, p)));
            }
        }
        assert_eq!(part(FIRST_ID - 1), None);
        assert_eq!(shown_choice("movement cost"), "Movement cost");
    }
}
