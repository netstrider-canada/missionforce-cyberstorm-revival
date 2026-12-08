//! Fit the nine Cybrid picture sets of a `CYBDATA1.RBX` with Revival's own code (design leg 19,
//! the Cybrid ring pictures), as the install step does, and report what it did: the manual proof
//! of `picture.rs` against a player's own archive, and the source of the per-edition pins.
//!
//! Usage: `fit_pictures <CYBDATA1.RBX> [<output>]`. Reads the archive (never writes it), checks
//! that every `DMGMIN` set in it (human and Cybrid) unpacks to its header's size, fits the nine
//! Cybrid sets, prints the input and output SHA-256 and sizes, and writes the fitted archive to
//! `<output>` when given.

use missionforce_cyberstorm_revival::{editions, picture, rbx};
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let input = PathBuf::from(args.next().expect("usage: fit_pictures <CYBDATA1.RBX> [<output>]"));
    let output = args.next().map(PathBuf::from);
    let bytes = std::fs::read(&input).expect("cannot read the archive");
    let archive = rbx::Archive::parse(&bytes).expect("not an RBX archive");
    let mut sets = 0;
    for e in archive.entries.iter().filter(|e| e.name.to_ascii_uppercase().starts_with("DMGMIN")) {
        let pkx = picture::pkx_read(&e.data).unwrap_or_else(|err| panic!("{}: {err}", e.name));
        let pics = picture::set_parse(&pkx.data).unwrap_or_else(|err| panic!("{}: {err}", e.name));
        println!("{:<13} {:>2} pictures, first {} x {}", e.name, pics.len(), pics[0].w, pics[0].h);
        sets += 1;
    }
    println!("{sets} DMGMIN sets unpack to their headers' sizes");
    let (fitted, changed) = picture::fit_cybdata1(&bytes).unwrap_or_else(|err| panic!("{err}"));
    println!("in   {} bytes sha256 {}", bytes.len(), editions::sha256_hex(&bytes));
    println!("out  {} bytes sha256 {} ({changed} sets fitted)", fitted.len(), editions::sha256_hex(&fitted));
    if let Some(o) = output {
        std::fs::write(&o, &fitted).expect("cannot write the output");
        println!("wrote {}", o.display());
    }
}
