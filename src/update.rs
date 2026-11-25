//! Sierra's official 1.1 update, applied inside Revival (design leg 7, section 2.3).
//!
//! The update arrives as Sierra's `CSTORM11.EXE`, which is a zip holding `cspat11.exe`, an
//! RTPatch self-applying patcher whose patch data sits after the program, at
//! [`OVERLAY_OFFSET`]. Revival never runs that program. It reads the patch data with the
//! vendored rtptool library (MIT, `vendor/rtptool`), rebuilds every updated file in memory from
//! the 1.00 disc's files, and accepts the result only when every file's size and SHA-256 equal
//! [`UPDATE_OUTPUTS`], measured from Sierra's own patcher (the design's appendix). Every stage
//! refuses rather than guesses: the archive, the patcher inside it, the patch data, the record
//! list, each input and each output are all checked against recorded fingerprints.
//!
//! No byte of Sierra's file is in this repository: the player's Revival downloads it (see
//! `fetch.rs`) or the player points at their own copy.

use crate::editions::sha256_hex;
use crate::error::{Error, Result};
use std::io::{Cursor, Read};

/// Where Revival downloads the update from (the Internet Archive's item `CSTORM11_EXE`).
pub const UPDATE_URL: &str = "https://archive.org/download/CSTORM11_EXE/CSTORM11.EXE";
/// The update file's size in bytes.
pub const UPDATE_SIZE: u64 = 1_514_600;
/// The update file's SHA-256 (matches the Archive's published md5 and sha1 too).
pub const UPDATE_SHA256: &str = "31535714508f04002fe8f8d0268fb6f17483f2aa723ade34a8caff9b48ad2c30";
/// The file name Revival keeps it under, in `%LOCALAPPDATA%\CyberStormRevival\downloads\`.
pub const UPDATE_FILE_NAME: &str = "CSTORM11.EXE";
/// The patcher inside the zip, which carries the patch data.
pub const PATCHER_NAME: &str = "cspat11.exe";
/// The patcher's size in bytes.
pub const PATCHER_SIZE: usize = 1_550_458;
/// The patcher's SHA-256.
pub const PATCHER_SHA256: &str = "947fd755898ec014fd2940a015f9e04ea926dc037e7673e4180724555d64d83b";
/// Where the patch data starts inside the patcher (fixed, and checked by [`OVERLAY_SHA256`]).
pub const OVERLAY_OFFSET: usize = 0x23c00;
/// The patch data's size in bytes.
pub const OVERLAY_SIZE: usize = 1_404_026;
/// The patch data's SHA-256.
pub const OVERLAY_SHA256: &str = "07d8f4f1e37fd45a30979c775be9bf662e836c53ac0d814ccf24cfd0b524be2a";
/// The RTPatch format version of the patch data.
pub const RTPATCH_VERSION: u16 = 0x0140;
/// The folder, inside `pristine\`, that holds the updated files as a second untouched layer.
pub const LAYER: &str = "update-1.10";

/// How the update produces a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Rebuilt from the 1.00 file of the same name.
    Modify,
    /// A new file, stored whole in the patch data.
    Add,
}

/// One file the update produces: its path relative to the game folder, how it is made, its
/// size and SHA-256 (from Sierra's own patcher), and whether Revival keeps it.
#[derive(Clone, Copy, Debug)]
pub struct Output {
    pub path: &'static str,
    pub kind: Kind,
    pub size: u64,
    pub sha256: &'static str,
    /// `false` only for `SIGSINST.EXE`, an installer for an online service that closed long ago:
    /// it is never decoded or written.
    pub keep: bool,
}

const fn out(path: &'static str, kind: Kind, size: u64, sha256: &'static str) -> Output {
    Output { path, kind, size, sha256, keep: true }
}

