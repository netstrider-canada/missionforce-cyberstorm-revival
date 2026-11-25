//! A minimal reader for the game's 32-bit executable files (the Portable Executable format),
//! enough to map an address in the running program to its byte in the file, to add one small
//! section at the end of the file, and to neutralise relocation entries inside a range.
//!
//! This exists because the launcher repairs the player's own 1996 game files for Windows 10
//! and 11 (see `patches/*.toml`): every change is a few bytes at an address the investigation
//! documented, applied only after the original bytes at that address have been checked.
//! The reader handles the quirks of the game's Watcom-built files: section names such as
//! BEGTEXT and DGROUP, VirtualSize fields that are zero (so the extent of a section is the
//! larger of VirtualSize and SizeOfRawData), and a DLL whose preferred base is 0x10000000.
//!
//! Nothing here executes code; it reads and writes bytes in memory.

#![forbid(unsafe_code)]

use crate::error::{Error, Result};

/// Section characteristic flags: code, executable, readable (what `.lnch` is given).
pub const SECTION_CODE_EXEC_READ: u32 = 0x6000_0020;

/// One section table entry, as far as the launcher needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// Name, NUL-stripped (up to 8 bytes in the file).
    pub name: String,
    /// Virtual address (relative to the image base) where the section is loaded.
    pub va: u32,
    /// VirtualSize field; zero in the game's files.
    pub vsize: u32,
    /// PointerToRawData: file offset of the section's bytes.
    pub raw: u32,
    /// SizeOfRawData: number of bytes in the file.
    pub rawsize: u32,
    /// Characteristics flags.
    pub flags: u32,
}

impl Section {
    /// The extent used for address mapping: the larger of the two sizes.
    pub fn extent(&self) -> u32 {
        self.vsize.max(self.rawsize)
    }
}

/// The parts of the headers the launcher reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pe {
    /// Preferred load address (0x400000 for the game, 0x10000000 for its DLL).
    pub image_base: u32,
    /// Section alignment in memory (0x1000 for the game).
    pub section_align: u32,
    /// File alignment (0x200 for the game).
    pub file_align: u32,
    /// SizeOfImage from the optional header.
    pub size_of_image: u32,
    /// SizeOfHeaders: the first section's bytes start here.
    pub size_of_headers: u32,
    /// The sections in file order.
    pub sections: Vec<Section>,
    /// Offset of the PE signature in the file (e_lfanew).
    pub pe_offset: usize,
    /// Offset of the optional header.
    pub opt_offset: usize,
    /// Size of the optional header.
    pub opt_size: usize,
    /// Virtual address and size of the base-relocation directory (zeros when absent).
    pub reloc_dir: (u32, u32),
}

fn u16_at(b: &[u8], o: usize) -> Result<u16> {
    b.get(o..o + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| Error::Format(format!("file too short at offset {o:#x}")))
}

fn u32_at(b: &[u8], o: usize) -> Result<u32> {
    b.get(o..o + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| Error::Format(format!("file too short at offset {o:#x}")))
}

fn put_u16(b: &mut [u8], o: usize, v: u16) {
    b[o..o + 2].copy_from_slice(&v.to_le_bytes());
}

