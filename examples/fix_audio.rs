//! Apply the audio fix to one RBX archive, the check `tools/audio-oracle.sh` runs against the
//! community patch's output.
//!
//! Usage: `fix_audio <input.RBX> <output.RBX>` to convert, or `fix_audio --roundtrip
//! <input.RBX>` to check that parsing and rewriting an unmodified archive gives back the same
//! bytes (exit status 1 if not).
//!
//! Every entry whose WAX header says kind 4 (Sierra ADPCM) is decoded to 16-bit PCM with
//! `wax::to_pcm`; every other entry (kind-1 sounds, non-sound files) is copied unchanged. The
//! archive is repacked in its original data order. A count of entries by kind and the time
//! spent decoding are printed to standard error.
//!
//! It uses the crate's library, like any other caller would.

#![forbid(unsafe_code)]

use missionforce_cyberstorm_revival::{rbx, wax};

use std::time::{Duration, Instant};

/// Read the input archive, convert its compressed sounds, write the output archive.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == "--roundtrip" {
        let input = std::fs::read(&args[2])?;
        let same = rbx::Archive::parse(&input)?.try_write()? == input;
        eprintln!("{}: round trip {}", args[2], if same { "identical" } else { "DIFFERS" });
        std::process::exit(if same { 0 } else { 1 });
    }
    if args.len() != 3 {
        return Err("usage: fix_audio <input.RBX> <output.RBX>".into());
    }
    let input = std::fs::read(&args[1])?;
    let mut archive = rbx::Archive::parse(&input)?;
    let (mut kind4, mut kind1, mut other) = (0usize, 0usize, 0usize);
    let mut decode_time = Duration::ZERO;
    for entry in &mut archive.entries {
        match wax::parse_header(&entry.data) {
            Ok((h, _)) if h.kind == wax::KIND_ADPCM => {
                let start = Instant::now();
                entry.data = wax::to_pcm(&entry.data)?;
                decode_time += start.elapsed();
                kind4 += 1;
            }
            Ok((h, _)) if h.kind == wax::KIND_PCM => kind1 += 1,
            _ => other += 1,
        }
    }
    std::fs::write(&args[2], archive.try_write()?)?;
    eprintln!(
        "{}: {} entries, kind 4: {kind4}, kind 1: {kind1}, other: {other}, decode {:.3} s",
        args[1],
        archive.entries.len(),
        decode_time.as_secs_f64()
    );
    Ok(())
}
