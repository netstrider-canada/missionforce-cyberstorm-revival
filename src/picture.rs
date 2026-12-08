//! The game's packed picture sets, and the fitted Cybrid pictures for the battle's bottom bar
//! (design leg 19, "Cybrid ring pictures fitted to the 80 x 80 cell").
//!
//! Formats (facts from `docs/investigation/leg19j-bottom-bar-picture.md` section 1 and
//! `leg19k-picture-formats.md` sections 1.1 to 1.4, read from the 1.00 exe and the game's files):
//!
//! - **`PKX:` file**: `PKX:`, two constant dwords (copied from the original file), `u32` method
//!   `0x0e`, `u32` packed size (the bytes after this 24-byte header), `u32` unpacked size, then
//!   the method-0xe stream.
//! - **Method 0xe**: an LZ77 with 8-bit flag groups. First byte `b0`: when `b0 < 8` it is the
//!   tail-bit count and a `u16` group count follows (`0xffff` = a `u32` count follows); otherwise
//!   the tail-bit count is `b0 & 7` and the group count `(b0 >> 3) - 1`. Each group is a flag
//!   byte read from its top bit: 0 = one literal byte, 1 = a `u16` word `w`, copying
//!   `(w & 0xf) + 3` bytes from `(w >> 4) + 1` bytes back. After the groups, when the tail-bit
//!   count is not 0, one more flag byte handled for that many bits.
//! - **Method 1**: a byte run-length code over a whole `w x h` picture: control `c`, `n = c & 0x7f`;
//!   `n == 0` ends; `c & 0x80` repeats the next byte `n` times; else `n` literal bytes follow.
//!   Index 0 is transparent.
//! - **Picture set**: `u32 count`, then `count` 12-byte entries (`u32` offset of the picture's
//!   data counted from the entry's own first byte, `u16` width, `u16` height, `u8` 0, `u8`
//!   method, `u16` 0), then the pictures' data.
//!
//! The fit: a Cybrid's `DMGMIN` picture (one side view, six times, 42 x 61 to 116 x 71 and
//! 103 x 128) is scaled down (never up) into a 72 x 68 box with an integer area rule and placed in
//! an 80 x 80 cell, so every user of the set draws it as it draws a human Herc's picture. All
//! arithmetic is in integers, so every machine produces the same bytes.

#![forbid(unsafe_code)]

use crate::error::{Error, Result};
use crate::rbx;

/// The first four bytes of a `PKX:` file.
pub const PKX_MAGIC: [u8; 4] = *b"PKX:";
/// The `PKX:` packing method the picture sets use (method 0xe, the LZ77).
pub const PKX_METHOD_LZ: u32 = 0x0e;
/// Length of a `PKX:` header.
pub const PKX_HEADER_LEN: usize = 0x18;
/// The picture-data method of every `DMGMIN` picture (method 1, byte run-length).
pub const METHOD_RLE: u8 = 1;
/// The cell every human Herc's bottom-bar picture fills, and the fitted Cybrid's.
pub const CELL: usize = 80;
/// The box a Cybrid's picture is fitted into, and where the box sits in the cell.
pub const FIT_W: usize = 72;
/// See [`FIT_W`].
pub const FIT_H: usize = 68;
/// Left edge of the fit box inside the cell.
pub const FIT_LEFT: usize = 4;
/// Top edge of the fit box inside the cell (the ring is drawn 2 pixels lower than the picture).
pub const FIT_TOP: usize = 10;
/// A new pixel is opaque when at least this many percent of its source area is opaque.
pub const OPAQUE_PERCENT: u64 = 35;
/// How many pictures an original Cybrid set holds (one side view, six times).
pub const ORIGINAL_COUNT: usize = 6;
/// How many pictures a fitted set holds: six for the bottom bar and the target view, and six
/// recoloured for the Shields panel (patch Y4 draws pictures `count - 6` onward there).
pub const FITTED_COUNT: usize = 12;

/// Each Cybrid chassis (9 to 17) and the size of its original `DMGMIN` picture (leg 19j, section 1).
pub const CYBRID_SIZES: [(u8, u16, u16); 9] = [
    (9, 42, 61),
    (10, 75, 115),
    (11, 116, 71),
    (12, 113, 88),
    (13, 116, 68),
    (14, 78, 98),
    (15, 103, 120),
    (16, 107, 96),
    (17, 103, 128),
];

/// The archive entry name of a chassis's picture set (`DMGMIN09.BMX` for chassis 9).
pub fn dmgmin_name(chassis: u8) -> String {
    format!("DMGMIN{chassis:02}.BMX")
}

// ---------------------------------------------------------------------------------------------
// PKX container
// ---------------------------------------------------------------------------------------------

/// A `PKX:` file opened: its two constant header dwords, as bytes, and the unpacked contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pkx {
    /// The eight bytes at offset 4 (the meaning was not traced; every file read holds the same).
    pub constants: [u8; 8],
    /// The unpacked contents.
    pub data: Vec<u8>,
}

/// Read a little-endian `u16` at `at`, or fail naming `what`.
fn u16_at(b: &[u8], at: usize, what: &str) -> Result<u16> {
    b.get(at..at + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| Error::Format(format!("{what} ends early")))
}

/// Read a little-endian `u32` at `at`, or fail naming `what`.
fn u32_at(b: &[u8], at: usize, what: &str) -> Result<u32> {
    b.get(at..at + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| Error::Format(format!("{what} ends early")))
}

/// Unpack a `PKX:` file. Fails on a wrong magic, a method other than 0xe, a packed size that is
/// not the rest of the file, or a stream that does not unpack to exactly the header's size.
pub fn pkx_read(bytes: &[u8]) -> Result<Pkx> {
    if bytes.len() < PKX_HEADER_LEN || bytes[..4] != PKX_MAGIC {
        return Err(Error::Format("this is not a packed PKX: file".into()));
    }
    let method = u32_at(bytes, 0xc, "the PKX header")?;
    if method != PKX_METHOD_LZ {
        return Err(Error::Format(format!("the PKX file is packed with method {method:#x}, not 0xe")));
    }
    let packed = u32_at(bytes, 0x10, "the PKX header")? as usize;
    let unpacked = u32_at(bytes, 0x14, "the PKX header")? as usize;
    if packed != bytes.len() - PKX_HEADER_LEN {
        return Err(Error::Format(format!(
            "the PKX header says {packed} packed bytes but {} follow",
            bytes.len() - PKX_HEADER_LEN
        )));
    }
    let data = lz_decode(&bytes[PKX_HEADER_LEN..], unpacked)?;
    let mut constants = [0u8; 8];
    constants.copy_from_slice(&bytes[4..12]);
    Ok(Pkx { constants, data })
}

