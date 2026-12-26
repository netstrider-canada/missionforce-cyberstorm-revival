//! The Welcome screen's banner: the IDB_BANNER picture (1400x200, see `tools/make-art.sh`),
//! cropped to the shape of its static control and scaled to the control's size in pixels with
//! Windows' best-quality stretch (HALFTONE), so it is sharp at any display scale rather than a
//! fixed-size bitmap that Windows would leave small or stretch roughly.

use super::win;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BITMAP, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetObjectW, HALFTONE,
    HBITMAP, HGDIOBJ, ReleaseDC, SRCCOPY, SelectObject, SetBrushOrgEx, SetStretchBltMode, StretchBlt,
};
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, IMAGE_BITMAP, LR_CREATEDIBSECTION, LoadImageW, STM_SETIMAGE, SendMessageW};

/// A scaled banner shown in a control; the bitmap is freed when this is dropped, which the
/// owning screen does after its dialog has closed.
pub struct Banner(HBITMAP);

impl Drop for Banner {
    fn drop(&mut self) {
        // SAFETY: our own bitmap, no longer selected into any DC; the control that showed it is
        // gone (the static control does not free a bitmap handed to it with STM_SETIMAGE).
        let _ = unsafe { DeleteObject(HGDIOBJ(self.0.0)) };
    }
}

/// The part of the picture that has the control's shape: the pure rule lives in
/// [`crate::screen_rules::crop`], where the host tests check it.
pub use crate::screen_rules::crop;

/// Show bitmap resource `res` in static control `id` of dialog `h`, cropped and scaled to the
/// control. `None` (and an empty control) when anything fails: the banner is decoration.
pub fn show(h: HWND, id: u16, res: u16) -> Option<Banner> {
    let ctl = win::item(h, id);
    let mut r = RECT::default();
    // SAFETY: ctl is a control of our dialog (or null, which fails cleanly).
    unsafe { GetClientRect(ctl, &mut r) }.ok()?;
    let (dw, dh) = (r.right - r.left, r.bottom - r.top);
    if dw <= 0 || dh <= 0 {
        return None;
    }
    // SAFETY: IDB_BANNER is a bitmap resource in this executable; we free the handle below.
    let src = unsafe { LoadImageW(Some(win::instance()), win::res_id(res), IMAGE_BITMAP, 0, 0, LR_CREATEDIBSECTION) }.ok()?;
    let src = HBITMAP(src.0);
    let mut bm = BITMAP::default();
    // SAFETY: src is a bitmap; bm is a BITMAP of the size passed.
    let got = unsafe { GetObjectW(HGDIOBJ(src.0), size_of::<BITMAP>() as i32, Some((&mut bm as *mut BITMAP).cast())) };
    let (sx, sy, sw, sh) = crop(bm.bmWidth, bm.bmHeight, dw, dh);
    // SAFETY: plain GDI on handles created and freed here; every select is undone before the
    // DCs are deleted, and the screen DC is released.
    let out = unsafe {
        let screen = GetDC(None);
        let (sdc, ddc) = (CreateCompatibleDC(Some(screen)), CreateCompatibleDC(Some(screen)));
        let dst = CreateCompatibleBitmap(screen, dw, dh);
        let old_s = SelectObject(sdc, HGDIOBJ(src.0));
        let old_d = SelectObject(ddc, HGDIOBJ(dst.0));
        SetStretchBltMode(ddc, HALFTONE);
        let _ = SetBrushOrgEx(ddc, 0, 0, None);
        let ok = got != 0 && StretchBlt(ddc, 0, 0, dw, dh, Some(sdc), sx, sy, sw, sh, SRCCOPY).as_bool();
        SelectObject(sdc, old_s);
        SelectObject(ddc, old_d);
        let _ = DeleteDC(sdc);
        let _ = DeleteDC(ddc);
        ReleaseDC(None, screen);
        let _ = DeleteObject(HGDIOBJ(src.0));
        if ok {
            Some(Banner(dst))
        } else {
            let _ = DeleteObject(HGDIOBJ(dst.0));
            None
        }
    }?;
    // SAFETY: STM_SETIMAGE takes the image type in wParam and the bitmap in lParam.
    unsafe { SendMessageW(ctl, STM_SETIMAGE, Some(WPARAM(IMAGE_BITMAP.0 as usize)), Some(LPARAM(out.0.0 as isize))) };
    Some(out)
}