/// Every file the update produces, measured from three runs of Sierra's patcher on 2026-11-18
/// (design leg 7, appendix). The patch data's record order is not assumed.
pub const UPDATE_OUTPUTS: [Output; 27] = [
    out("CSTORM.EXE", Kind::Modify, 736_256, "ce1ce2b9d5dec874b800f7b9f0e2d6dd7a25634fdd0186e7b7e3639117eb67bc"),
    out("CWARSDLL.DLL", Kind::Modify, 327_680, "723f7417fbca5478259b5ad82fe1a3bdb5ebad8ac0d04e01022e352b1cce290b"),
    out("CYBDATA1.RBX", Kind::Modify, 4_764_886, "9d1f0dd01b8a957e71b65bca22057cd76afc3d7111002e58f2b4114970712538"),
    out("CSTORM.INI", Kind::Add, 635, "35edbab9ab11b6a93fc399ac7cbb6ac52cd5ea4b19bb4c2ef99ca17bdaef7600"),
    out("PATCH.DOC", Kind::Add, 34_816, "9f4f02c5eb39518112d5cec08175394eb9c30a0572d72063ea282f1a7e4012e5"),
    out("PATCH.TXT", Kind::Add, 22_426, "20b54a5c75a234f729e59f1b181aa4d9c639901c6b8a801ef032eb4f9bce3b5e"),
    out("README.WRI", Kind::Add, 7_168, "a86221f0fe44f480fe076a22822cde1c0f0626f89826947a2f5fe43cf412a265"),
    out("SEQUEL.ART", Kind::Add, 70_415, "f9ea00c1aaa507f87cc5612d0645bd807689d9d1cdc22a7a5f0bfafdaed6e65f"),
    Output {
        path: "SIGSINST.EXE",
        kind: Kind::Add,
        size: 1_138_688,
        sha256: "b6ca8b8fab5b5e667c21f92fa40c68bc4407094b19554441794fda41adf5fc33",
        keep: false,
    },
    out("DOC\\ARMOR.TXT", Kind::Add, 4_644, "ba5128c78a94fce810268714d4518860f87c98d854e1e383ca27982a8c89bc16"),
    out("DOC\\BATTERY.TXT", Kind::Add, 2_559, "b98b04f9359447f4fdf8a0d7a538dd82e62d5f97ea9e39d98317f0070601f735"),
    out("DOC\\CHASSIS.TXT", Kind::Add, 1_755, "3600a611067a79cb97f36509a773cd1d5aa2c9bbad49f6c9dcc8e44b411b9d95"),
    out("DOC\\CHEAT.TXT", Kind::Add, 11_403, "54db553eb49090258e7ff2e6469862a54c421648f60da96e10a6851e6f0d40d2"),
    out("DOC\\CYBBUILD.TXT", Kind::Add, 10_235, "634a85d8a04737751ecaf69a4e130d84df5fca03e0bd9b4cbf6011853ee33f37"),
    out("DOC\\CYBHERC.TXT", Kind::Add, 28_599, "b42010dd0d4fe06ca5f5ce6fdbfc38913312546c37e6e5c5738aef7fcd2278c0"),
    out("DOC\\DRIVE.TXT", Kind::Add, 2_683, "ddf31805c8bfeaf7fa0f27579d4ed997383f571fe58649c664b73fc9583013b6"),
    out("DOC\\INTERNAL.TXT", Kind::Add, 8_866, "5d02fd3d7126651e243edb7fa49bab891aede96a9318435601d9c44bd15d04c2"),
    out("DOC\\KALI.TXT", Kind::Add, 2_620, "7da93384ff084a4d04d0166756deb4ce4262f58040617df172d88cc99aedc935"),
    out("DOC\\LIFE.TXT", Kind::Add, 1_906, "9b182fc2a1794315bee6e20f0f7dde9414d1b7311e73d0cdf42f53f0b66e3cdc"),
    out("DOC\\LIMBS.TXT", Kind::Add, 1_620, "b206a31bb72d87ce8f4e0cfb04fab8d053bfd9460246cdfc2caad2945e11cbe0"),
    out("DOC\\REACTOR.TXT", Kind::Add, 2_179, "e40efe502de732d1b2c29e80a95412a87448cd04151b3b6e53ba0a86f25c1712"),
    out("DOC\\SENSORS.TXT", Kind::Add, 2_048, "d1f072f04f70f708f50a65c18b8378520a365f56e21ec686efc71c93e6daadfe"),
    out("DOC\\SHIELDS.TXT", Kind::Add, 1_815, "f29401d4a3e0f98386c35b29a51d61092057f0ec4964179715cb4914b1024a99"),
    out("DOC\\TABLES.TXT", Kind::Add, 23_648, "53f423b9a8b2cc4ea6a057eec2b9bd6b1dfae9ca08f11529b4c8386bf89c1a76"),
    out("DOC\\TCOMP.TXT", Kind::Add, 2_327, "f0a371c7cc316115c49e4e30d04433dfbf9cc4b8fe288440d7bd1fc50ac263ad"),
    out("DOC\\WEAPONS.TXT", Kind::Add, 94_533, "c1b806ce78578828c7e0aed0736ac52a233b417221cf2bee76cfb70325510f6a"),
    out("DOC\\WEAPONS.XLS", Kind::Add, 62_464, "23bb61ac29c78dec2e5a63d6750f747dfb8602ec271d88d771ec11fad8a18a93"),
];

