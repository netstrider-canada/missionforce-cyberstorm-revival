//! The RBX/WAX audio pipeline on synthetic data: an archive the test builds itself, and sounds
//! the test encodes itself. No byte of the game is used; the byte-for-byte check against the
//! real archives is `tools/audio-oracle.sh`, run against the player's own game files.
//!
//! It uses the crate's library, like any other caller would.

#![forbid(unsafe_code)]

use missionforce_cyberstorm_revival::{adpcm, rbx, wax};

use rbx::{Archive, Entry};

/// The IMA step table, repeated here so the encoder is independent of the decoder's copy.
const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408,
    449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066,
    2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630,
    9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794,
    32767,
];

/// The IMA index adjustment table.
const INDEX: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];

/// A reference IMA ADPCM encoder: for each sample it picks the 4-bit code whose reconstruction
/// (SoX's `(step * (2m + 1)) >> 3`) lands nearest the target, then tracks the decoder's state.
/// Returns one code per sample, in sample order.
fn encode_codes(samples: &[i16]) -> Vec<u8> {
    let (mut pred, mut index) = (0i32, 0i32);
    samples
        .iter()
        .map(|&s| {
            let step = STEPS[index as usize];
            let best = (0u8..16)
                .min_by_key(|&c| {
                    let d = (step * (2 * i32::from(c & 7) + 1)) >> 3;
                    let p = if c & 8 != 0 { pred - d } else { pred + d };
                    (p.clamp(-32768, 32767) - i32::from(s)).abs()
                })
                .unwrap();
            let d = (step * (2 * i32::from(best & 7) + 1)) >> 3;
            pred = (if best & 8 != 0 { pred - d } else { pred + d }).clamp(-32768, 32767);
            index = (index + INDEX[usize::from(best & 7)]).clamp(0, 88);
            best
        })
        .collect()
}

/// Pack codes two to a byte with the first code in the given nibble.
fn pack(codes: &[u8], first_in_low: bool) -> Vec<u8> {
    codes
        .chunks(2)
        .map(|p| {
            let (a, b) = (p[0], *p.get(1).unwrap_or(&0));
            if first_in_low { a | (b << 4) } else { (a << 4) | b }
        })
        .collect()
}

/// A slow 16-bit ramp up and back down, the test signal.
fn ramp() -> Vec<i16> {
    (0..4000).map(|i: i32| (if i < 2000 { i * 12 } else { (4000 - i) * 12 }) as i16).collect()
}

/// Largest absolute difference between two equal-length sample runs.
fn max_error(a: &[i16], b: &[i16]) -> i32 {
    a.iter().zip(b).map(|(&x, &y)| (i32::from(x) - i32::from(y)).abs()).max().unwrap()
}

#[test]
fn adpcm_decodes_a_ramp_within_ima_error() {
    let signal = ramp();
    let payload = pack(&encode_codes(&signal), true);
    let decoded = adpcm::decode(&payload, 1);
    assert_eq!(decoded.len(), signal.len());
    // After the first few samples (the step adapts up from 7), the reconstruction tracks a
    // slope of 12 per sample to within one step size, which for this signal stays small.
    let err = max_error(&decoded[64..], &signal[64..]);
    assert!(err <= 32, "ramp decoded with error {err}");
}

#[test]
fn adpcm_high_nibble_first_is_the_wrong_order() {
    // Negative control: the same codes packed high nibble first must NOT decode to the ramp.
    let signal = ramp();
    let payload = pack(&encode_codes(&signal), false);
    let err = max_error(&adpcm::decode(&payload, 1)[64..], &signal[64..]);
    assert!(err > 1000, "wrong nibble order still decoded, error {err}");
}

#[test]
fn adpcm_stereo_keeps_a_state_per_channel() {
    // Left is the ramp, right is silence; interleave the codes sample by sample.
    let left = ramp();
    let right = vec![0i16; left.len()];
    let (lc, rc) = (encode_codes(&left), encode_codes(&right));
    let codes: Vec<u8> = lc.iter().zip(&rc).flat_map(|(&l, &r)| [l, r]).collect();
    let out = adpcm::decode(&pack(&codes, true), 2);
    let l: Vec<i16> = out.iter().step_by(2).copied().collect();
    let r: Vec<i16> = out.iter().skip(1).step_by(2).copied().collect();
    assert!(max_error(&l[64..], &left[64..]) <= 32);
    assert!(r.iter().all(|&s| s.abs() <= 8));
}

