//! A minimal reader for the game's 32-bit executable files (the Portable Executable format),
//! enough to map an address in the running program to its byte in the file, to add a small
//! section at the end of the file, to add one DLL to the file's import table,
//! and to neutralise relocation entries inside a range.
//!
//! This exists because the launcher repairs the player's own 1996 game files for Windows 10
//! and 11 (see `patches/*.toml`): every change is a few bytes at an address read from the game's
//! code, applied only after the original bytes at that address have been checked.
//! The reader handles the quirks of the game's Watcom-built files: section names such as
//! BEGTEXT and DGROUP, VirtualSize fields that are zero (so the extent of a section is the
//! larger of VirtualSize and SizeOfRawData), and a DLL whose preferred base is 0x10000000.
//!
//! Nothing here executes code; it reads and writes bytes in memory.

#![forbid(unsafe_code)]

use crate::error::{Error, Result};

/// Section characteristic flags: code, executable, readable (what `.lnch` is given).
pub const SECTION_CODE_EXEC_READ: u32 = 0x6000_0020;
/// Section characteristic flags: initialised data, readable, writable (what `.lnci` is given:
/// the loader writes the new import address table there).
pub const SECTION_DATA_READ_WRITE: u32 = 0xc000_0040;
/// Name of the section [`Pe::add_import`] adds.
pub const IMPORT_SECTION_NAME: &str = ".lnci";
/// Size of one import descriptor (IMAGE_IMPORT_DESCRIPTOR).
const IMPORT_DESCRIPTOR_LEN: usize = 20;

/// Where [`Pe::add_import`] puts each part inside the `.lnci` section, as offsets from the
/// section's start: the copied and new descriptors with their null terminator, the new DLL's
/// lookup table and address table, each name's hint/name entry, and the DLL name.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ImportLayout {
    /// Number of descriptors in the file's existing import directory.
    existing: usize,
    /// Offset of the lookup table (one 4-byte entry per name, then a null).
    ilt: usize,
    /// Offset of the address table (the same shape).
    iat: usize,
    /// Offset of each name's hint/name entry.
    names: Vec<usize>,
    /// Offset of the NUL-terminated DLL name.
    dll: usize,
    /// Total length of the section's data.
    len: usize,
}