/// The output table entry for `path` (compared without regard to case).
pub fn output(path: &str) -> Option<&'static Output> {
    UPDATE_OUTPUTS.iter().find(|o| o.path.eq_ignore_ascii_case(path))
}

/// Check `bytes` against an expected size and SHA-256; `what` names it in the message.
fn check(what: &str, bytes: &[u8], size: u64, sha256: &str) -> Result<()> {
    if bytes.len() as u64 != size {
        return Err(Error::Verify(format!("{what} is {} bytes, expected {size}", bytes.len())));
    }
    let got = sha256_hex(bytes);
    if got != sha256 {
        return Err(Error::Verify(format!("{what} has fingerprint {got}, expected {sha256}")));
    }
    Ok(())
}

/// Check that `bytes` are Sierra's `CSTORM11.EXE` as Revival knows it.
pub fn check_update_file(bytes: &[u8]) -> Result<()> {
    check(UPDATE_FILE_NAME, bytes, UPDATE_SIZE, UPDATE_SHA256)
}

/// Take the patcher out of the update archive (a zip), checked by size and fingerprint. Only
/// that one entry is read, and its expansion is capped at its known size.
pub fn patcher_from_archive(archive: &[u8]) -> Result<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive))
        .map_err(|e| Error::Format(format!("{UPDATE_FILE_NAME} is not a readable zip archive ({e})")))?;
    let name = zip
        .file_names()
        .find(|n| n.eq_ignore_ascii_case(PATCHER_NAME))
        .map(str::to_string)
        .ok_or_else(|| Error::Format(format!("{UPDATE_FILE_NAME} holds no {PATCHER_NAME}")))?;
    let entry = zip.by_name(&name).map_err(|e| Error::Format(format!("{PATCHER_NAME} cannot be read ({e})")))?;
    let mut bytes = Vec::with_capacity(PATCHER_SIZE);
    // One byte more than expected, so an oversized entry is caught by the size check.
    entry
        .take(PATCHER_SIZE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| Error::Format(format!("{PATCHER_NAME} cannot be unpacked ({e})")))?;
    check(PATCHER_NAME, &bytes, PATCHER_SIZE as u64, PATCHER_SHA256)?;
    Ok(bytes)
}

/// The patch data inside the patcher: everything from [`OVERLAY_OFFSET`], checked by size and
/// fingerprint.
pub fn overlay(patcher: &[u8]) -> Result<&[u8]> {
    let data = patcher
        .get(OVERLAY_OFFSET..)
        .ok_or_else(|| Error::Format(format!("{PATCHER_NAME} is shorter than its patch data offset")))?;
    check("the update's patch data", data, OVERLAY_SIZE as u64, OVERLAY_SHA256)?;
    Ok(data)
}

/// One record of the patch data, as far as the record-list check needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordInfo {
    pub name: String,
    pub kind: Kind,
    pub size: u64,
}