/// Build a WAX file with the given kind, header fields and data.
fn wax_file(kind: u32, size: u32, channels: u16, block_align: u16, bits: u16, data: &[u8]) -> Vec<u8> {
    let mut f = b"WAX:".to_vec();
    f.extend_from_slice(&kind.to_le_bytes());
    f.extend_from_slice(&size.to_le_bytes());
    f.extend_from_slice(&1u16.to_le_bytes());
    f.extend_from_slice(&channels.to_le_bytes());
    f.extend_from_slice(&22050u32.to_le_bytes());
    f.extend_from_slice(&(22050 * u32::from(block_align)).to_le_bytes());
    f.extend_from_slice(&block_align.to_le_bytes());
    f.extend_from_slice(&bits.to_le_bytes());
    f.extend_from_slice(b"da");
    f.extend_from_slice(data);
    f
}

/// A synthetic archive: two compressed sounds (one with an 8-bit lying header), a PCM sound and
/// a non-sound file, in a data order that is not name order.
fn sample_archive() -> Archive {
    let adpcm_payload = pack(&encode_codes(&ramp()), true);
    let n = adpcm_payload.len() as u32;
    Archive {
        entries: vec![
            Entry { name: "ZETA.WAX".into(), data: wax_file(4, 4 * n, 1, 2, 16, &adpcm_payload) },
            Entry { name: "ALPHA.WAX".into(), data: wax_file(4, 2 * n, 1, 1, 8, &adpcm_payload) },
            Entry { name: "PCM.WAX".into(), data: wax_file(1, 4, 1, 2, 16, &[1, 0, 2, 0]) },
            Entry { name: "MAP.DAT".into(), data: b"not a sound".to_vec() },
            Entry { name: "EXACTLY12.CH".into(), data: Vec::new() },
        ],
    }
}

#[test]
fn rbx_round_trips_byte_for_byte() {
    let archive = sample_archive();
    let bytes = archive.write();
    let parsed = Archive::parse(&bytes).unwrap();
    assert_eq!(parsed, archive, "entries come back in data order");
    assert_eq!(parsed.write(), bytes, "an unmodified archive is reproduced exactly");
}

#[test]
fn rbx_directory_is_sorted_and_data_is_not() {
    let bytes = sample_archive().write();
    assert_eq!(&bytes[0..4], &rbx::MAGIC);
    assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 5);
    let names: Vec<&[u8]> = (0..5).map(|i| &bytes[8 + 16 * i..8 + 16 * i + 12]).collect();
    assert_eq!(names[0], b"ALPHA.WAX\0\0\0");
    assert_eq!(names[1], b"EXACTLY12.CH", "a 12-character name carries no NUL");
    assert_eq!(names[4], b"ZETA.WAX\0\0\0\0");
    // ZETA.WAX was first in data order, so its block sits right after the directory.
    let zeta_offset = u32::from_le_bytes(bytes[8 + 16 * 4 + 12..8 + 16 * 5].try_into().unwrap());
    assert_eq!(zeta_offset as usize, 8 + 16 * 5);
}

#[test]
fn rbx_rejects_damaged_archives() {
    let bytes = sample_archive().write();
    assert!(Archive::parse(&bytes[..bytes.len() - 1]).is_err(), "truncated last block");
    assert!(Archive::parse(&bytes[..50]).is_err(), "truncated directory");
    let mut overlap = bytes.clone();
    overlap[8 + 12..8 + 16].copy_from_slice(&(8u32 + 16 * 5).to_le_bytes());
    assert!(Archive::parse(&overlap).is_err(), "two entries share one block");
    let mut dup = bytes.clone();
    dup[8 + 16..8 + 16 + 12].copy_from_slice(b"ALPHA.WAX\0\0\0");
    assert!(Archive::parse(&dup).is_err(), "duplicate name");
}

#[test]
fn audio_fix_converts_only_compressed_sounds() {
    let mut archive = sample_archive();
    let before = archive.clone();
    for e in &mut archive.entries {
        if matches!(wax::parse_header(&e.data), Ok((h, _)) if h.kind == wax::KIND_ADPCM) {
            e.data = wax::to_pcm(&e.data).unwrap();
        }
    }
    let n = (before.entries[0].data.len() - wax::HEADER_LEN) as u32;
    for i in [0, 1] {
        let (h, pcm) = wax::parse_header(&archive.entries[i].data).unwrap();
        assert_eq!((h.kind, h.data_size, h.channels, h.bits), (1, 4 * n, 1, 16));
        assert_eq!((h.block_align, h.avg), (2, 44100));
        assert_eq!(pcm.len() as u32, 4 * n, "two 16-bit samples per input byte, nothing added");
    }
    assert_eq!(archive.entries[0].data, archive.entries[1].data, "the lying header is corrected");
    assert_eq!(archive.entries[2..], before.entries[2..], "PCM and other files are untouched");
    let repacked = Archive::parse(&archive.write()).unwrap();
    assert_eq!(repacked, archive);
}
