//! The CD drive: finds the CyberStorm disc, reads its table of contents, and reads the music
//! tracks as raw CD audio.
//!
//! Ported from the PowerShell/C# rip proven on the Windows test PC on 2026-11-17 (`tools/pc/rip-audio.ps1`: three
//! audio tracks, zero retries): the drive is opened as `\\.\X:` with read access and read+write
//! sharing; the table of contents comes from IOCTL_CDROM_READ_TOC (0x24000) into an 804-byte
//! CDROM_TOC; audio comes from IOCTL_CDROM_RAW_READ (0x2403E) with a RAW_READ_INFO naming
//! `lba * 2048` as the disk offset and track mode 2 (CDDA), 2352 bytes per sector, 20 sectors
//! per call, a failed call retried up to 50 times with a 50 ms pause.
//!
//! The table-of-contents parser and the WAV wrapper are pure (bytes in, values out) and build
//! on any host; only the device calls are Windows-only.

use crate::error::{Error, Result};

/// IOCTL_CDROM_READ_TOC: CTL_CODE(FILE_DEVICE_CD_ROM, 0x0000, METHOD_BUFFERED, FILE_READ_ACCESS).
pub const IOCTL_CDROM_READ_TOC: u32 = 0x0002_4000;
/// IOCTL_CDROM_RAW_READ: CTL_CODE(FILE_DEVICE_CD_ROM, 0x000F, METHOD_OUT_DIRECT, FILE_READ_ACCESS).
pub const IOCTL_CDROM_RAW_READ: u32 = 0x0002_403E;
/// sizeof(CDROM_TOC): 2-byte length, first and last track, 100 eight-byte TRACK_DATA entries.
pub const TOC_LEN: usize = 804;
/// Bytes in one raw CD audio sector (588 stereo 16-bit frames).
pub const RAW_SECTOR: usize = 2352;
/// Sectors per raw-read call, as in the proven script.
pub const CHUNK_SECTORS: u32 = 20;
/// Retries allowed for one failed raw-read call before giving up.
pub const MAX_RETRIES: u32 = 50;
/// Track number the drive gives the lead-out (the end of the last track).
pub const LEAD_OUT: u8 = 0xAA;
/// Volume label of the CyberStorm disc.
pub const DISC_LABEL: &str = "CYBERSTORM1";

/// A drive holding a CyberStorm disc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disc {
    /// Drive letter, upper case (`'G'`).
    pub letter: char,
    /// The volume label as Windows reports it.
    pub label: String,
}

/// One entry of the table of contents. The last entry is the lead-out (`number == LEAD_OUT`),
/// whose `start_lba` is where the last track ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Track {
    /// Track number from the drive (1-based; `LEAD_OUT` for the lead-out).
    pub number: u8,
    /// True for a data track (control bit 2), false for audio.
    pub is_data: bool,
    /// First sector, as a logical block address (MSF minus the 2-second pregap).
    pub start_lba: u32,
}

/// Minutes:seconds:frames to logical block address: `(m*60 + s)*75 + f - 150`.
/// Returns None for an address inside the 2-second pregap (it cannot be a track start).
pub fn msf_to_lba(m: u8, s: u8, f: u8) -> Option<u32> {
    ((m as u32 * 60 + s as u32) * 75 + f as u32).checked_sub(150)
}

