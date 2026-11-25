//! The optional desktop shortcut to Revival (design leg 6, D6.4): a `.lnk` made with the
//! shell's own ShellLink object, so it behaves exactly like one the player made by hand.
//! Windows only; COM must already be initialised on the calling thread (the UI thread does it).

use crate::error::{Error, Result};
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{Interface, PCWSTR};

/// The shortcut's file name on the Desktop (no colon: Windows refuses one in a file name).
pub const FILE_NAME: &str = "MissionForce CyberStorm Revival.lnk";

/// UTF-16, NUL-terminated.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Make `<dir>\MissionForce CyberStorm Revival.lnk` pointing at `target`, starting in the
/// target's folder. Refuses to replace a file already there; returns the shortcut's path.
pub fn create(dir: &Path, target: &Path) -> Result<PathBuf> {
    let lnk = dir.join(FILE_NAME);
    if lnk.exists() {
        return Err(Error::Refused(format!("{} already exists, so Revival left it as it is.", lnk.display())));
    }
    let what = || format!("creating the shortcut {}", lnk.display());
    let io = |e: windows::core::Error| Error::io(what(), e.into());
    let target_w = wide(&target.to_string_lossy());
    let folder_w = wide(&target.parent().unwrap_or(Path::new("")).to_string_lossy());
    let desc_w = wide("MissionForce: CyberStorm Revival");
    let lnk_w = wide(&lnk.to_string_lossy());
    // SAFETY: COM is initialised on this thread by the caller; every string is NUL-terminated
    // and outlives the call it is passed to; the interfaces are released when dropped.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(io)?;
        link.SetPath(PCWSTR(target_w.as_ptr())).map_err(io)?;
        link.SetWorkingDirectory(PCWSTR(folder_w.as_ptr())).map_err(io)?;
        link.SetDescription(PCWSTR(desc_w.as_ptr())).map_err(io)?;
        let file: IPersistFile = link.cast().map_err(io)?;
        file.Save(PCWSTR(lnk_w.as_ptr()), true).map_err(io)?;
    }
    Ok(lnk)
}

/// The program a shortcut points at (used by the tests to prove a shortcut is right).
pub fn target_of(lnk: &Path) -> Result<PathBuf> {
    let io = |e: windows::core::Error| Error::io(format!("reading the shortcut {}", lnk.display()), e.into());
    let lnk_w = wide(&lnk.to_string_lossy());
    let mut buf = [0u16; 1024];
    // SAFETY: as in create; buf is writable and its length is passed through the slice.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(io)?;
        let file: IPersistFile = link.cast().map_err(io)?;
        file.Load(PCWSTR(lnk_w.as_ptr()), STGM_READ).map_err(io)?;
        link.GetPath(&mut buf, std::ptr::null_mut(), 0).map_err(io)?;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Ok(PathBuf::from(String::from_utf16_lossy(&buf[..n])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

    #[test]
    fn creates_a_shortcut_that_points_at_the_program_and_never_replaces_one() {
        // SAFETY: initialising COM for this test thread.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let dir = std::env::temp_dir().join(format!("shortcut-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("CyberStormRevival.exe");
        std::fs::write(&target, b"MZ").unwrap();
        let lnk = create(&dir, &target).unwrap();
        assert_eq!(lnk, dir.join(FILE_NAME));
        assert!(lnk.is_file());
        let back = target_of(&lnk).unwrap();
        assert!(back.to_string_lossy().eq_ignore_ascii_case(&target.to_string_lossy()), "{}", back.display());
        let before = std::fs::read(&lnk).unwrap();
        assert!(create(&dir, &target).is_err(), "an existing shortcut is never replaced");
        assert_eq!(std::fs::read(&lnk).unwrap(), before);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
