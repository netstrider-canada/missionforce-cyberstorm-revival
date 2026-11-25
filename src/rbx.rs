//! The game's archive format (`.RBX`), read and written so that an unmodified archive is
//! reproduced byte for byte.
//!
//! Layout (little-endian, format facts from RBXIT's `unrbx.py` and `rbx.py`, confirmed on the
//! three CyberStorm data archives):
//!
//! - 4 magic bytes `9E 9A A9 0B`, then a `u32` entry count `n`;
//! - a directory of `n` 16-byte records: a 12-byte name (cp1252, padded with NUL bytes, no NUL
//!   needed when the name is 12 characters) and the `u32` absolute offset of its data block;
//!   the records are sorted by name;
//! - the data blocks, each a `u32` size followed by that many bytes, packed back to back right
//!   after the directory with no padding and no compression. Their order is NOT the directory
//!   order; keeping it is what makes a repacked archive comparable with the original.

#![forbid(unsafe_code)]

use crate::error::{Error, Result};

/// The four bytes every RBX archive starts with.
pub const MAGIC: [u8; 4] = [0x9E, 0x9A, 0xA9, 0x0B];

/// Longest name a directory record holds.
pub const NAME_LEN: usize = 12;

/// One file inside an archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The file name, without its NUL padding.
    pub name: String,
    /// The file's contents.
    pub data: Vec<u8>,
}

/// A whole archive: its entries in data-block order (the order they sit in the file).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Archive {
    /// Entries in data order, not name order.
    pub entries: Vec<Entry>,
}

/// The characters cp1252 assigns to bytes 0x80..=0x9F; `None` marks the five unassigned bytes.
const CP1252_HIGH: [Option<char>; 32] = [
    Some('\u{20AC}'), None, Some('\u{201A}'), Some('\u{0192}'), Some('\u{201E}'),
    Some('\u{2026}'), Some('\u{2020}'), Some('\u{2021}'), Some('\u{02C6}'), Some('\u{2030}'),
    Some('\u{0160}'), Some('\u{2039}'), Some('\u{0152}'), None, Some('\u{017D}'), None, None,
    Some('\u{2018}'), Some('\u{2019}'), Some('\u{201C}'), Some('\u{201D}'), Some('\u{2022}'),
    Some('\u{2013}'), Some('\u{2014}'), Some('\u{02DC}'), Some('\u{2122}'), Some('\u{0161}'),
    Some('\u{203A}'), Some('\u{0153}'), None, Some('\u{017E}'), Some('\u{0178}'),
];

/// Decode one cp1252 byte to its character, or `None` for the unassigned bytes.
fn cp1252_decode(b: u8) -> Option<char> {
    match b {
        0x80..=0x9F => CP1252_HIGH[usize::from(b - 0x80)],
        _ => Some(char::from(b)),
    }
}

/// Encode one character to its cp1252 byte, or `None` when cp1252 has no such character.
fn cp1252_encode(c: char) -> Option<u8> {
    let code = u32::from(c);
    if code < 0x80 || (0xA0..=0xFF).contains(&code) {
        return Some(code as u8);
    }
    CP1252_HIGH.iter().position(|&x| x == Some(c)).map(|i| 0x80 + i as u8)
}

/// Encode a name to its 12-byte directory form, failing when it is empty, too long, contains a
/// NUL or a character cp1252 cannot hold.
fn encode_name(name: &str) -> Result<[u8; NAME_LEN]> {
    let mut out = [0u8; NAME_LEN];
    let mut len = 0;
    for c in name.chars() {
        let b = cp1252_encode(c)
            .filter(|&b| b != 0)
            .ok_or_else(|| Error::Format(format!("archive name {name:?} has a character the archive cannot hold")))?;
        if len == NAME_LEN {
            return Err(Error::Format(format!("archive name {name:?} is longer than 12 characters")));
        }
        out[len] = b;
        len += 1;
    }
    if len == 0 {
        return Err(Error::Format("an archive entry has an empty name".into()));
    }
    Ok(out)
}

/// Read a little-endian `u32` at `at`, or fail naming `what` if the archive ends first.
fn u32_at(b: &[u8], at: usize, what: &str) -> Result<u32> {
    b.get(at..at + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| Error::Format(format!("the archive ends inside {what}")))
}