/// Parse a CDROM_TOC as IOCTL_CDROM_READ_TOC returns it (MSF addresses).
///
/// Layout: `[0..2]` length (big-endian, bytes after this field), `[2]` first track, `[3]` last
/// track, then one 8-byte TRACK_DATA per track plus the lead-out, from offset 4: `+1` control
/// (low nibble) and ADR, `+2` track number, `+4..+8` address (reserved, M, S, F).
///
/// Returns the tracks first..last followed by the lead-out entry.
pub fn parse_toc(buf: &[u8]) -> Result<Vec<Track>> {
    if buf.len() < 4 {
        return Err(Error::Format(format!("CD table of contents is {} bytes", buf.len())));
    }
    let (first, last) = (buf[2], buf[3]);
    if first == 0 || last < first || last > 99 {
        return Err(Error::Format(format!("CD table of contents lists tracks {first} to {last}")));
    }
    let entries = (last - first) as usize + 2; // tracks plus the lead-out
    let need = 4 + entries * 8;
    if buf.len() < need {
        return Err(Error::Format(format!(
            "CD table of contents is {} bytes, {entries} entries need {need}",
            buf.len()
        )));
    }
    let mut tracks = Vec::with_capacity(entries);
    for i in 0..entries {
        let e = &buf[4 + i * 8..4 + i * 8 + 8];
        let start_lba = msf_to_lba(e[5], e[6], e[7]).ok_or_else(|| {
            Error::Format(format!("CD track {} starts inside the pregap", e[2]))
        })?;
        tracks.push(Track { number: e[2], is_data: e[1] & 0x04 != 0, start_lba });
    }
    if tracks.last().map(|t| t.number) != Some(LEAD_OUT) {
        return Err(Error::Format("CD table of contents has no lead-out entry".into()));
    }
    if tracks.windows(2).any(|w| w[1].start_lba < w[0].start_lba) {
        return Err(Error::Format("CD table of contents is out of order".into()));
    }
    Ok(tracks)
}

/// The length in sectors of each track (all entries but the lead-out): the gap to the next
/// entry's start. Pairs of (track, sectors).
pub fn track_lengths(toc: &[Track]) -> Vec<(Track, u32)> {
    toc.windows(2).map(|w| (w[0], w[1].start_lba - w[0].start_lba)).collect()
}

/// Wrap raw CD audio (16-bit stereo 44.1 kHz little-endian) in a 44-byte canonical WAV header.
pub fn wav_bytes(pcm_cdda: &[u8]) -> Vec<u8> {
    let data = pcm_cdda.len() as u32;
    let mut w = Vec::with_capacity(44 + pcm_cdda.len());
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    w.extend_from_slice(&1u16.to_le_bytes()); // PCM
    w.extend_from_slice(&2u16.to_le_bytes()); // channels
    w.extend_from_slice(&44100u32.to_le_bytes()); // sample rate
    w.extend_from_slice(&176_400u32.to_le_bytes()); // bytes per second
    w.extend_from_slice(&4u16.to_le_bytes()); // block align
    w.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data.to_le_bytes());
    w.extend_from_slice(pcm_cdda);
    w
}

#[cfg(windows)]
pub use device::{find_discs, read_audio, toc};