/// Write a `PKX:` file holding `data` packed with method 0xe, with the given header constants.
pub fn pkx_write(constants: &[u8; 8], data: &[u8]) -> Result<Vec<u8>> {
    let stream = lz_encode(data);
    let packed = u32::try_from(stream.len()).map_err(|_| Error::Format("the packed picture set is too large".into()))?;
    let unpacked = u32::try_from(data.len()).map_err(|_| Error::Format("the picture set is too large".into()))?;
    let mut out = Vec::with_capacity(PKX_HEADER_LEN + stream.len());
    out.extend_from_slice(&PKX_MAGIC);
    out.extend_from_slice(constants);
    out.extend_from_slice(&PKX_METHOD_LZ.to_le_bytes());
    out.extend_from_slice(&packed.to_le_bytes());
    out.extend_from_slice(&unpacked.to_le_bytes());
    out.extend_from_slice(&stream);
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// Method 0xe (LZ77 with flag groups)
// ---------------------------------------------------------------------------------------------

/// Decode a method-0xe stream that must unpack to exactly `expected` bytes. Fails on a stream
/// that ends early, a copy reaching before the start, or any other length.
pub fn lz_decode(src: &[u8], expected: usize) -> Result<Vec<u8>> {
    let short = || Error::Format("the packed picture data ends early".into());
    let mut out: Vec<u8> = Vec::with_capacity(expected);
    let b0 = *src.first().ok_or_else(short)?;
    let mut pos = 1;
    let (tail, mut groups) = if b0 < 8 {
        let g = u16_at(src, pos, "the packed picture data")?;
        pos += 2;
        if g == 0xffff {
            let g = u32_at(src, pos, "the packed picture data")?;
            pos += 4;
            (u32::from(b0), u64::from(g))
        } else {
            (u32::from(b0), u64::from(g))
        }
    } else {
        (u32::from(b0 & 7), u64::from((b0 >> 3) - 1))
    };
    let mut bits_left_tail = tail;
    loop {
        let bits = if groups > 0 {
            groups -= 1;
            8
        } else if bits_left_tail > 0 {
            let n = bits_left_tail;
            bits_left_tail = 0;
            n
        } else {
            break;
        };
        let mut flags = *src.get(pos).ok_or_else(short)?;
        pos += 1;
        for _ in 0..bits {
            if flags & 0x80 != 0 {
                let w = u16_at(src, pos, "the packed picture data")?;
                pos += 2;
                let back = usize::from(w >> 4) + 1;
                let len = usize::from(w & 0xf) + 3;
                if back > out.len() {
                    return Err(Error::Format("the packed picture data copies from before its start".into()));
                }
                for _ in 0..len {
                    let b = out[out.len() - back];
                    out.push(b);
                }
            } else {
                out.push(*src.get(pos).ok_or_else(short)?);
                pos += 1;
            }
            if out.len() > expected {
                return Err(Error::Format(format!("the packed picture data unpacks to more than {expected} bytes")));
            }
            flags <<= 1;
        }
    }
    if out.len() != expected {
        return Err(Error::Format(format!("the packed picture data unpacks to {} bytes, not {expected}", out.len())));
    }
    Ok(out)
}

/// Longest back reference method 0xe can express: 12 bits of distance, plus 1.
const LZ_WINDOW: usize = 4096;
/// Shortest and longest copy method 0xe can express.
const LZ_MIN: usize = 3;
/// See [`LZ_MIN`].
const LZ_MAX: usize = 18;

/// Encode `data` as a method-0xe stream (greedy: at each position the longest earlier match of
/// 3 to 18 bytes within 4096 bytes back, nearest first on a tie; otherwise a literal). The
/// header takes the short form when the group count allows it, else the long form.
pub fn lz_encode(data: &[u8]) -> Vec<u8> {
    // Tokens: (flag bit, bytes it adds to the stream).
    let mut tokens: Vec<(bool, [u8; 2], usize)> = Vec::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        let mut best_len = 0;
        let mut best_back = 0;
        let start = i.saturating_sub(LZ_WINDOW);
        let max = LZ_MAX.min(data.len() - i);
        if max >= LZ_MIN {
            for j in (start..i).rev() {
                let mut l = 0;
                while l < max && data[j + l] == data[i + l] {
                    l += 1;
                }
                if l > best_len {
                    best_len = l;
                    best_back = i - j;
                    if l == max {
                        break;
                    }
                }
            }
        }
        if best_len >= LZ_MIN {
            let w = (((best_back - 1) as u16) << 4) | ((best_len - LZ_MIN) as u16);
            tokens.push((true, w.to_le_bytes(), 2));
            i += best_len;
        } else {
            tokens.push((false, [data[i], 0], 1));
            i += 1;
        }
    }
    let groups = tokens.len() / 8;
    let tail = tokens.len() % 8;
    let mut out = Vec::with_capacity(data.len() + data.len() / 8 + 8);
    if groups + 1 <= 31 {
        out.push((((groups + 1) as u8) << 3) | tail as u8);
    } else {
        out.push(tail as u8);
        if groups < 0xffff {
            out.extend_from_slice(&(groups as u16).to_le_bytes());
        } else {
            out.extend_from_slice(&0xffffu16.to_le_bytes());
            out.extend_from_slice(&(groups as u32).to_le_bytes());
        }
    }
    for chunk in tokens.chunks(8) {
        let mut flags = 0u8;
        for (k, t) in chunk.iter().enumerate() {
            if t.0 {
                flags |= 0x80 >> k;
            }
        }
        out.push(flags);
        for t in chunk {
            out.extend_from_slice(&t.1[..t.2]);
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Method 1 (byte run-length)
// ---------------------------------------------------------------------------------------------

/// Decode method-1 data starting at `src[0]` into exactly `len` bytes. Returns the pixels and how
/// many source bytes were read (the end marker included).
pub fn rle_decode(src: &[u8], len: usize) -> Result<(Vec<u8>, usize)> {
    let short = || Error::Format("a picture's run-length data ends early".into());
    let mut out = Vec::with_capacity(len);
    let mut pos = 0;
    loop {
        let c = *src.get(pos).ok_or_else(short)?;
        pos += 1;
        let n = usize::from(c & 0x7f);
        if n == 0 {
            break;
        }
        if c & 0x80 != 0 {
            let v = *src.get(pos).ok_or_else(short)?;
            pos += 1;
            out.extend(std::iter::repeat_n(v, n));
        } else {
            out.extend_from_slice(src.get(pos..pos + n).ok_or_else(short)?);
            pos += n;
        }
        if out.len() > len {
            return Err(Error::Format(format!("a picture's run-length data holds more than {len} pixels")));
        }
    }
    if out.len() != len {
        return Err(Error::Format(format!("a picture's run-length data holds {} pixels, not {len}", out.len())));
    }
    Ok((out, pos))
}

/// Encode pixels as method-1 data: runs of 3 or more equal bytes as repeats, everything else as
/// literal stretches, each at most 127 bytes, ended with a 0 byte.
pub fn rle_encode(pixels: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixels.len() / 2 + 2);
    let mut lit: Vec<u8> = Vec::new();
    let flush = |out: &mut Vec<u8>, lit: &mut Vec<u8>| {
        for chunk in lit.chunks(127) {
            out.push(chunk.len() as u8);
            out.extend_from_slice(chunk);
        }
        lit.clear();
    };
    let mut i = 0;
    while i < pixels.len() {
        let v = pixels[i];
        let mut run = 1;
        while i + run < pixels.len() && pixels[i + run] == v && run < 127 {
            run += 1;
        }
        if run >= 3 {
            flush(&mut out, &mut lit);
            out.push(0x80 | run as u8);
            out.push(v);
            i += run;
        } else {
            lit.push(v);
            i += 1;
        }
    }
    flush(&mut out, &mut lit);
    out.push(0);
    out
}

// ---------------------------------------------------------------------------------------------
// The picture set
// ---------------------------------------------------------------------------------------------

/// One picture of a set, decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Width in pixels.
    pub w: u16,
    /// Height in pixels.
    pub h: u16,
    /// The entry's bytes 8 to 11 (byte 9 is the data's method).
    pub flags: [u8; 4],
    /// `w x h` palette indices, row by row (0 = transparent); empty when the method is not 1.
    pub pixels: Vec<u8>,
}

/// Parse an unpacked picture set. Every picture whose method byte is 1 is decoded; any other
/// method is refused (only method-1 sets are read here).
pub fn set_parse(set: &[u8]) -> Result<Vec<Picture>> {
    let count = u32_at(set, 0, "the picture set")? as usize;
    count
        .checked_mul(12)
        .and_then(|n| n.checked_add(4))
        .filter(|&end| end <= set.len())
        .ok_or_else(|| Error::Format(format!("the picture set claims {count} pictures but is too short")))?;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let e = 4 + 12 * i;
        let off = u32_at(set, e, "the picture set")? as usize;
        let w = u16_at(set, e + 4, "the picture set")?;
        let h = u16_at(set, e + 6, "the picture set")?;
        let mut flags = [0u8; 4];
        flags.copy_from_slice(&set[e + 8..e + 12]);
        if flags[1] != METHOD_RLE {
            return Err(Error::Format(format!("picture {i} of the set is stored with method {:#x}, not 1", flags[1])));
        }
        let data = e
            .checked_add(off)
            .and_then(|start| set.get(start..))
            .ok_or_else(|| Error::Format(format!("picture {i} of the set points past its end")))?;
        let (pixels, _) = rle_decode(data, usize::from(w) * usize::from(h))?;
        out.push(Picture { w, h, flags, pixels });
    }
    Ok(out)
}

