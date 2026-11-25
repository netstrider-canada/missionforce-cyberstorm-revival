//! WAV to OGG: encodes interleaved 16-bit PCM to Ogg Vorbis through the C shim
//! `src/wav2ogg.c`, which `build.rs` compiles and links statically together with the vendored
//! libogg 1.3.6 and libvorbis 1.3.7 (see `vendor/VENDORED.md`).
//!
//! Used by the install pipeline to turn the CD's ripped music tracks into the `TrackNN.ogg`
//! files ogg-winmm (WINMX.DLL) plays in place of the CD.

use crate::error::{Error, Result};
use std::ffi::{c_int, c_long, c_void};

/// The C write callback type: `int (*)(const void* data, size_t len, void* ctx)`.
type WriteFn = unsafe extern "C" fn(data: *const c_void, len: usize, ctx: *mut c_void) -> c_int;

unsafe extern "C" {
    /// Declared in `src/wav2ogg.c`; see that file for the return codes.
    fn wav2ogg_encode(
        pcm: *const i16,
        frames: usize,
        channels: c_int,
        rate: c_long,
        quality: f32,
        write: WriteFn,
        ctx: *mut c_void,
    ) -> c_int;
}

/// Write callback: appends `len` bytes at `data` to the `Vec<u8>` behind `ctx`. Returns 0.
unsafe extern "C" fn append(data: *const c_void, len: usize, ctx: *mut c_void) -> c_int {
    if len == 0 {
        return 0;
    }
    // SAFETY: ctx is the &mut Vec<u8> passed by `encode` below, alive for the whole call, and
    // data/len describe an ogg_page buffer libogg owns for the duration of this callback.
    unsafe {
        let out = &mut *(ctx as *mut Vec<u8>);
        out.extend_from_slice(std::slice::from_raw_parts(data as *const u8, len));
    }
    0
}

/// Encode interleaved signed 16-bit PCM (`pcm.len()` must be a multiple of `channels`) to an
/// Ogg Vorbis file in memory.
///
/// * `channels` - 1 or 2 for the CD's tracks (the encoder accepts up to 255).
/// * `rate` - sample rate in Hz; 44100 for CD audio.
/// * `quality` - libvorbis VBR quality, -0.1 to 1.0.
///
/// Returns the complete `.ogg` file, or an error naming what the encoder refused.
pub fn encode(pcm: &[i16], channels: u16, rate: u32, quality: f32) -> Result<Vec<u8>> {
    if channels == 0 || pcm.len() % channels as usize != 0 {
        return Err(Error::Format(format!(
            "{} samples do not divide into {channels} channels",
            pcm.len()
        )));
    }
    if !(-0.1..=1.0).contains(&quality) {
        return Err(Error::Unsupported(format!("Vorbis quality {quality} (allowed -0.1 to 1.0)")));
    }
    let frames = pcm.len() / channels as usize;
    // Ogg Vorbis at q0.5 is roughly a tenth of the PCM size; reserve that to avoid regrowth.
    let mut out: Vec<u8> = Vec::with_capacity(pcm.len() / 5 + 4096);
    // SAFETY: pcm points at frames*channels valid i16s; `append` only touches `out`, which
    // outlives the call; the shim does not keep either pointer after it returns.
    let rc = unsafe {
        wav2ogg_encode(
            pcm.as_ptr(),
            frames,
            channels as c_int,
            rate as c_long,
            quality,
            append,
            &mut out as *mut Vec<u8> as *mut c_void,
        )
    };
    match rc {
        0 => Ok(out),
        -1 => Err(Error::Format("bad arguments to the Vorbis encoder".into())),
        -2 => Err(Error::Unsupported(format!(
            "Vorbis encoding of {channels} channel(s) at {rate} Hz, quality {quality}"
        ))),
        n => Err(Error::Format(format!("the Vorbis encoder failed (code {n})"))),
    }
}

/// Convert little-endian 16-bit PCM bytes (as ripped from the CD, or a WAV's data chunk) to
/// samples. A trailing odd byte is ignored.
pub fn samples_from_le_bytes(bytes: &[u8]) -> Vec<i16> {
    bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_a_sine_to_ogg() {
        let rate = 44100u32;
        let pcm: Vec<i16> = (0..rate as usize)
            .flat_map(|i| {
                let v = ((i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 12000.0)
                    as i16;
                [v, v]
            })
            .collect();
        let ogg = encode(&pcm, 2, rate, 0.5).unwrap();
        assert_eq!(&ogg[..4], b"OggS");
        assert!(ogg.windows(6).any(|w| w == b"vorbis"));
    }

    #[test]
    fn rejects_ragged_input() {
        assert!(encode(&[1, 2, 3], 2, 44100, 0.5).is_err());
    }
}