/// Check that the patch data's records are exactly [`UPDATE_OUTPUTS`]: the same 27 names, each
/// with the same kind and declared size. Anything extra, missing or different refuses the
/// update before a byte is decoded.
pub fn check_records(records: &[RecordInfo]) -> Result<()> {
    for r in records {
        let o = output(&r.name)
            .ok_or_else(|| Error::Verify(format!("the update holds an unexpected file {}", r.name)))?;
        if o.kind != r.kind || o.size != r.size {
            return Err(Error::Verify(format!(
                "the update's {} is a {:?} of {} bytes, expected a {:?} of {}",
                r.name, r.kind, r.size, o.kind, o.size
            )));
        }
    }
    for o in &UPDATE_OUTPUTS {
        let n = records.iter().filter(|r| r.name.eq_ignore_ascii_case(o.path)).count();
        if n != 1 {
            return Err(Error::Verify(format!("the update holds {} records for {}, expected one", n, o.path)));
        }
    }
    Ok(())
}

/// One kept output of the update: its path relative to the game folder and its bytes, already
/// checked against [`UPDATE_OUTPUTS`].
#[derive(Debug)]
pub struct Produced {
    pub path: &'static str,
    pub bytes: Vec<u8>,
}

/// Apply the update to the 1.00 files. `archive` is the whole `CSTORM11.EXE`; `source` returns
/// the 1.00 bytes of a file the update modifies (`CSTORM.EXE`, `CWARSDLL.DLL`,
/// `CYBDATA1.RBX`), which the caller has already checked are the 1.00 disc's. `progress` is
/// told the name of each file before it is made. Returns the 26 kept files, each verified;
/// `SIGSINST.EXE` is never decoded.
pub fn apply(
    archive: &[u8],
    source: &mut dyn FnMut(&str) -> Result<Vec<u8>>,
    progress: &mut dyn FnMut(&str),
) -> Result<Vec<Produced>> {
    check_update_file(archive)?;
    let patcher = patcher_from_archive(archive)?;
    let data = overlay(&patcher)?.to_vec();
    drop(patcher);
    let patch = rtptool::parse(data).map_err(|e| Error::Format(format!("the update's patch data cannot be read ({e})")))?;
    if patch.header.version != RTPATCH_VERSION {
        return Err(Error::Verify(format!(
            "the update's patch data is format {:#06x}, expected {RTPATCH_VERSION:#06x}",
            patch.header.version
        )));
    }
    let infos: Vec<RecordInfo> = patch
        .records
        .iter()
        .map(|r| RecordInfo {
            name: r.filename.clone(),
            kind: if r.rec_type == rtptool::RecordType::Modify { Kind::Modify } else { Kind::Add },
            size: u64::from(r.new_file_size),
        })
        .collect();
    check_records(&infos)?;
    let mut produced = Vec::with_capacity(UPDATE_OUTPUTS.len() - 1);
    for r in &patch.records {
        let o = output(&r.filename).expect("checked by check_records");
        if !o.keep {
            continue; // SIGSINST.EXE: its record was checked for name and size only
        }
        progress(o.path);
        let bytes = match o.kind {
            Kind::Modify => {
                let src = source(o.path)?;
                // The library also checks Sierra's own checksum of the source first.
                rtptool::patch_file(&patch, r, &src, true)
                    .map_err(|e| Error::Verify(format!("{} could not be updated ({e})", o.path)))?
            }
            Kind::Add => rtptool::codec::decompress(&patch.raw, r.patch_data_offset, r.patch_data_size, o.size as usize)
                .map_err(|e| Error::Verify(format!("{} could not be read from the update ({e})", o.path)))?,
        };
        check(o.path, &bytes, o.size, o.sha256)?;
        produced.push(Produced { path: o.path, bytes });
    }
    Ok(produced)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_records() -> Vec<RecordInfo> {
        UPDATE_OUTPUTS.iter().map(|o| RecordInfo { name: o.path.to_string(), kind: o.kind, size: o.size }).collect()
    }

    #[test]
    fn the_output_table_is_complete_and_well_formed() {
        assert_eq!(UPDATE_OUTPUTS.len(), 27);
        assert_eq!(UPDATE_OUTPUTS.iter().filter(|o| o.keep).count(), 26);
        assert_eq!(UPDATE_OUTPUTS.iter().filter(|o| o.kind == Kind::Modify).count(), 3);
        assert!(!output("sigsinst.exe").unwrap().keep);
        for o in &UPDATE_OUTPUTS {
            assert_eq!(o.sha256.len(), 64, "{}", o.path);
            assert!(o.sha256.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()), "{}", o.path);
            assert!(o.size > 0);
        }
        let mut names: Vec<String> = UPDATE_OUTPUTS.iter().map(|o| o.path.to_ascii_uppercase()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 27, "duplicate paths");
    }

    #[test]
    fn the_record_check_accepts_exactly_the_table() {
        check_records(&all_records()).unwrap();
        // Order does not matter.
        let mut r = all_records();
        r.reverse();
        check_records(&r).unwrap();
    }

    #[test]
    fn the_record_check_refuses_extra_missing_and_resized_records() {
        let mut extra = all_records();
        extra.push(RecordInfo { name: "EVIL.EXE".into(), kind: Kind::Add, size: 10 });
        assert!(check_records(&extra).is_err());
        let mut missing = all_records();
        missing.retain(|r| r.name != "CSTORM.INI");
        assert!(check_records(&missing).is_err());
        let mut resized = all_records();
        resized[0].size += 1;
        assert!(check_records(&resized).is_err());
        let mut rekinded = all_records();
        rekinded[0].kind = Kind::Add;
        assert!(check_records(&rekinded).is_err());
        let mut doubled = all_records();
        doubled.push(doubled[3].clone());
        assert!(check_records(&doubled).is_err());
    }

    #[test]
    fn a_file_that_is_not_the_update_is_refused() {
        assert!(check_update_file(b"not it").is_err());
        let wrong = vec![0u8; UPDATE_SIZE as usize];
        let e = check_update_file(&wrong).unwrap_err().to_string();
        assert!(e.contains("fingerprint"), "{e}");
    }

    #[test]
    fn an_archive_without_the_patcher_is_refused() {
        use std::io::Write;
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            w.start_file("readme.txt", zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(b"hello").unwrap();
            w.finish().unwrap();
        }
        let e = patcher_from_archive(buf.get_ref()).unwrap_err().to_string();
        assert!(e.contains("holds no cspat11.exe"), "{e}");
        // A patcher entry with the wrong contents is refused by its fingerprint.
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            w.start_file("CSPAT11.EXE", zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(b"MZ not the patcher").unwrap();
            w.finish().unwrap();
        }
        assert!(patcher_from_archive(buf.get_ref()).is_err());
    }

    #[test]
    fn the_patch_data_is_refused_when_short_or_changed() {
        assert!(overlay(&[0u8; 100]).is_err());
        let fake = vec![0u8; OVERLAY_OFFSET + OVERLAY_SIZE];
        let e = overlay(&fake).unwrap_err().to_string();
        assert!(e.contains("fingerprint"), "{e}");
    }

    /// The whole update, from the real `CSTORM11.EXE` and the real 1.00 disc: every kept output
    /// must match the table and `SIGSINST.EXE` must never be produced. Needs
    /// `CYBERSTORM_UPDATE_FILE` (a local copy of Sierra's file) and `CYBERSTORM_PRISTINE` (a
    /// folder copy of the disc); neither is in the repository.
    #[test]
    #[ignore]
    fn real_update_reproduces_sierras_files() {
        let archive = std::fs::read(std::env::var("CYBERSTORM_UPDATE_FILE").expect("CYBERSTORM_UPDATE_FILE")).unwrap();
        let disc = std::path::PathBuf::from(std::env::var("CYBERSTORM_PRISTINE").expect("CYBERSTORM_PRISTINE")).join("CSTORM");
        let mut source = |name: &str| -> Result<Vec<u8>> {
            let want = name.to_ascii_lowercase();
            let f = std::fs::read_dir(&disc)?
                .flatten()
                .find(|e| e.file_name().to_string_lossy().to_ascii_lowercase() == want)
                .ok_or_else(|| Error::Format(format!("{name} not on the disc")))?;
            Ok(std::fs::read(f.path())?)
        };
        let mut seen = Vec::new();
        let out = apply(&archive, &mut source, &mut |p| seen.push(p.to_string())).unwrap();
        assert_eq!(out.len(), 26);
        assert!(!seen.iter().any(|p| p.eq_ignore_ascii_case("SIGSINST.EXE")));
        for p in &out {
            let o = output(p.path).unwrap();
            assert_eq!(sha256_hex(&p.bytes), o.sha256, "{}", p.path);
        }
    }
}