/// Write a picture set: the count, the 12-byte entries, then each picture's method-1 data in
/// order (each entry's offset counted from that entry's own first byte).
pub fn set_write(pictures: &[Picture]) -> Result<Vec<u8>> {
    let count = pictures.len();
    let mut data: Vec<Vec<u8>> = Vec::with_capacity(count);
    for (i, p) in pictures.iter().enumerate() {
        if p.pixels.len() != usize::from(p.w) * usize::from(p.h) {
            return Err(Error::Format(format!("picture {i} has {} pixels, not {} x {}", p.pixels.len(), p.w, p.h)));
        }
        if p.flags[1] != METHOD_RLE {
            return Err(Error::Format(format!("picture {i} is not marked as method 1")));
        }
        data.push(rle_encode(&p.pixels));
    }
    let mut out = Vec::new();
    out.extend_from_slice(&(count as u32).to_le_bytes());
    let mut at = 4 + 12 * count;
    for (i, p) in pictures.iter().enumerate() {
        let entry = 4 + 12 * i;
        out.extend_from_slice(&((at - entry) as u32).to_le_bytes());
        out.extend_from_slice(&p.w.to_le_bytes());
        out.extend_from_slice(&p.h.to_le_bytes());
        out.extend_from_slice(&p.flags);
        at += data[i].len();
    }
    for d in &data {
        out.extend_from_slice(d);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// The fit
// ---------------------------------------------------------------------------------------------

/// Fit a `w x h` picture (`pixels` row by row, 0 = transparent) into an 80 x 80 cell, by the
/// design's rule: scale `s = min(1, 72 / w, 68 / h)`; new size `round(w * s) x round(h * s)` (at
/// least 1); with `s = 1` the pixels are copied unchanged; otherwise each new pixel covers the
/// source rectangle `[x / s, (x + 1) / s) x [y / s, (y + 1) / s)` and is opaque when at least
/// 35 % of that rectangle's area is opaque source (partial pixels counted by covered area),
/// taking the index with the largest covered area among the opaque source pixels (a tie goes to
/// the lower index). Placed with its left at `4 + (72 - nw) / 2` and top at `10 + (68 - nh) / 2`.
pub fn fit_cell(w: usize, h: usize, pixels: &[u8]) -> Result<Vec<u8>> {
    if w == 0 || h == 0 || pixels.len() != w * h {
        return Err(Error::Format(format!("a {w} x {h} picture with {} pixels cannot be fitted", pixels.len())));
    }
    // s = num / den, exactly.
    let (num, den) = if w <= FIT_W && h <= FIT_H {
        (1u64, 1u64)
    } else if (FIT_W * h) <= (FIT_H * w) {
        // 72 / w <= 68 / h: the width decides.
        (FIT_W as u64, w as u64)
    } else {
        (FIT_H as u64, h as u64)
    };
    // round(v * num / den), half up, at least 1.
    let scaled = |v: usize| -> usize { (((2 * v as u64 * num) + den) / (2 * den)).max(1) as usize };
    let (nw, nh) = if num == den { (w, h) } else { (scaled(w), scaled(h)) };
    let mut out = vec![0u8; nw * nh];
    if num == den {
        out.copy_from_slice(pixels);
    } else {
        // Coordinates in units of 1/num of a source pixel: new pixel x spans [x*den, (x+1)*den),
        // source pixel i spans [i*num, (i+1)*num). Areas are in units of 1/num^2.
        let overlap = |a0: u64, a1: u64, b0: u64, b1: u64| a1.min(b1).saturating_sub(a0.max(b0));
        let rect_area = den * den;
        let mut area = [0u64; 256];
        for y in 0..nh {
            let (y0, y1) = (y as u64 * den, (y as u64 + 1) * den);
            let sy0 = (y0 / num) as usize;
            let sy1 = (y1.div_ceil(num) as usize).min(h);
            for x in 0..nw {
                let (x0, x1) = (x as u64 * den, (x as u64 + 1) * den);
                let sx0 = (x0 / num) as usize;
                let sx1 = (x1.div_ceil(num) as usize).min(w);
                area.iter_mut().for_each(|a| *a = 0);
                let mut opaque = 0u64;
                for sy in sy0..sy1 {
                    let oy = overlap(y0, y1, sy as u64 * num, (sy as u64 + 1) * num);
                    if oy == 0 {
                        continue;
                    }
                    for sx in sx0..sx1 {
                        let v = pixels[sy * w + sx];
                        if v == 0 {
                            continue;
                        }
                        let ox = overlap(x0, x1, sx as u64 * num, (sx as u64 + 1) * num);
                        let a = ox * oy;
                        area[usize::from(v)] += a;
                        opaque += a;
                    }
                }
                if opaque * 100 >= OPAQUE_PERCENT * rect_area {
                    // Largest covered area; the first (lowest) index wins a tie.
                    let mut best = 0usize;
                    for (v, &a) in area.iter().enumerate().skip(1) {
                        if a > area[best] || (best == 0 && a > 0) {
                            best = v;
                        }
                    }
                    out[y * nw + x] = best as u8;
                }
            }
        }
    }
    let left = FIT_LEFT + (FIT_W - nw) / 2;
    let top = FIT_TOP + (FIT_H - nh) / 2;
    let mut cell = vec![0u8; CELL * CELL];
    for y in 0..nh {
        cell[(top + y) * CELL + left..(top + y) * CELL + left + nw].copy_from_slice(&out[y * nw..(y + 1) * nw]);
    }
    Ok(cell)
}

/// What [`fit_set_cell`] found in one picture set file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetFit {
    /// The set already holds twelve 80 x 80 pictures (a fitted set with its Shields pictures):
    /// left alone.
    AlreadyFitted,
    /// The fitted 80 x 80 cell (`CELL * CELL` palette indices) and the original's header
    /// constants, to be written by [`write_fitted_set`].
    Cell { constants: [u8; 8], cell: Vec<u8> },
}

/// Read one Cybrid chassis's `DMGMIN` file (a `PKX:` file) and fit its picture: it must unpack to
/// its header's size and hold six equal method-1 pictures of the size leg 19j lists for
/// `chassis`, or twelve 80 x 80 pictures (already fitted, left alone). Anything else, a set of
/// six 80 x 80 pictures included, is refused naming the file.
pub fn fit_set_cell(chassis: u8, file: &[u8]) -> Result<SetFit> {
    let name = dmgmin_name(chassis);
    let (_, w, h) = *CYBRID_SIZES
        .iter()
        .find(|c| c.0 == chassis)
        .ok_or_else(|| Error::Unsupported(format!("chassis {chassis} is not a Cybrid")))?;
    let pkx = pkx_read(file).map_err(|e| Error::Format(format!("{name}: {e}")))?;
    let pics = set_parse(&pkx.data).map_err(|e| Error::Format(format!("{name}: {e}")))?;
    let cell = CELL as u16;
    if pics.len() == FITTED_COUNT && pics.iter().all(|p| p.w == cell && p.h == cell) {
        return Ok(SetFit::AlreadyFitted);
    }
    let first = pics.first().ok_or_else(|| Error::Format(format!("{name} holds no pictures")))?;
    if pics.len() != ORIGINAL_COUNT || pics.iter().any(|p| p != first) {
        return Err(Error::Format(format!("{name} is not six equal pictures")));
    }
    if (first.w, first.h) != (w, h) || first.flags != [0, METHOD_RLE, 0, 0] {
        return Err(Error::Format(format!(
            "{name} holds {} x {} pictures, not the {w} x {h} this edition's game has",
            first.w, first.h
        )));
    }
    let fitted = fit_cell(usize::from(w), usize::from(h), &first.pixels)?;
    Ok(SetFit::Cell { constants: pkx.constants, cell: fitted })
}

/// The fitted set file: twelve 80 x 80 pictures, 0 to 5 the fitted `cell` (the bottom bar and the
/// target view) and 6 to 11 the same cell with every index passed through `shield` (the Shields
/// panel, which patch Y4 points at pictures `count - 6` onward), entry bytes 8 to 11 as
/// `0, 1, 0, 0`, in a `PKX:` file with the original's header `constants`.
pub fn write_fitted_set(constants: &[u8; 8], cell: &[u8], shield: &[u8; 256]) -> Result<Vec<u8>> {
    let c = CELL as u16;
    let bar = Picture { w: c, h: c, flags: [0, METHOD_RLE, 0, 0], pixels: cell.to_vec() };
    let panel = Picture { pixels: cell.iter().map(|&v| shield[usize::from(v)]).collect(), ..bar.clone() };
    let mut pics = vec![bar; ORIGINAL_COUNT];
    pics.extend(std::iter::repeat_n(panel, ORIGINAL_COUNT));
    pkx_write(constants, &set_write(&pics)?)
}

/// The battle palette: `SIMGUI.PLX`, 256 entries of four bytes (red, green, blue, 0).
pub const PALETTE_NAME: &str = "SIMGUI.PLX";

/// The brightness of palette entry `i` (integer luma, 299 R + 587 G + 114 B).
fn luma(palette: &[u8], i: u8) -> u32 {
    let k = 4 * usize::from(i);
    299 * u32::from(palette[k]) + 587 * u32::from(palette[k + 1]) + 114 * u32::from(palette[k + 2])
}

/// `indices` ordered dark to light by `palette` (a tie goes to the lower index).
pub fn dark_to_light(palette: &[u8], indices: &[u8]) -> Vec<u8> {
    let mut v: Vec<u8> = indices.to_vec();
    v.sort_unstable();
    v.dedup();
    v.sort_by_key(|&i| (luma(palette, i), i));
    v
}

/// The Shields-panel recolour (design leg 19, "Green Shields panel pictures"): the Cybrid
/// pictures' own indices `cybrid` and the indices `human` the human sets use in their Shields
/// pictures, each ordered dark to light, are mapped evenly, the k-th of n Cybrid indices taking the
/// human index at `round(k * (m - 1) / (n - 1))` (half up; one human index takes them all). Index 0
/// stays 0 (transparent); an index in neither list maps to itself.
pub fn shield_map(cybrid: &[u8], human: &[u8]) -> [u8; 256] {
    let mut map = [0u8; 256];
    for (i, m) in map.iter_mut().enumerate() {
        *m = i as u8;
    }
    let (n, m) = (cybrid.len(), human.len());
    if m == 0 {
        return map;
    }
    for (k, &c) in cybrid.iter().enumerate() {
        let j = if n <= 1 { 0 } else { (2 * k * (m - 1) + (n - 1)) / (2 * (n - 1)) };
        if c != 0 {
            map[usize::from(c)] = human[j.min(m - 1)];
        }
    }
    map
}

/// Fit the nine Cybrid picture sets inside a `CYBDATA1.RBX` archive: each becomes twelve 80 x 80
/// pictures ([`write_fitted_set`]), the Shields pictures recoloured from the human sets'
/// (`DMGMIN01` to `08`, pictures 6 to 11) indices ordered by the battle palette ([`PALETTE_NAME`]).
/// Every other entry's bytes and the entry order are unchanged. Fails, naming the file, on a
/// missing or malformed set, a missing palette, or human sets whose Shields pictures hold no
/// opaque index; returns the new archive and how many sets were changed (0 when all nine were
/// already fitted).
pub fn fit_cybdata1(archive: &[u8]) -> Result<(Vec<u8>, usize)> {
    let mut a = rbx::Archive::parse(archive)?;
    let find = |a: &rbx::Archive, name: &str| -> Result<usize> {
        a.entries
            .iter()
            .position(|e| e.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| Error::Format(format!("{name} is missing from CYBDATA1.RBX")))
    };
    let mut cells: Vec<(usize, [u8; 8], Vec<u8>)> = Vec::new();
    for &(chassis, _, _) in &CYBRID_SIZES {
        let i = find(&a, &dmgmin_name(chassis))?;
        if let SetFit::Cell { constants, cell } = fit_set_cell(chassis, &a.entries[i].data)? {
            cells.push((i, constants, cell));
        }
    }
    if cells.is_empty() {
        return Ok((a.try_write()?, 0));
    }
    let palette = &a.entries[find(&a, PALETTE_NAME)?].data;
    if palette.len() != 1024 {
        return Err(Error::Format(format!("{PALETTE_NAME} is {} bytes, not 1024", palette.len())));
    }
    let mut human: Vec<u8> = Vec::new();
    for chassis in 1..=8u8 {
        let name = dmgmin_name(chassis);
        let pkx = pkx_read(&a.entries[find(&a, &name)?].data).map_err(|e| Error::Format(format!("{name}: {e}")))?;
        let pics = set_parse(&pkx.data).map_err(|e| Error::Format(format!("{name}: {e}")))?;
        for p in pics.iter().skip(ORIGINAL_COUNT).take(ORIGINAL_COUNT) {
            human.extend(p.pixels.iter().copied().filter(|&v| v != 0));
            human.sort_unstable();
            human.dedup();
        }
    }
    if human.is_empty() {
        return Err(Error::Format("DMGMIN01.BMX to DMGMIN08.BMX hold no Shields picture colours".into()));
    }
    let human = dark_to_light(palette, &human);
    let mut own: Vec<u8> = cells.iter().flat_map(|c| c.2.iter().copied()).filter(|&v| v != 0).collect();
    own.sort_unstable();
    own.dedup();
    let map = shield_map(&dark_to_light(palette, &own), &human);
    let changed = cells.len();
    for (i, constants, cell) in cells {
        a.entries[i].data = write_fitted_set(&constants, &cell, &map)?;
    }
    Ok((a.try_write()?, changed))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A deterministic pseudo-random byte stream for the codec round trips.
    fn noise(n: usize, seed: u32) -> Vec<u8> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                (x >> 16) as u8
            })
            .collect()
    }

    /// Data mixing runs, repeats and noise, as picture sets have.
    fn mixed(n: usize) -> Vec<u8> {
        let mut v = Vec::new();
        let r = noise(n, 7);
        let mut i = 0;
        while v.len() < n {
            match r[i % r.len()] % 3 {
                0 => v.extend(std::iter::repeat_n(r[(i + 1) % r.len()] % 4, usize::from(r[(i + 2) % r.len()] % 40))),
                1 => v.extend_from_slice(&r[i % r.len()..(i % r.len() + 9).min(r.len())]),
                _ => {
                    let k = v.len().min(30);
                    let start = v.len() - k;
                    v.extend_from_within(start..);
                }
            }
            i += 3;
        }
        v.truncate(n);
        v
    }

    #[test]
    fn lz_round_trips() {
        for (n, data) in [(0, vec![]), (1, vec![5]), (7, noise(7, 1)), (8, noise(8, 2)), (100, mixed(100)), (20_000, mixed(20_000)), (5000, noise(5000, 3)), (9000, vec![0; 9000])] {
            let enc = lz_encode(&data);
            assert_eq!(lz_decode(&enc, n).unwrap(), data, "length {n}");
        }
        // Repetitive data really uses back references.
        assert!(lz_encode(&vec![0; 9000]).len() < 2000);
    }

    #[test]
    fn lz_header_short_and_long_forms() {
        // 30 groups (240 tokens) fit the short form: first byte (31 << 3) | tail.
        let d = noise(243, 9);
        let enc = lz_encode(&d);
        assert_eq!(enc[0], (31 << 3) | 3);
        assert_eq!(lz_decode(&enc, d.len()).unwrap(), d);
        // 31 groups need the long form: first byte = tail, then a u16 count.
        let d = noise(250, 9);
        let enc = lz_encode(&d);
        assert_eq!(enc[0], 2);
        assert_eq!(u16::from_le_bytes([enc[1], enc[2]]), 31);
        assert_eq!(lz_decode(&enc, d.len()).unwrap(), d);
        // The 32-bit count form, written by hand: two groups of eight literals, no tail.
        let mut s = vec![0u8, 0xff, 0xff, 2, 0, 0, 0];
        s.push(0);
        s.extend_from_slice(b"abcdefgh");
        s.push(0x40); // second bit is a copy
        s.push(b'i');
        s.extend_from_slice(&((8u16) << 4).to_le_bytes()); // 3 bytes from 9 back: "abc"
        s.extend_from_slice(b"jklmno");
        assert_eq!(lz_decode(&s, 18).unwrap(), b"abcdefghiabcjklmno");
        // A short form by hand with a tail: one group, two tail bits.
        let s = [(2 << 3) | 2, 0, b'a', b'b', b'c', b'd', b'e', b'f', b'g', b'h', 0x40, b'x', 0x10, 0x00];
        assert_eq!(lz_decode(&s, 12).unwrap(), b"abcdefghxhxh");
    }

    #[test]
    fn lz_refuses_bad_streams() {
        let enc = lz_encode(&noise(100, 4));
        assert!(lz_decode(&enc, 99).is_err(), "longer than expected");
        assert!(lz_decode(&enc, 101).is_err(), "shorter than expected");
        assert!(lz_decode(&enc[..enc.len() - 1], 100).is_err(), "cut short");
        // A copy before the start.
        assert!(lz_decode(&[(2 << 3), 0x80, 0x00, 0x00], 3).is_err());
    }

    #[test]
    fn rle_round_trips() {
        for data in [vec![], vec![0; 6400], noise(300, 5), mixed(9000), vec![1, 1, 2, 2, 2, 3]] {
            let enc = rle_encode(&data);
            assert_eq!(*enc.last().unwrap(), 0);
            let (dec, used) = rle_decode(&enc, data.len()).unwrap();
            assert_eq!(dec, data);
            assert_eq!(used, enc.len());
        }
        assert!(rle_decode(&rle_encode(&[1, 2, 3]), 4).is_err());
        assert!(rle_decode(&[0x83], 3).is_err());
    }

    #[test]
    fn pkx_round_trips_and_checks_its_header() {
        let c = [0x66, 0x19, 0x01, 0x10, 0xcf, 0xba, 0xae, 0x9b];
        let data = mixed(3000);
        let f = pkx_write(&c, &data).unwrap();
        assert_eq!(&f[..4], b"PKX:");
        assert_eq!(&f[4..12], &c);
        assert_eq!(u32::from_le_bytes(f[12..16].try_into().unwrap()), 0xe);
        assert_eq!(u32::from_le_bytes(f[16..20].try_into().unwrap()) as usize, f.len() - 24);
        assert_eq!(u32::from_le_bytes(f[20..24].try_into().unwrap()), 3000);
        assert_eq!(pkx_read(&f).unwrap(), Pkx { constants: c, data });
        let mut bad = f.clone();
        bad[0x14] ^= 1;
        assert!(pkx_read(&bad).is_err(), "wrong unpacked size");
        let mut bad = f.clone();
        bad[0xc] = 1;
        assert!(pkx_read(&bad).is_err(), "wrong method");
        assert!(pkx_read(&f[..f.len() - 1]).is_err(), "packed size disagrees");
    }

    #[test]
    fn set_layout() {
        let a = Picture { w: 2, h: 3, flags: [0, 1, 0, 0], pixels: vec![0, 1, 2, 3, 4, 5] };
        let b = Picture { w: 1, h: 1, flags: [0, 1, 0, 0], pixels: vec![9] };
        let s = set_write(&[a.clone(), b.clone()]).unwrap();
        assert_eq!(u32::from_le_bytes(s[0..4].try_into().unwrap()), 2);
        // Entry 0 at 4: its data right after the two entries, offset counted from the entry.
        assert_eq!(u32::from_le_bytes(s[4..8].try_into().unwrap()), 24);
        assert_eq!(&s[8..16], &[2, 0, 3, 0, 0, 1, 0, 0]);
        let a_len = rle_encode(&a.pixels).len();
        assert_eq!(u32::from_le_bytes(s[16..20].try_into().unwrap()) as usize, 28 + a_len - 16);
        assert_eq!(set_parse(&s).unwrap(), vec![a, b]);
    }

    /// A set file of `count` copies of one `w x h` picture.
    fn cybrid_file(w: u16, h: u16, pixels: Vec<u8>, count: usize) -> Vec<u8> {
        let p = Picture { w, h, flags: [0, 1, 0, 0], pixels };
        let set = set_write(&vec![p; count]).unwrap();
        pkx_write(&[0x66, 0x19, 0x01, 0x10, 0xcf, 0xba, 0xae, 0x9b], &set).unwrap()
    }

    /// The bounding box (x0, y0, x1, y1 inclusive) of the opaque pixels of an 80 x 80 cell.
    fn bbox(cell: &[u8]) -> (usize, usize, usize, usize) {
        let (mut x0, mut y0, mut x1, mut y1) = (CELL, CELL, 0, 0);
        for y in 0..CELL {
            for x in 0..CELL {
                if cell[y * CELL + x] != 0 {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
            }
        }
        (x0, y0, x1, y1)
    }

    #[test]
    fn fit_of_a_wide_block() {
        // 116 x 68 (the Arachnus's size): s = 72/116, new size 72 x 42, at (4, 23).
        let cell = fit_cell(116, 68, &vec![17; 116 * 68]).unwrap();
        assert_eq!(bbox(&cell), (4, 23, 75, 64));
        assert!(cell.iter().all(|&v| v == 0 || v == 17));
        assert_eq!(cell.iter().filter(|&&v| v != 0).count(), 72 * 42);
    }

    #[test]
    fn a_small_picture_is_copied_unchanged() {
        // 42 x 61 (the Verminius): never enlarged; placed at (4 + 15, 10 + 3).
        let px = noise(42 * 61, 11);
        let cell = fit_cell(42, 61, &px).unwrap();
        for y in 0..61 {
            assert_eq!(&cell[(13 + y) * CELL + 19..(13 + y) * CELL + 61], &px[y * 42..(y + 1) * 42]);
        }
        let outside = (0..CELL * CELL).filter(|&i| !((13..74).contains(&(i / CELL)) && (19..61).contains(&(i % CELL)))).all(|i| cell[i] == 0);
        assert!(outside);
    }

    #[test]
    fn fit_of_a_tall_block() {
        // 103 x 128 (the Nihilus): s = 68/128, new size round(54.72) = 55 x 68, at (4 + 8, 10).
        let cell = fit_cell(103, 128, &vec![18; 103 * 128]).unwrap();
        assert_eq!(bbox(&cell), (12, 10, 66, 77));
    }

    #[test]
    fn the_35_percent_rule_on_a_thin_line() {
        // A 1-pixel horizontal line in a 144 x 68 picture: s = 1/2, so each new pixel covers
        // 2 x 2 source pixels and the line is half of that (50 %, kept) ...
        let mut px = vec![0u8; 144 * 68];
        px[20 * 144..21 * 144].fill(19);
        let cell = fit_cell(144, 68, &px).unwrap();
        let row: Vec<u8> = (0..CELL).map(|x| cell[(10 + 17 + 10) * CELL + x]).collect();
        assert_eq!(row.iter().filter(|&&v| v == 19).count(), 72, "{row:?}");
        // ... while in a 288 x 68 picture (s = 1/4) it is a quarter (25 %, dropped).
        let mut px = vec![0u8; 288 * 68];
        px[20 * 288..21 * 288].fill(19);
        assert!(fit_cell(288, 68, &px).unwrap().iter().all(|&v| v == 0));
        // The index with the larger area wins; on a tie the lower index.
        let mut px = vec![0u8; 144 * 68];
        px[20 * 144..21 * 144].fill(20);
        px[21 * 144..22 * 144].fill(16);
        let cell = fit_cell(144, 68, &px).unwrap();
        assert!(cell.iter().filter(|&&v| v != 0).all(|&v| v == 16));
    }

    /// The identity recolour with 17 taking 240, for the layout tests.
    fn test_map() -> [u8; 256] {
        let mut m = shield_map(&[], &[]);
        m[17] = 240;
        m
    }

    #[test]
    fn a_set_file_is_fitted_into_twelve_pictures_and_refused_when_wrong() {
        let f = cybrid_file(116, 68, vec![17; 116 * 68], 6);
        let SetFit::Cell { constants, cell } = fit_set_cell(13, &f).unwrap() else { panic!("not fitted") };
        assert_eq!(&constants[..], &f[4..12]);
        let out = write_fitted_set(&constants, &cell, &test_map()).unwrap();
        let pics = set_parse(&pkx_read(&out).unwrap().data).unwrap();
        assert_eq!(pics.len(), 12);
        assert!(pics.iter().all(|p| p.w == 80 && p.h == 80 && p.flags == [0, 1, 0, 0]));
        assert!(pics[..6].iter().all(|p| *p == pics[0]) && pics[6..].iter().all(|p| *p == pics[6]));
        assert_eq!(pics[0].pixels, cell);
        // Pictures 6 to 11: the same cell, every 17 made 240, transparent kept.
        assert!(pics[6].pixels.iter().zip(&cell).all(|(&a, &b)| (b == 0 && a == 0) || (b == 17 && a == 240)));
        assert_eq!(&out[4..12], &f[4..12]);
        // Twelve 80 x 80: already fitted, left alone.
        assert_eq!(fit_set_cell(13, &out).unwrap(), SetFit::AlreadyFitted);
        // Six 80 x 80 (the earlier 0.3.1 build) is not taken as fitted: refused, so the install
        // fits it again from the pristine copy.
        let six = cybrid_file(80, 80, cell.clone(), 6);
        let e = fit_set_cell(13, &six).unwrap_err().to_string();
        assert!(e.contains("DMGMIN13.BMX") && e.contains("80 x 80"), "{e}");
        // Not six pictures, not equal, or the wrong size: refused, naming the file.
        let e = fit_set_cell(13, &cybrid_file(116, 68, vec![17; 116 * 68], 5)).unwrap_err().to_string();
        assert!(e.contains("DMGMIN13.BMX") && e.contains("six equal"), "{e}");
        let a = Picture { w: 116, h: 68, flags: [0, 1, 0, 0], pixels: vec![17; 116 * 68] };
        let mut b = a.clone();
        b.pixels[5] = 18;
        let set = set_write(&[a.clone(), a.clone(), a.clone(), a.clone(), a, b]).unwrap();
        let f2 = pkx_write(&[0; 8], &set).unwrap();
        assert!(fit_set_cell(13, &f2).unwrap_err().to_string().contains("six equal"));
        let e = fit_set_cell(9, &f).unwrap_err().to_string();
        assert!(e.contains("DMGMIN09.BMX") && e.contains("42 x 61"), "{e}");
        assert!(fit_set_cell(1, &f).is_err(), "not a Cybrid");
    }

    /// A palette where index i has grey level `levels[i]` (others black).
    fn palette(levels: &[(u8, u8)]) -> Vec<u8> {
        let mut p = vec![0u8; 1024];
        for &(i, l) in levels {
            p[4 * usize::from(i)..4 * usize::from(i) + 3].fill(l);
        }
        p
    }

    #[test]
    fn the_shield_recolour_with_one_and_several_human_indices() {
        // Cybrid indices 16 (light) to 20 (dark); dark to light is 20, 19, 18, 17, 16.
        let pal = palette(&[(16, 236), (17, 217), (18, 207), (19, 192), (20, 175), (236, 143), (237, 116), (238, 94), (239, 79), (240, 73), (241, 62), (242, 55), (243, 45), (244, 40), (245, 30)]);
        let own = dark_to_light(&pal, &[16, 17, 18, 19, 20]);
        assert_eq!(own, vec![20, 19, 18, 17, 16]);
        // One human index: every opaque Cybrid pixel takes it.
        let m = shield_map(&own, &[236]);
        assert!([16, 17, 18, 19, 20].iter().all(|&i| m[i] == 236));
        assert_eq!((m[0], m[21]), (0, 21));
        // Ten human indices, dark to light 245 .. 236: spread evenly, ends to ends.
        let human = dark_to_light(&pal, &(236..=245).collect::<Vec<u8>>());
        assert_eq!(human, (236..=245).rev().collect::<Vec<u8>>());
        let m = shield_map(&own, &human);
        assert_eq!([m[20], m[19], m[18], m[17], m[16]], [245, 243, 240, 238, 236]);
    }

    /// A human set: six 80 x 80 pictures in index 9, then six Shields pictures in `shield`.
    fn human_file(shield: &[u8]) -> Vec<u8> {
        let mut pics = vec![Picture { w: 80, h: 80, flags: [0, 1, 0, 0], pixels: vec![9; 6400] }; 6];
        for k in 0..6 {
            let mut px = vec![0u8; 6400];
            for (i, v) in px.iter_mut().enumerate().take(600) {
                *v = shield[(i + k) % shield.len()];
            }
            pics.push(Picture { w: 80, h: 80, flags: [0, 1, 0, 0], pixels: px });
        }
        pkx_write(&[0; 8], &set_write(&pics).unwrap()).unwrap()
    }

    /// An archive with the nine Cybrid sets (index 16 and 20), eight human sets and the palette.
    fn test_archive(human_shield: &[u8]) -> rbx::Archive {
        let mut entries = vec![rbx::Entry { name: "OTHER.BIN".into(), data: b"other".to_vec() }];
        for &(c, w, h) in &CYBRID_SIZES {
            let n = usize::from(w) * usize::from(h);
            let px: Vec<u8> = (0..n).map(|i| if i % 3 == 0 { 20 } else { 16 }).collect();
            entries.push(rbx::Entry { name: dmgmin_name(c), data: cybrid_file(w, h, px, 6) });
        }
        for c in 1..=8 {
            entries.push(rbx::Entry { name: dmgmin_name(c), data: human_file(human_shield) });
        }
        entries.push(rbx::Entry { name: PALETTE_NAME.into(), data: palette(&[(16, 236), (20, 175), (236, 143), (245, 30)]) });
        rbx::Archive { entries }
    }

    #[test]
    fn an_archive_is_fitted_with_every_other_entry_unchanged() {
        let a = test_archive(&[236, 245]);
        let (out, n) = fit_cybdata1(&a.write()).unwrap();
        assert_eq!(n, 9);
        let b = rbx::Archive::parse(&out).unwrap();
        assert_eq!(b.entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), a.entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>());
        for i in (0..b.entries.len()).filter(|&i| !(1..=9).contains(&i)) {
            assert_eq!(b.entries[i], a.entries[i], "{}", a.entries[i].name);
        }
        // The Shields pictures: 20 (dark) took 245 (dark), 16 (light) took 236 (light).
        let pics = set_parse(&pkx_read(&b.entries[5].data).unwrap().data).unwrap();
        assert_eq!(pics.len(), 12);
        let used: std::collections::BTreeSet<u8> = pics[6].pixels.iter().copied().collect();
        assert_eq!(used.into_iter().collect::<Vec<_>>(), vec![0, 236, 245]);
        assert!(pics[0].pixels.iter().zip(&pics[6].pixels).all(|(&a, &b)| (a, b) == (0, 0) || (a, b) == (16, 236) || (a, b) == (20, 245)));
        // A second pass changes nothing.
        let (again, n) = fit_cybdata1(&out).unwrap();
        assert_eq!((again, n), (out, 0));
        // A missing set or palette is refused by name; human Shields pictures with no colour too.
        let mut c = a.clone();
        c.entries.retain(|e| e.name != "DMGMIN15.BMX");
        assert!(fit_cybdata1(&c.write()).unwrap_err().to_string().contains("DMGMIN15.BMX"));
        let mut c = a.clone();
        c.entries.retain(|e| e.name != PALETTE_NAME);
        assert!(fit_cybdata1(&c.write()).unwrap_err().to_string().contains(PALETTE_NAME));
        let e = fit_cybdata1(&test_archive(&[0]).write()).unwrap_err().to_string();
        assert!(e.contains("DMGMIN01.BMX") && e.contains("Shields"), "{e}");
    }
}