impl ImportLayout {
    /// The layout for `existing` old descriptors, DLL `dll` and import `names`.
    fn new(existing: usize, dll: &str, names: &[&str]) -> ImportLayout {
        let ilt = (existing + 2) * IMPORT_DESCRIPTOR_LEN;
        let iat = ilt + (names.len() + 1) * 4;
        let mut at = iat + (names.len() + 1) * 4;
        let mut offs = Vec::with_capacity(names.len());
        for n in names {
            offs.push(at);
            // hint (2 bytes), the name, its NUL, padded to an even length.
            at += 2 + n.len() + 1;
            at += at % 2;
        }
        let len = at + dll.len() + 1;
        ImportLayout { existing, ilt, iat, names: offs, dll: at, len }
    }
}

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

    /// The relative virtual address the next appended section will get: the end of the last
    /// section, rounded up to the section alignment (the rule [`Pe::append_section`] uses).
    pub fn next_section_rva(&self) -> u32 {
        let end = self.sections.iter().map(|s| s.va + s.extent()).max().unwrap_or(self.size_of_headers);
        align_up(end, self.section_align)
    }

    /// The relative virtual address a section will get when sections holding `sizes` bytes are
    /// appended before it, in order (`.lnci`'s address is needed before
    /// `.lnch` exists). Each appended section's extent is the larger of its data length and its
    /// file-aligned raw size, as [`Section::extent`] reads it back.
    pub fn section_rva_after(&self, sizes: &[u32]) -> u32 {
        let mut rva = self.next_section_rva();
        for &n in sizes {
            rva = align_up(rva + n.max(align_up(n, self.file_align)), self.section_align);
        }
        rva
    }

    /// The file's import descriptors (20 bytes each) up to, not including, the null one.
    fn import_descriptors(&self, bytes: &[u8]) -> Result<Vec<[u8; IMPORT_DESCRIPTOR_LEN]>> {
        let dir = self.opt_offset + 96 + 8;
        if u32_at(bytes, self.opt_offset + 92)? < 2 {
            return Err(Error::Format("executable has no import directory entry".into()));
        }
        let rva = u32_at(bytes, dir)?;
        if rva == 0 {
            return Ok(Vec::new());
        }
        let mut o = self.rva_to_offset(rva).ok_or_else(|| Error::Format("import directory outside any section".into()))?;
        let mut out = Vec::new();
        loop {
            let d = bytes.get(o..o + IMPORT_DESCRIPTOR_LEN).ok_or_else(|| Error::Format("import directory truncated".into()))?;
            if d.iter().all(|&b| b == 0) {
                return Ok(out);
            }
            if out.len() > 4096 {
                return Err(Error::Format("import directory has no end".into()));
            }
            let mut copy = [0u8; IMPORT_DESCRIPTOR_LEN];
            copy.copy_from_slice(d);
            out.push(copy);
            o += IMPORT_DESCRIPTOR_LEN;
        }
    }

    /// The absolute virtual addresses of the address-table slots [`Pe::add_import`] would give
    /// `names` if its section were placed at relative address `section_rva`, without changing
    /// the file. `add_import` returns the same addresses.
    pub fn import_slots(bytes: &[u8], dll: &str, names: &[&str], section_rva: u32) -> Result<Vec<u32>> {
        let pe = Pe::parse(bytes)?;
        let l = ImportLayout::new(pe.import_descriptors(bytes)?.len(), dll, names);
        Ok((0..names.len()).map(|i| pe.image_base + section_rva + (l.iat + 4 * i) as u32).collect())
    }

    /// Add DLL `dll` with the functions `names` to the file's imports (the
    /// same rewrite Microsoft's Detours does to add a DLL to a program). Appends a section
    /// `.lnci` (initialised data, read + write) holding, in order: a copy of every existing
    /// import descriptor, one new descriptor for `dll`, a null descriptor; the new descriptor's
    /// lookup table and address table (one slot per name plus a null each); the hint/name
    /// entries (hint 0); the DLL name. Data directory 1 (imports) is pointed at the new
    /// directory with its new size; directory 12 (the address table directory) is left alone,
    /// and the existing descriptors keep their original thunk addresses, so every existing
    /// import still resolves into its old slots. Returns the absolute virtual address of each
    /// new address-table slot, in `names` order. Refuses a file that already has `.lnci`.
    pub fn add_import(bytes: &mut Vec<u8>, dll: &str, names: &[&str]) -> Result<Vec<u32>> {
        Pe::add_import_in(bytes, IMPORT_SECTION_NAME, dll, names)
    }

    /// [`Pe::add_import`] with the new section's name given, so a second DLL can be added after
    /// the first (the mod layer's loader after `CSFIT.DLL`): the new section then
    /// holds a copy of every descriptor so far, the first added DLL's included, plus the new one,
    /// and the earlier section keeps the tables those descriptors point at. Refuses a file that
    /// already has a section called `section`.
    pub fn add_import_in(bytes: &mut Vec<u8>, section: &str, dll: &str, names: &[&str]) -> Result<Vec<u32>> {
        let pe = Pe::parse(bytes)?;
        if pe.sections.iter().any(|s| s.name == section) {
            return Err(Error::Verify(format!("the executable already has an {section} section")));
        }
        if names.is_empty() || dll.is_empty() || !dll.is_ascii() || names.iter().any(|n| n.is_empty() || !n.is_ascii()) {
            return Err(Error::Format("an added import needs a DLL name and at least one function name".into()));
        }
        let old = pe.import_descriptors(bytes)?;
        let l = ImportLayout::new(old.len(), dll, names);
        let base = pe.next_section_rva();
        let mut data = vec![0u8; l.len];
        for (i, d) in old.iter().enumerate() {
            data[i * IMPORT_DESCRIPTOR_LEN..(i + 1) * IMPORT_DESCRIPTOR_LEN].copy_from_slice(d);
        }
        let new = old.len() * IMPORT_DESCRIPTOR_LEN;
        put_u32(&mut data, new, base + l.ilt as u32); // OriginalFirstThunk
        put_u32(&mut data, new + 12, base + l.dll as u32); // Name
        put_u32(&mut data, new + 16, base + l.iat as u32); // FirstThunk
        for (i, (n, &at)) in names.iter().zip(&l.names).enumerate() {
            put_u32(&mut data, l.ilt + 4 * i, base + at as u32);
            put_u32(&mut data, l.iat + 4 * i, base + at as u32);
            data[at + 2..at + 2 + n.len()].copy_from_slice(n.as_bytes());
        }
        data[l.dll..l.dll + dll.len()].copy_from_slice(dll.as_bytes());
        let va = Pe::append_section(bytes, section, &data, SECTION_DATA_READ_WRITE)?;
        if va != pe.image_base + base {
            return Err(Error::Verify("the import section did not land where it was laid out".into()));
        }
        let dir = pe.opt_offset + 96 + 8;
        put_u32(bytes, dir, base);
        put_u32(bytes, dir + 4, ((old.len() + 2) * IMPORT_DESCRIPTOR_LEN) as u32);
        Ok((0..names.len()).map(|i| va + (l.iat + 4 * i) as u32).collect())
    }

    /// The imports of the file as (DLL name, function names by name), read through data
    /// directory 1 and each descriptor's lookup table (or its address table when it has none).
    /// For tests and the problem report; ordinals are listed as `#n`.
    pub fn imports(bytes: &[u8]) -> Result<Vec<(String, Vec<String>)>> {
        let pe = Pe::parse(bytes)?;
        let cstr = |rva: u32| -> Result<String> {
            let o = pe.rva_to_offset(rva).ok_or_else(|| Error::Format(format!("import name at {rva:#x} outside the file")))?;
            let end = bytes[o..].iter().position(|&b| b == 0).ok_or_else(|| Error::Format("import name has no end".into()))?;
            Ok(String::from_utf8_lossy(&bytes[o..o + end]).into_owned())
        };
        let mut out = Vec::new();
        for d in pe.import_descriptors(bytes)? {
            let oft = u32::from_le_bytes([d[0], d[1], d[2], d[3]]);
            let ft = u32::from_le_bytes([d[16], d[17], d[18], d[19]]);
            let name = cstr(u32::from_le_bytes([d[12], d[13], d[14], d[15]]))?;
            let mut o = pe.rva_to_offset(if oft != 0 { oft } else { ft }).ok_or_else(|| Error::Format("import table outside the file".into()))?;
            let mut funcs = Vec::new();
            loop {
                let e = u32_at(bytes, o)?;
                if e == 0 {
                    break;
                }
                funcs.push(if e & 0x8000_0000 != 0 { format!("#{}", e & 0xffff) } else { cstr(e + 2)? });
                o += 4;
            }
            out.push((name, funcs));
        }
        Ok(out)
    }

    /// The stack the program asks Windows to reserve for its first thread (SizeOfStackReserve),
    /// in bytes: 48 KB in the game's files.
    pub fn stack_reserve(bytes: &[u8]) -> Result<u32> {
        u32_at(bytes, Pe::parse(bytes)?.opt_offset + 72)
    }

    /// Set the stack the program asks Windows to reserve for its first thread (the
    /// mod layer's loader runs on that thread before the game does, and needs more than the
    /// game's 48 KB). Only the reserve changes; the committed size is left as it is.
    pub fn set_stack_reserve(bytes: &mut [u8], size: u32) -> Result<()> {
        let pe = Pe::parse(bytes)?;
        if u32_at(bytes, pe.opt_offset + 76)? > size {
            return Err(Error::Verify("the stack reserve would be smaller than what the program commits at once".into()));
        }
        put_u32(bytes, pe.opt_offset + 72, size);
        Ok(())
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

    /// A synthetic file with an import directory: one descriptor for `GDI32.dll` importing
    /// `BitBlt` by name and ordinal 5, lookup and address tables in the data section.
    fn synthetic_with_imports() -> Vec<u8> {
        let mut b = synthetic();
        let opt = 0x80 + 24;
        put_u32(&mut b, opt + 96 + 5 * 8, 0); // no relocations in this one
        put_u32(&mut b, opt + 96 + 5 * 8 + 4, 0);
        b[0x600..0x610].fill(0); // and no relocation block where the descriptor goes
        put_u32(&mut b, opt + 96 + 8, 0x2000); // import directory at the data section start
        put_u32(&mut b, opt + 96 + 8 + 4, 40);
        // Descriptor (0x600): ILT 0x2040, Name 0x2080, IAT 0x2060; then a null descriptor.
        put_u32(&mut b, 0x600, 0x2040);
        put_u32(&mut b, 0x600 + 12, 0x2080);
        put_u32(&mut b, 0x600 + 16, 0x2060);
        for t in [0x640, 0x660] {
            put_u32(&mut b, t, 0x2090); // BitBlt's hint/name
            put_u32(&mut b, t + 4, 0x8000_0005); // ordinal 5
        }
        b[0x680..0x689].copy_from_slice(b"GDI32.dll");
        b[0x692..0x698].copy_from_slice(b"BitBlt");
        b
    }

    #[test]
    fn adds_an_import() {
        let mut b = synthetic_with_imports();
        let before = b.clone();
        let pe0 = Pe::parse(&b).unwrap();
        assert_eq!(Pe::imports(&b).unwrap(), vec![("GDI32.dll".to_string(), vec!["BitBlt".to_string(), "#5".to_string()])]);
        let expect_rva = pe0.next_section_rva();
        assert_eq!(expect_rva, 0x3000);
        let predicted = Pe::import_slots(&b, "CSFIT.DLL", &["fit_a", "fit_bb"], expect_rva).unwrap();
        let slots = Pe::add_import(&mut b, "CSFIT.DLL", &["fit_a", "fit_bb"]).unwrap();
        assert_eq!(slots, predicted, "the slots were predictable before the section existed");
        // The file still parses; the new section is last, read + write data.
        let pe = Pe::parse(&b).unwrap();
        let s = pe.sections.last().unwrap();
        assert_eq!((s.name.as_str(), s.va, s.flags), (IMPORT_SECTION_NAME, 0x3000, SECTION_DATA_READ_WRITE));
        // Directory 1 points at the new directory: the old descriptor, the new one and a null.
        assert_eq!(u32_at(&b, pe.opt_offset + 96 + 8).unwrap(), 0x3000);
        assert_eq!(u32_at(&b, pe.opt_offset + 96 + 12).unwrap(), 60);
        // The old descriptor is byte-equal in the copy, so its thunks are where they were.
        let raw = s.raw as usize;
        assert_eq!(&b[raw..raw + 20], &before[0x600..0x614]);
        assert!(b[raw + 40..raw + 60].iter().all(|&x| x == 0), "null descriptor");
        // Every name resolves.
        assert_eq!(
            Pe::imports(&b).unwrap(),
            vec![
                ("GDI32.dll".to_string(), vec!["BitBlt".to_string(), "#5".to_string()]),
                ("CSFIT.DLL".to_string(), vec!["fit_a".to_string(), "fit_bb".to_string()]),
            ]
        );
        // The slots are the new descriptor's address table, null-terminated, inside the section.
        let ft = u32_at(&b, raw + 20 + 16).unwrap();
        assert_eq!(slots, vec![pe.image_base + ft, pe.image_base + ft + 4]);
        assert_eq!(u32_at(&b, pe.rva_to_offset(ft + 8).unwrap()).unwrap(), 0);
        // Nothing before the new section changed but the headers.
        assert!((0x400..before.len()).all(|i| before[i] == b[i]));
        // A second time is refused.
        assert!(Pe::add_import(&mut b, "CSFIT.DLL", &["fit_a"]).is_err());
    }

    /// A second DLL added after the first (the mod layer): both resolve, the first one's slots
    /// stay where they were, and the old imports are untouched.
    #[test]
    fn adds_a_second_import_in_its_own_section() {
        let mut b = synthetic_with_imports();
        let first = Pe::add_import(&mut b, "CSFIT.DLL", &["fit_a", "fit_bb"]).unwrap();
        let before = b.clone();
        let second = Pe::add_import_in(&mut b, ".lncm", "injector.dll", &["InjectorVersion"]).unwrap();
        let pe = Pe::parse(&b).unwrap();
        let names: Vec<&str> = pe.sections.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["BEGTEXT", "DGROUP", IMPORT_SECTION_NAME, ".lncm"]);
        assert_eq!(
            Pe::imports(&b).unwrap(),
            vec![
                ("GDI32.dll".to_string(), vec!["BitBlt".to_string(), "#5".to_string()]),
                ("CSFIT.DLL".to_string(), vec!["fit_a".to_string(), "fit_bb".to_string()]),
                ("injector.dll".to_string(), vec!["InjectorVersion".to_string()]),
            ]
        );
        // The directory now has four entries: three DLLs and the null one.
        assert_eq!(u32_at(&b, pe.opt_offset + 96 + 12).unwrap(), 80);
        // The first DLL's descriptor was copied as it was, so its slots have not moved.
        let lnci = pe.sections.iter().find(|s| s.name == IMPORT_SECTION_NAME).unwrap();
        let lncm = pe.sections.iter().find(|s| s.name == ".lncm").unwrap();
        assert_eq!(&b[lncm.raw as usize + 20..lncm.raw as usize + 40], &before[lnci.raw as usize + 20..lnci.raw as usize + 40]);
        assert_eq!(first, Pe::import_slots(&synthetic_with_imports(), "CSFIT.DLL", &["fit_a", "fit_bb"], lnci.va).unwrap());
        assert_eq!(second.len(), 1);
        assert!(second[0] >= pe.image_base + lncm.va && second[0] < pe.image_base + lncm.va + lncm.vsize);
        // Everything before the new section is unchanged but the headers.
        assert!((0x400..before.len()).all(|i| before[i] == b[i]));
        // The same section name twice is refused.
        assert!(Pe::add_import_in(&mut b, ".lncm", "other.dll", &["f"]).is_err());
    }

    #[test]
    fn sets_the_stack_reserve() {
        let mut b = synthetic();
        let opt = 0x80 + 24;
        put_u32(&mut b, opt + 72, 0xc000);
        put_u32(&mut b, opt + 76, 0xc000);
        assert_eq!(Pe::stack_reserve(&b).unwrap(), 0xc000);
        Pe::set_stack_reserve(&mut b, 0x10_0000).unwrap();
        assert_eq!(Pe::stack_reserve(&b).unwrap(), 0x10_0000);
        assert_eq!(u32_at(&b, opt + 76).unwrap(), 0xc000, "the committed size is left alone");
        assert!(Pe::set_stack_reserve(&mut b, 0x1000).is_err(), "smaller than the commit is refused");
    }

    #[test]
    fn predicts_section_addresses() {
        let mut b = synthetic_with_imports();
        let pe = Pe::parse(&b).unwrap();
        let after = pe.section_rva_after(&[0x140]);
        Pe::append_section(&mut b, ".lnch", &[0u8; 0x140], SECTION_CODE_EXEC_READ).unwrap();
        assert_eq!(Pe::parse(&b).unwrap().next_section_rva(), after);
        let big = pe.section_rva_after(&[0x1001]);
        assert_eq!(big, 0x5000, "0x1001 bytes take two pages");
    }

    #[test]
    fn rejects_non_pe() {
        assert!(Pe::parse(b"hello").is_err());
        let mut b = synthetic();
        b[0x80] = b'X';
        assert!(Pe::parse(&b).is_err());
    }
}