impl Archive {
    /// Parse an archive held in memory.
    ///
    /// Checks the magic bytes, that the directory and every data block lie inside the file,
    /// that no two blocks overlap, and that every name is valid cp1252 padded only with NUL
    /// bytes and unique. Entries come back in data-block order. Bytes not covered by the
    /// directory or a block (none exist in the game's archives) are not kept, so such an
    /// archive would not round-trip byte for byte.
    pub fn parse(bytes: &[u8]) -> Result<Archive> {
        if bytes.len() < 8 || bytes[0..4] != MAGIC {
            return Err(Error::Format("this is not an RBX archive (wrong first bytes)".into()));
        }
        let count = u32_at(bytes, 4, "the header")? as usize;
        let dir_end = count
            .checked_mul(16)
            .and_then(|n| n.checked_add(8))
            .filter(|&end| end <= bytes.len())
            .ok_or_else(|| Error::Format(format!("the archive claims {count} entries but is too short")))?;

        let mut records: Vec<(usize, String)> = Vec::with_capacity(count);
        for i in 0..count {
            let rec = &bytes[8 + 16 * i..8 + 16 * i + 16];
            let raw = &rec[..NAME_LEN];
            let used = raw.iter().position(|&b| b == 0).unwrap_or(NAME_LEN);
            if used == 0 || raw[used..].iter().any(|&b| b != 0) {
                return Err(Error::Format(format!("archive entry {i} has a malformed name")));
            }
            let name: String = raw[..used]
                .iter()
                .map(|&b| cp1252_decode(b))
                .collect::<Option<String>>()
                .ok_or_else(|| Error::Format(format!("archive entry {i} has a name that is not cp1252")))?;
            let offset = u32_at(rec, 12, "the directory")? as usize;
            records.push((offset, name));
        }

        {
            let mut names: Vec<&str> = records.iter().map(|(_, n)| n.as_str()).collect();
            names.sort_unstable();
            if let Some(w) = names.windows(2).find(|w| w[0] == w[1]) {
                return Err(Error::Format(format!("the archive holds {:?} twice", w[0])));
            }
        }

        records.sort_by_key(|(offset, _)| *offset);
        let mut entries = Vec::with_capacity(count);
        let mut next_free = dir_end;
        for (offset, name) in records {
            if offset < next_free {
                return Err(Error::Format(format!("the data of {name:?} overlaps another entry")));
            }
            let size = u32_at(bytes, offset, &format!("the size of {name:?}"))? as usize;
            let start = offset + 4;
            let end = start
                .checked_add(size)
                .filter(|&e| e <= bytes.len())
                .ok_or_else(|| Error::Format(format!("the data of {name:?} runs past the end of the archive")))?;
            entries.push(Entry { name, data: bytes[start..end].to_vec() });
            next_free = end;
        }
        Ok(Archive { entries })
    }

    /// Serialise the archive, reporting a problem instead of panicking.
    ///
    /// The directory is sorted by name (by Unicode code point, as RBXIT sorts); the data blocks
    /// are written back to back in `self.entries` order, starting right after the directory.
    /// Fails with [`Error::Format`] on a name that cannot be stored (empty, longer than 12
    /// cp1252 characters, or holding a character cp1252 lacks), on a duplicate name, or when the
    /// archive would pass 4 GB. For an archive returned unmodified by [`Archive::parse`] the
    /// output equals the input byte for byte.
    pub fn try_write(&self) -> Result<Vec<u8>> {
        let count = self.entries.len();
        let too_big = || Error::Format("the archive would be larger than 4 GB".into());
        let mut dir: Vec<(&str, [u8; NAME_LEN], u32)> = Vec::with_capacity(count);
        let mut offset = 8 + 16 * count;
        let mut total = offset;
        for e in &self.entries {
            let size = u32::try_from(e.data.len()).map_err(|_| too_big())?;
            dir.push((&e.name, encode_name(&e.name)?, u32::try_from(offset).map_err(|_| too_big())?));
            offset += 4 + size as usize;
            total = offset;
        }
        u32::try_from(count).map_err(|_| too_big())?;
        dir.sort_by(|a, b| a.0.cmp(b.0));
        if let Some(w) = dir.windows(2).find(|w| w[0].0 == w[1].0) {
            return Err(Error::Format(format!("the archive holds {:?} twice", w[0].0)));
        }

        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&(count as u32).to_le_bytes());
        for (_, name, off) in &dir {
            out.extend_from_slice(name);
            out.extend_from_slice(&off.to_le_bytes());
        }
        for e in &self.entries {
            out.extend_from_slice(&(e.data.len() as u32).to_le_bytes());
            out.extend_from_slice(&e.data);
        }
        Ok(out)
    }

    /// Serialise the archive, as [`Archive::try_write`] does (the contract's signature).
    ///
    /// # Panics
    ///
    /// Panics when [`Archive::try_write`] would fail: a name that cannot be stored, a duplicate
    /// name, or an archive over 4 GB. Entries that came from [`Archive::parse`] with only their
    /// data changed can fail only on size; use `try_write` where names come from elsewhere.
    pub fn write(&self) -> Vec<u8> {
        self.try_write().unwrap_or_else(|e| panic!("cannot write the archive: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_magic() {
        assert!(Archive::parse(&[0u8; 16]).is_err());
    }

    #[test]
    fn rejects_bad_names() {
        let a = Archive { entries: vec![Entry { name: "THIRTEENCHARS".into(), data: vec![] }] };
        assert!(a.try_write().is_err());
        let a = Archive { entries: vec![Entry { name: String::new(), data: vec![] }] };
        assert!(a.try_write().is_err());
        let a = Archive { entries: vec![Entry { name: "\u{4E2D}".into(), data: vec![] }] };
        assert!(a.try_write().is_err());
    }

    #[test]
    fn cp1252_round_trips() {
        for b in 1u8..=255 {
            if let Some(c) = cp1252_decode(b) {
                assert_eq!(cp1252_encode(c), Some(b));
            }
        }
    }
}