#[cfg(windows)]
mod device {
    use super::*;
    use std::ffi::c_void;
    use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, HANDLE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDriveTypeW,
        GetLogicalDrives, GetVolumeInformationW, OPEN_EXISTING,
    };
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::core::PCWSTR;

    /// GetDriveTypeW's value for a CD-ROM drive.
    const DRIVE_CDROM: u32 = 5;
    /// RAW_READ_INFO.TrackMode for CD audio (CDDA = 2 in the TRACK_MODE_TYPE enum).
    const TRACK_MODE_CDDA: u32 = 2;

    /// RAW_READ_INFO from ntddcdrm.h: 16 bytes, 8-byte aligned.
    #[repr(C)]
    struct RawReadInfo {
        disk_offset: i64,
        sector_count: u32,
        track_mode: u32,
    }

    /// NUL-terminated UTF-16 of `s`.
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// An open drive handle, closed on drop.
    struct Drive(HANDLE);

    impl Drive {
        /// Open `\\.\X:` for reading, sharing read and write, as the proven script did.
        fn open(letter: char) -> Result<Drive> {
            let path = wide(&format!(r"\\.\{}:", letter.to_ascii_uppercase()));
            // SAFETY: path is a valid NUL-terminated UTF-16 string that outlives the call.
            let h = unsafe {
                CreateFileW(
                    PCWSTR(path.as_ptr()),
                    GENERIC_READ.0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAGS_AND_ATTRIBUTES(0),
                    None,
                )
            }
            .map_err(|e| Error::io(format!("opening CD drive {letter}:"), e.into()))?;
            Ok(Drive(h))
        }
    }

    impl Drop for Drive {
        fn drop(&mut self) {
            // SAFETY: self.0 came from a successful CreateFileW and is closed exactly once here.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    /// Every CD-ROM drive holding the CyberStorm disc: label `CYBERSTORM1`, or a root holding
    /// `CSTORM\CSTORM.exe` (a copy burned with another label).
    pub fn find_discs() -> Vec<Disc> {
        // SAFETY: GetLogicalDrives takes no arguments and only returns a bitmask.
        let mask = unsafe { GetLogicalDrives() };
        let mut found = Vec::new();
        for i in 0..26u32 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let letter = (b'A' + i as u8) as char;
            let root = format!(r"{letter}:\");
            let root_w = wide(&root);
            // SAFETY: root_w is a valid NUL-terminated UTF-16 string that outlives the call.
            if unsafe { GetDriveTypeW(PCWSTR(root_w.as_ptr())) } != DRIVE_CDROM {
                continue;
            }
            let mut name = [0u16; 261];
            // SAFETY: root_w is NUL-terminated; name is a writable buffer whose length the
            // slice carries; the other outputs are not requested.
            let loaded = unsafe {
                GetVolumeInformationW(
                    PCWSTR(root_w.as_ptr()),
                    Some(&mut name),
                    None,
                    None,
                    None,
                    None,
                )
            }
            .is_ok();
            if !loaded {
                continue; // empty tray or unreadable disc
            }
            let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
            let label = String::from_utf16_lossy(&name[..len]);
            let has_game = std::path::Path::new(&format!(r"{root}CSTORM\CSTORM.exe")).is_file();
            if label.eq_ignore_ascii_case(DISC_LABEL) || has_game {
                found.push(Disc { letter, label });
            }
        }
        found
    }

    /// Read the disc's table of contents from drive `letter`.
    pub fn toc(letter: char) -> Result<Vec<Track>> {
        let drive = Drive::open(letter)?;
        let mut buf = [0u8; TOC_LEN];
        let mut got = 0u32;
        // SAFETY: drive.0 is an open device handle; buf is a writable buffer of the stated
        // length; no input buffer; got receives the byte count; synchronous (no OVERLAPPED).
        unsafe {
            DeviceIoControl(
                drive.0,
                IOCTL_CDROM_READ_TOC,
                None,
                0,
                Some(buf.as_mut_ptr() as *mut c_void),
                TOC_LEN as u32,
                Some(&mut got),
                None,
            )
        }
        .map_err(|e| Error::io(format!("reading the table of contents on {letter}:"), e.into()))?;
        parse_toc(&buf[..(got as usize).min(TOC_LEN)])
    }

    /// Read `sectors` raw CD audio sectors from `start_lba` on drive `letter`, 20 per call.
    /// `progress(done, total)` is called after each chunk. A failed call is retried up to 50
    /// times with a 50 ms pause. Returns the raw CDDA bytes (2352 per sector; 16-bit stereo
    /// 44.1 kHz little-endian), ready for [`wav_bytes`] or the Vorbis encoder.
    pub fn read_audio(
        letter: char,
        start_lba: u32,
        sectors: u32,
        progress: &mut dyn FnMut(u32, u32),
    ) -> Result<Vec<u8>> {
        let drive = Drive::open(letter)?;
        let mut out = Vec::with_capacity(sectors as usize * RAW_SECTOR);
        let mut chunk = vec![0u8; CHUNK_SECTORS as usize * RAW_SECTOR];
        let mut done = 0u32;
        while done < sectors {
            let n = CHUNK_SECTORS.min(sectors - done);
            let info = RawReadInfo {
                disk_offset: (start_lba + done) as i64 * 2048,
                sector_count: n,
                track_mode: TRACK_MODE_CDDA,
            };
            let mut retries = 0u32;
            let got = loop {
                let mut got = 0u32;
                // SAFETY: drive.0 is an open device handle; info is a live RAW_READ_INFO of
                // the declared size; chunk is writable for n*2352 bytes; synchronous call.
                let r = unsafe {
                    DeviceIoControl(
                        drive.0,
                        IOCTL_CDROM_RAW_READ,
                        Some(&info as *const RawReadInfo as *const c_void),
                        size_of::<RawReadInfo>() as u32,
                        Some(chunk.as_mut_ptr() as *mut c_void),
                        n * RAW_SECTOR as u32,
                        Some(&mut got),
                        None,
                    )
                };
                match r {
                    Ok(()) => break got as usize,
                    Err(e) if retries >= MAX_RETRIES => {
                        return Err(Error::io(
                            format!(
                                "reading CD audio on {letter}: at sector {} after {retries} retries",
                                start_lba + done
                            ),
                            e.into(),
                        ));
                    }
                    Err(_) => {
                        retries += 1;
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                }
            };
            if got != n as usize * RAW_SECTOR {
                return Err(Error::Format(format!(
                    "CD drive {letter}: returned {got} bytes for {n} audio sectors at {}",
                    start_lba + done
                )));
            }
            out.extend_from_slice(&chunk[..got]);
            done += n;
            progress(done, sectors);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One 8-byte TRACK_DATA entry: control (low nibble), track number, MSF address.
    fn entry(control: u8, number: u8, m: u8, s: u8, f: u8) -> [u8; 8] {
        [0, (1 << 4) | control, number, 0, 0, m, s, f]
    }

    /// The CyberStorm disc's TOC as read on the Windows test PC 2026-11-17, rebuilt as bytes from the
    /// recorded track numbers, data flags and MSF addresses (the raw buffer was not kept, so the
    /// ADR nibble and the lead-out's control nibble are set to typical values, not captured ones).
    fn captured_toc() -> Vec<u8> {
        let mut b = vec![0u8; TOC_LEN];
        let body = 2 + 5 * 8; // first/last + five entries
        b[0..2].copy_from_slice(&(body as u16).to_be_bytes());
        b[2] = 1;
        b[3] = 4;
        let entries = [
            entry(0x4, 1, 0, 2, 0),           // data
            entry(0x0, 2, 33, 25, 2),         // audio
            entry(0x0, 3, 35, 27, 10),        // audio
            entry(0x0, 4, 37, 53, 2),         // audio
            entry(0x0, LEAD_OUT, 41, 47, 51), // lead-out
        ];
        for (i, e) in entries.iter().enumerate() {
            b[4 + i * 8..12 + i * 8].copy_from_slice(e);
        }
        b
    }

    #[test]
    fn parses_the_captured_toc() {
        let t = parse_toc(&captured_toc()).unwrap();
        let lbas: Vec<u32> = t.iter().map(|t| t.start_lba).collect();
        assert_eq!(lbas, [0, 150227, 159385, 170327, 187926]);
        let numbers: Vec<u8> = t.iter().map(|t| t.number).collect();
        assert_eq!(numbers, [1, 2, 3, 4, LEAD_OUT]);
        assert!(t[0].is_data);
        assert!(t[1..4].iter().all(|t| !t.is_data));
        let lens: Vec<u32> = track_lengths(&t).iter().map(|(_, n)| *n).collect();
        assert_eq!(lens, [150227, 9158, 10942, 17599]);
    }

    #[test]
    fn rejects_short_and_bad_tocs() {
        assert!(parse_toc(&[0, 0]).is_err());
        let mut b = captured_toc();
        b[3] = 0; // last < first
        assert!(parse_toc(&b).is_err());
        let b = captured_toc();
        assert!(parse_toc(&b[..4 + 4 * 8]).is_err()); // lead-out cut off
        let mut b = captured_toc();
        b[4 + 8 * 4 + 2] = 5; // lead-out renumbered
        assert!(parse_toc(&b).is_err());
    }

    #[test]
    fn msf_conversion() {
        assert_eq!(msf_to_lba(0, 2, 0), Some(0));
        assert_eq!(msf_to_lba(0, 1, 74), None);
    }

    #[test]
    fn wav_header() {
        let pcm = vec![0x11u8; RAW_SECTOR * 3];
        let w = wav_bytes(&pcm);
        assert_eq!(w.len(), 44 + pcm.len());
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()), 36 + pcm.len() as u32);
        assert_eq!(&w[8..16], b"WAVEfmt ");
        assert_eq!(u16::from_le_bytes([w[22], w[23]]), 2);
        assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), 44100);
        assert_eq!(u32::from_le_bytes(w[28..32].try_into().unwrap()), 176_400);
        assert_eq!(&w[36..40], b"data");
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()), pcm.len() as u32);
        assert_eq!(&w[44..], &pcm[..]);
    }
}
