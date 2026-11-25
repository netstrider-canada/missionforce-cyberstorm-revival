//! The game's sound container (`.WAX`) and the audio fix that turns its compressed sounds into
//! plain 16-bit PCM, reproducing RBXIT's `wax421.py` byte for byte.
//!
//! Layout (little-endian, 30 bytes, then the sound data with no pad byte):
//!
//! | offset | size | field |
//! |---|---|---|
//! | 0 | 4 | `"WAX:"` |
//! | 4 | 4 | kind: 1 = PCM, 4 = Sierra ADPCM |
//! | 8 | 4 | data size: PCM bytes the sound decodes to |
//! | 12 | 2 | format tag (always 1) |
//! | 14 | 2 | channels |
//! | 16 | 4 | sample rate |
//! | 20 | 4 | average bytes per second |
//! | 24 | 2 | block align |
//! | 26 | 2 | bits per sample |
//! | 28 | 2 | `"da"` (a WAV `"data"` tag cut short) |
//!
//! Some compressed sounds' headers claim 8 bits per sample (and so a block align of 1 and half
//! the true data size); the rewrite recomputes those fields rather than trusting them.

#![forbid(unsafe_code)]

use crate::adpcm;
use crate::error::{Error, Result};

/// Length of a WAX header; the sound data starts right after it.
pub const HEADER_LEN: usize = 30;

/// Kind value of an uncompressed (16- or 8-bit PCM) sound.
pub const KIND_PCM: u32 = 1;

/// Kind value of a Sierra ADPCM compressed sound.
pub const KIND_ADPCM: u32 = 4;

/// The fields of a WAX header that the audio fix reads or rewrites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// 1 = PCM, 4 = Sierra ADPCM.
    pub kind: u32,
    /// Bytes of PCM the sound holds (or decodes to).
    pub data_size: u32,
    /// Channel count as the header states it.
    pub channels: u16,
    /// Samples per second.
    pub rate: u32,
    /// Average bytes per second.
    pub avg: u32,
    /// Bytes per sample frame.
    pub block_align: u16,
    /// Bits per sample.
    pub bits: u16,
}

/// Read a little-endian `u16` at `at` (the caller has checked the length).
fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

/// Read a little-endian `u32` at `at` (the caller has checked the length).
fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// Parse a WAX file's header.
///
/// Returns the header and the sound data that follows it. Fails with [`Error::Format`] when the
/// file is shorter than a header or does not start with `"WAX:"`.
pub fn parse_header(bytes: &[u8]) -> Result<(Header, &[u8])> {
    if bytes.len() < HEADER_LEN {
        return Err(Error::Format(format!(
            "a sound file is {} bytes, shorter than its 30-byte header",
            bytes.len()
        )));
    }
    if &bytes[0..4] != b"WAX:" {
        return Err(Error::Format("a sound file does not start with WAX:".into()));
    }
    let header = Header {
        kind: u32_at(bytes, 4),
        data_size: u32_at(bytes, 8),
        channels: u16_at(bytes, 14),
        rate: u32_at(bytes, 16),
        avg: u32_at(bytes, 20),
        block_align: u16_at(bytes, 24),
        bits: u16_at(bytes, 26),
    };
    Ok((header, &bytes[HEADER_LEN..]))
}

/// Convert a WAX sound to uncompressed 16-bit PCM, exactly as the community audio fix does.
///
/// * Kind 1 (already PCM): the input is returned unchanged.
/// * Kind 4 (Sierra ADPCM): the data is decoded with [`adpcm::decode`] using the header's
///   channel count, and a new header is written: kind 1, data size = decoded bytes, format tag
///   1, the same channels and rate, block align = 2 x channels, average = rate x block align,
///   16 bits, and the original last two header bytes (`"da"`) kept as they were.
/// * Any other kind: [`Error::Unsupported`] (the community fix skips such files; none occur).
///
/// The channel count is the header's. `wax421.py` re-reads the count SoX settled on before the
/// final decode, but every compressed sound in CyberStorm is mono and says so, so that path
/// never changes anything here. A header claiming zero channels is decoded as mono.
pub fn to_pcm(bytes: &[u8]) -> Result<Vec<u8>> {
    let (header, payload) = parse_header(bytes)?;
    match header.kind {
        KIND_PCM => Ok(bytes.to_vec()),
        KIND_ADPCM => {
            let channels = header.channels.max(1);
            let samples = adpcm::decode(payload, usize::from(channels));
            let data_size = u32::try_from(samples.len() * 2).map_err(|_| {
                Error::Format("a sound decodes to more than 4 GB of audio".into())
            })?;
            let block_align = 2 * channels;
            let mut out = Vec::with_capacity(HEADER_LEN + samples.len() * 2);
            out.extend_from_slice(b"WAX:");
            out.extend_from_slice(&KIND_PCM.to_le_bytes());
            out.extend_from_slice(&data_size.to_le_bytes());
            out.extend_from_slice(&1u16.to_le_bytes());
            out.extend_from_slice(&channels.to_le_bytes());
            out.extend_from_slice(&header.rate.to_le_bytes());
            out.extend_from_slice(&header.rate.wrapping_mul(u32::from(block_align)).to_le_bytes());
            out.extend_from_slice(&block_align.to_le_bytes());
            out.extend_from_slice(&16u16.to_le_bytes());
            out.extend_from_slice(&bytes[28..30]);
            for s in samples {
                out.extend_from_slice(&s.to_le_bytes());
            }
            Ok(out)
        }
        other => Err(Error::Unsupported(format!("sound kind {other} (only 1 and 4 are known)"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a header with the given kind, data size, channels and bits.
    fn header(kind: u32, size: u32, channels: u16, bits: u16) -> Vec<u8> {
        let mut h = b"WAX:".to_vec();
        h.extend_from_slice(&kind.to_le_bytes());
        h.extend_from_slice(&size.to_le_bytes());
        h.extend_from_slice(&1u16.to_le_bytes());
        h.extend_from_slice(&channels.to_le_bytes());
        h.extend_from_slice(&22050u32.to_le_bytes());
        h.extend_from_slice(&22050u32.to_le_bytes());
        h.extend_from_slice(&1u16.to_le_bytes());
        h.extend_from_slice(&bits.to_le_bytes());
        h.extend_from_slice(b"da");
        h
    }

    #[test]
    fn pcm_is_left_alone() {
        let mut f = header(1, 4, 1, 16);
        f.extend_from_slice(&[1, 2, 3, 4]);
        assert_eq!(to_pcm(&f).unwrap(), f);
    }

    #[test]
    fn adpcm_header_is_rewritten() {
        // A header that lies about 8 bits, as many of the game's do.
        let mut f = header(4, 3, 1, 8);
        f.extend_from_slice(&[0x07, 0x00, 0x00]);
        let out = to_pcm(&f).unwrap();
        let (h, data) = parse_header(&out).unwrap();
        assert_eq!(h, Header { kind: 1, data_size: 12, channels: 1, rate: 22050, avg: 44100,
                               block_align: 2, bits: 16 });
        assert_eq!(data.len(), 12);
        assert_eq!(&out[28..30], b"da");
    }

    #[test]
    fn rejects_short_and_foreign_files() {
        assert!(parse_header(b"WAX:").is_err());
        assert!(parse_header(&[0u8; 40]).is_err());
        assert!(matches!(to_pcm(&header(7, 0, 1, 16)), Err(Error::Unsupported(_))));
    }
}
