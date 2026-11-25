//! Sierra's sound compression: IMA ADPCM, decoded exactly the way SoX's raw `ima` reader does it
//! when run as RBXIT's `wax421.py` runs it (`sox -t ima -N`).
//!
//! The facts, each proven by decoding every compressed sound in the three CyberStorm archives
//! and comparing the result byte for byte with the community patch's output (392 sounds,
//! 2026-11-17, `tools/audio-oracle.sh`):
//!
//! - **Nibble order: the LOW nibble of each byte is the first sample, the high nibble the
//!   second.** SoX's raw IMA reader takes the high nibble first by default; `-N` reverses that,
//!   which gives low first. (The format notes in `wax421.py` describe Sierra's data as IMA with
//!   reversed nibbles relative to SoX's default, not relative to the IMA standard.)
//! - **The step is applied by multiplication, not by the usual shift-and-add**:
//!   `diff = (step * (2 * magnitude + 1)) >> 3`, where `magnitude` is the low three bits of the
//!   nibble. This rounds differently from the textbook IMA decoder (which sums `step >> 3`,
//!   `step >> 2`, `step >> 1`, `step`), so the textbook decoder does not reproduce the patch.
//! - The predictor starts at 0 and the step index at 0, both are clamped (predictor to the
//!   16-bit range, index to 0..=88), and the standard 89-entry step table and 8-entry index
//!   table are used. Every input byte yields exactly two samples; there is no block structure,
//!   no header and nothing appended or dropped at the end.

#![forbid(unsafe_code)]

/// The standard IMA ADPCM step table (89 entries, 7 to 32767).
const STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408,
    449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066,
    2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630,
    9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794,
    32767,
];

/// The standard IMA ADPCM index adjustment, indexed by the nibble's magnitude (low three bits).
const INDEX_TABLE: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];

/// One channel's decoder state: the last output sample and the current step index.
#[derive(Clone, Copy, Default)]
struct State {
    /// The last sample produced (the predictor), always within the 16-bit range.
    predictor: i32,
    /// Index into [`STEP_TABLE`], always within 0..=88.
    index: i32,
}

impl State {
    /// Decode one 4-bit code (bit 3 is the sign, bits 0-2 the magnitude) and return the sample.
    fn step(&mut self, code: u8) -> i16 {
        let magnitude = i32::from(code & 7);
        let step = STEP_TABLE[self.index as usize];
        let diff = (step * (2 * magnitude + 1)) >> 3;
        let next = if code & 8 != 0 { self.predictor - diff } else { self.predictor + diff };
        self.predictor = next.clamp(i32::from(i16::MIN), i32::from(i16::MAX));
        self.index = (self.index + INDEX_TABLE[magnitude as usize]).clamp(0, 88);
        self.predictor as i16
    }
}

/// Decode a raw Sierra ADPCM payload to signed 16-bit samples.
///
/// * `payload` - the compressed bytes (the WAX file after its 30-byte header).
/// * `channels` - how many interleaved channels the data holds; `0` is treated as `1`.
///
/// Returns `2 * payload.len()` samples, interleaved by channel when `channels > 1`. Each channel
/// keeps its own predictor and step index, and consecutive nibbles (low nibble first) belong to
/// consecutive channels. Only mono data occurs in CyberStorm, so only the mono path has been
/// checked against SoX's output; the multi-channel layout is the IMA convention, unverified.
pub fn decode(payload: &[u8], channels: usize) -> Vec<i16> {
    let channels = channels.max(1);
    let mut states = vec![State::default(); channels];
    let mut out = Vec::with_capacity(payload.len() * 2);
    let mut channel = 0;
    for &byte in payload {
        for code in [byte & 0x0F, byte >> 4] {
            out.push(states[channel].step(code));
            channel += 1;
            if channel == channels {
                channel = 0;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A zero byte at the smallest step changes nothing: the step is too small to move.
    #[test]
    fn zero_codes_hold_at_the_start() {
        // Code 0: diff = 7 >> 3 = 0 at index 0, so the output stays at 0.
        assert_eq!(decode(&[0x00], 1), vec![0, 0]);
    }

    /// The low nibble comes out first.
    #[test]
    fn low_nibble_first() {
        // Low nibble 7 (max positive): diff = (7 * 15) >> 3 = 13. Then index 8, high nibble 0:
        // diff = (16 * 1) >> 3 = 2.
        assert_eq!(decode(&[0x07], 1), vec![13, 15]);
        assert_eq!(decode(&[0x70], 1), vec![0, 13]);
    }

    /// The predictor saturates instead of wrapping.
    #[test]
    fn clamps_at_full_scale() {
        let out = decode(&[0x77; 64], 1);
        assert_eq!(*out.last().unwrap(), i16::MAX);
        let out = decode(&[0xFF; 64], 1);
        assert_eq!(*out.last().unwrap(), i16::MIN);
    }
}