fn put_u32(b: &mut [u8], o: usize, v: u32) {
    b[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

/// Round `v` up to a multiple of `align` (a power of two or any positive value).
pub fn align_up(v: u32, align: u32) -> u32 {
    if align == 0 {
        return v;
    }
    v.div_ceil(align) * align
}

impl Pe {
    /// Parse the headers of a 32-bit PE file held in memory.
    pub fn parse(bytes: &[u8]) -> Result<Pe> {
        if bytes.len() < 0x40 || &bytes[0..2] != b"MZ" {
            return Err(Error::Format("not an executable (no MZ header)".into()));
        }
        let pe_offset = u32_at(bytes, 0x3c)? as usize;
        if bytes.get(pe_offset..pe_offset + 4) != Some(b"PE\0\0") {
            return Err(Error::Format("not a PE executable (no PE signature)".into()));
        }
        let nsec = u16_at(bytes, pe_offset + 6)? as usize;
        let opt_size = u16_at(bytes, pe_offset + 20)? as usize;
        let opt_offset = pe_offset + 24;
        let magic = u16_at(bytes, opt_offset)?;
        if magic != 0x10b {
            return Err(Error::Format(format!("not a 32-bit executable (optional header magic {magic:#x})")));
        }
        let image_base = u32_at(bytes, opt_offset + 28)?;
        let section_align = u32_at(bytes, opt_offset + 32)?;
        let file_align = u32_at(bytes, opt_offset + 36)?;
        let size_of_image = u32_at(bytes, opt_offset + 56)?;
        let size_of_headers = u32_at(bytes, opt_offset + 60)?;
        let ndirs = u32_at(bytes, opt_offset + 92)?;
        let reloc_dir = if ndirs > 5 {
            (u32_at(bytes, opt_offset + 96 + 5 * 8)?, u32_at(bytes, opt_offset + 96 + 5 * 8 + 4)?)
        } else {
            (0, 0)
        };
        let table = opt_offset + opt_size;
        let mut sections = Vec::with_capacity(nsec);
        for i in 0..nsec {
            let o = table + i * 40;
            let name_bytes = bytes
                .get(o..o + 8)
                .ok_or_else(|| Error::Format("section table truncated".into()))?;
            let name = String::from_utf8_lossy(name_bytes).trim_end_matches('\0').to_string();
            sections.push(Section {
                name,
                vsize: u32_at(bytes, o + 8)?,
                va: u32_at(bytes, o + 12)?,
                rawsize: u32_at(bytes, o + 16)?,
                raw: u32_at(bytes, o + 20)?,
                flags: u32_at(bytes, o + 36)?,
            });
        }
        Ok(Pe { image_base, section_align, file_align, size_of_image, size_of_headers, sections, pe_offset, opt_offset, opt_size, reloc_dir })
    }

    /// Map an absolute virtual address (image base included) to its file offset, through the
    /// section table only. `None` when the address is in no section's file bytes.
    pub fn va_to_offset(&self, va: u32) -> Option<usize> {
        let rva = va.checked_sub(self.image_base)?;
        self.rva_to_offset(rva)
    }

    /// Map a relative virtual address to its file offset.
    pub fn rva_to_offset(&self, rva: u32) -> Option<usize> {
        for s in &self.sections {
            if rva >= s.va && rva < s.va + s.extent() {
                let within = rva - s.va;
                if within < s.rawsize {
                    return Some((s.raw + within) as usize);
                }
                return None;
            }
        }
        None
    }

    /// Append a section holding `data` at the end of the file and register it in the headers:
    /// a new section table entry (there must be room before the first section's bytes),
    /// NumberOfSections, SizeOfImage. Returns the new section's absolute virtual address.
    /// `bytes` must be the whole file; it grows by the aligned data length.
    pub fn append_section(bytes: &mut Vec<u8>, name: &str, data: &[u8], flags: u32) -> Result<u32> {
        let pe = Pe::parse(bytes)?;
        if name.len() > 8 || name.is_empty() {
            return Err(Error::Format("section name must be 1 to 8 bytes".into()));
        }
        let nsec = pe.sections.len();
        let table = pe.opt_offset + pe.opt_size;
        let new_entry = table + nsec * 40;
        let first_raw = pe.sections.iter().map(|s| s.raw).filter(|&r| r != 0).min().unwrap_or(pe.size_of_headers);
        if new_entry + 40 > first_raw as usize {
            return Err(Error::Unsupported("no room in the headers for another section".into()));
        }
        let last = pe
            .sections
            .iter()
            .max_by_key(|s| s.va)
            .ok_or_else(|| Error::Format("executable has no sections".into()))?;
        let va = align_up(last.va + last.extent(), pe.section_align);
        // Raw data goes at the aligned end of the file.
        let raw = align_up(bytes.len() as u32, pe.file_align);
        let rawsize = align_up(data.len() as u32, pe.file_align);
        bytes.resize(raw as usize, 0);
        bytes.extend_from_slice(data);
        bytes.resize((raw + rawsize) as usize, 0);
        // Section table entry.
        let mut entry = [0u8; 40];
        entry[..name.len()].copy_from_slice(name.as_bytes());
        put_u32(&mut entry, 8, data.len() as u32);
        put_u32(&mut entry, 12, va);
        put_u32(&mut entry, 16, rawsize);
        put_u32(&mut entry, 20, raw);
        put_u32(&mut entry, 36, flags);
        bytes[new_entry..new_entry + 40].copy_from_slice(&entry);
        put_u16(bytes, pe.pe_offset + 6, (nsec + 1) as u16);
        put_u32(bytes, pe.opt_offset + 56, align_up(va + data.len() as u32, pe.section_align));
        Ok(pe.image_base + va)
    }

    /// Turn every base-relocation entry whose target lies inside one of `ranges`
    /// (absolute VA start, length) into an absolute (no-op) entry, so a relocated load could
    /// not alter bytes the launcher rewrote. Returns how many entries were changed.
    pub fn neutralise_relocs(&self, bytes: &mut [u8], ranges: &[(u32, u32)]) -> Result<usize> {
        let (dir_rva, dir_size) = self.reloc_dir;
        if dir_rva == 0 || dir_size == 0 {
            return Ok(0);
        }
        let start = self
            .rva_to_offset(dir_rva)
            .ok_or_else(|| Error::Format("relocation table outside any section".into()))?;
        let end = start + dir_size as usize;
        let mut o = start;
        let mut changed = 0;
        while o + 8 <= end {
            let page = u32_at(bytes, o)?;
            let block = u32_at(bytes, o + 4)? as usize;
            if block < 8 || o + block > end {
                break;
            }
            let mut e = o + 8;
            while e + 2 <= o + block {
                let entry = u16_at(bytes, e)?;
                let kind = entry >> 12;
                let off = (entry & 0xfff) as u32;
                let target = self.image_base + page + off;
                // A HIGHLOW entry patches 4 bytes at target..target+4.
                let overlaps = ranges.iter().any(|&(s, len)| target + 4 > s && target < s + len);
                if kind != 0 && overlaps {
                    put_u16(bytes, e, off as u16);
                    changed += 1;
                }
                e += 2;
            }
            o += block;
        }
        Ok(changed)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Build a small synthetic 32-bit PE: headers in 0x400 bytes, one code section at
    /// RVA 0x1000 (raw 0x400, 0x200 bytes), one data section at RVA 0x2000 (raw 0x600,
    /// 0x200 bytes) with a relocation block inside it.
    pub(crate) fn synthetic() -> Vec<u8> {
        let mut b = vec![0u8; 0x800];
        b[0] = b'M';
        b[1] = b'Z';
        put_u32(&mut b, 0x3c, 0x80);
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        put_u16(&mut b, 0x80 + 4, 0x14c); // i386
        put_u16(&mut b, 0x80 + 6, 2); // sections
        put_u16(&mut b, 0x80 + 20, 224); // optional header size
        let opt = 0x80 + 24;
        put_u16(&mut b, opt, 0x10b);
        put_u32(&mut b, opt + 28, 0x400000);
        put_u32(&mut b, opt + 32, 0x1000);
        put_u32(&mut b, opt + 36, 0x200);
        put_u32(&mut b, opt + 56, 0x3000);
        put_u32(&mut b, opt + 60, 0x400);
        put_u32(&mut b, opt + 92, 16);
        put_u32(&mut b, opt + 96 + 5 * 8, 0x2000); // reloc dir at data section start
        put_u32(&mut b, opt + 96 + 5 * 8 + 4, 12);
        let table = opt + 224;
        let mut sec = |i: usize, name: &[u8], va: u32, raw: u32, rawsize: u32, flags: u32| {
            let o = table + i * 40;
            b[o..o + name.len()].copy_from_slice(name);
            put_u32(&mut b, o + 8, 0); // VirtualSize zero, like the game's files
            put_u32(&mut b, o + 12, va);
            put_u32(&mut b, o + 16, rawsize);
            put_u32(&mut b, o + 20, raw);
            put_u32(&mut b, o + 36, flags);
        };
        sec(0, b"BEGTEXT", 0x1000, 0x400, 0x200, SECTION_CODE_EXEC_READ);
        sec(1, b"DGROUP", 0x2000, 0x600, 0x200, 0xc000_0040);
        // Relocation block: page 0x1000, size 12, two HIGHLOW entries at +0x10 and +0x40.
        put_u32(&mut b, 0x600, 0x1000);
        put_u32(&mut b, 0x604, 12);
        put_u16(&mut b, 0x608, 0x3000 | 0x10);
        put_u16(&mut b, 0x60a, 0x3000 | 0x40);
        b
    }

    #[test]
    fn parses_and_maps() {
        let b = synthetic();
        let pe = Pe::parse(&b).unwrap();
        assert_eq!(pe.sections.len(), 2);
        assert_eq!(pe.sections[0].name, "BEGTEXT");
        assert_eq!(pe.va_to_offset(0x401000), Some(0x400));
        assert_eq!(pe.va_to_offset(0x4011ff), Some(0x5ff));
        assert_eq!(pe.va_to_offset(0x401200), None, "past the section's bytes");
        assert_eq!(pe.va_to_offset(0x402010), Some(0x610));
        assert_eq!(pe.va_to_offset(0x300000), None, "below the image base");
    }

    #[test]
    fn appends_a_section() {
        let mut b = synthetic();
        let data = vec![0xc3u8; 70];
        let va = Pe::append_section(&mut b, ".lnch", &data, SECTION_CODE_EXEC_READ).unwrap();
        assert_eq!(va, 0x403000);
        let pe = Pe::parse(&b).unwrap();
        assert_eq!(pe.sections.len(), 3);
        let s = &pe.sections[2];
        assert_eq!(s.name, ".lnch");
        assert_eq!(s.raw, 0x800);
        assert_eq!(s.rawsize, 0x200);
        assert_eq!(s.vsize, 70);
        assert_eq!(pe.size_of_image, 0x4000);
        assert_eq!(b.len(), 0xa00);
        assert_eq!(pe.va_to_offset(0x403000), Some(0x800));
        assert_eq!(&b[0x800..0x800 + 70], &data[..]);
    }

    #[test]
    fn neutralises_relocs_in_range_only() {
        let mut b = synthetic();
        let pe = Pe::parse(&b).unwrap();
        let n = pe.neutralise_relocs(&mut b, &[(0x401010, 8)]).unwrap();
        assert_eq!(n, 1);
        assert_eq!(u16_at(&b, 0x608).unwrap(), 0x0010, "entry inside the range is now absolute");
        assert_eq!(u16_at(&b, 0x60a).unwrap(), 0x3040, "entry outside the range untouched");
    }

    #[test]
    fn rejects_non_pe() {
        assert!(Pe::parse(b"hello").is_err());
        let mut b = synthetic();
        b[0x80] = b'X';
        assert!(Pe::parse(&b).is_err());
    }
}
