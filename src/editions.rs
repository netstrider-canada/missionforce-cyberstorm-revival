//! Known editions of the game, identified by the SHA-256 of the two files the launcher patches
//! (`patches/editions.toml`). An unknown pair is refused with both hashes in the message, so a
//! new edition can be added from a user's report rather than guessed.

#![forbid(unsafe_code)]

use crate::error::{Error, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};

/// One edition entry.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Edition {
    /// Short id (1.00a-en).
    pub id: String,
    /// Display name.
    pub name: String,
    /// Whether the launcher has patch tables for it.
    pub supported: bool,
    #[serde(default)]
    pub cstorm_exe_sha256: String,
    #[serde(default)]
    pub cstorm_exe_size: u64,
    #[serde(default)]
    pub cwarsdll_sha256: String,
    #[serde(default)]
    pub cwarsdll_size: u64,
    /// Size and SHA-256 of `CYBDATA1.RBX`, which Sierra's 1.1 update modifies: the update step
    /// checks the 1.00 file against them before it is used.
    #[serde(default)]
    pub cybdata1_size: u64,
    #[serde(default)]
    pub cybdata1_sha256: String,
    /// SHA-256 of `CYBDATA1.RBX` after Revival fits the nine Cybrid picture sets into the 80 x 80
    /// cell (design leg 19, the Cybrid ring pictures): the install step checks its output against
    /// it and skips an archive that already has it.
    #[serde(default)]
    pub cybdata1_fitted_sha256: String,
    #[serde(default)]
    pub cybdata2_patched_size: u64,
    #[serde(default)]
    pub cybdata3_patched_size: u64,
    #[serde(default)]
    pub cybdata4_patched_size: u64,
    /// File name of the executable patch table inside `patches/`.
    #[serde(default)]
    pub exe_patches: String,
    /// File name of the DLL patch table inside `patches/`.
    #[serde(default)]
    pub dll_patches: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Deserialize)]
struct File {
    edition: Vec<Edition>,
}

/// The shipped table.
pub const TABLE: &str = include_str!("../patches/editions.toml");

/// All editions in the table.
pub fn all() -> Result<Vec<Edition>> {
    let f: File = toml::from_str(TABLE).map_err(|e| Error::Format(format!("editions table: {e}")))?;
    Ok(f.edition)
}

/// Lower-case hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let d = Sha256::digest(bytes);
    d.iter().map(|b| format!("{b:02x}")).collect()
}

/// Identify the edition from the two files' contents. Unsupported editions are reported as
/// such; an unknown pair returns an error carrying both hashes.
pub fn identify(cstorm_exe: &[u8], cwarsdll: &[u8]) -> Result<Edition> {
    let exe = sha256_hex(cstorm_exe);
    let dll = sha256_hex(cwarsdll);
    for e in all()? {
        if e.cstorm_exe_sha256.eq_ignore_ascii_case(&exe) && e.cwarsdll_sha256.eq_ignore_ascii_case(&dll) {
            if !e.supported {
                return Err(Error::Unsupported(format!("{} is recognised but not supported yet. {}", e.name, e.note)));
            }
            return Ok(e);
        }
    }
    Err(Error::Unsupported(format!(
        "these game files are not a known edition. CSTORM.exe {} bytes, sha256 {exe}; CWARSDLL.DLL {} bytes, sha256 {dll}. Please include these in a problem report.",
        cstorm_exe.len(),
        cwarsdll.len()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_loads_and_has_the_disc_edition() {
        let eds = all().unwrap();
        let e = eds.iter().find(|e| e.id == "1.00a-en").unwrap();
        assert!(e.supported);
        assert_eq!(e.cstorm_exe_size, 709_120);
        assert_eq!(e.cybdata4_patched_size, 171_410_526);
        assert_eq!(e.exe_patches, "cstorm-1.00a-en.toml");
    }

    #[test]
    fn every_supported_edition_pins_its_fitted_picture_archive() {
        let eds = all().unwrap();
        let pin = |id: &str| eds.iter().find(|e| e.id == id).unwrap().cybdata1_fitted_sha256.clone();
        for e in eds.iter().filter(|e| e.supported) {
            assert_eq!(e.cybdata1_fitted_sha256.len(), 64, "{}", e.id);
            assert!(e.cybdata1_fitted_sha256.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()), "{}", e.id);
            assert_ne!(e.cybdata1_fitted_sha256, e.cybdata1_sha256, "{}", e.id);
        }
        // Sierra's update and GOG share one CYBDATA1.RBX (leg 19k section 5), so one fitted archive.
        assert_eq!(pin("1.10a-en"), pin("gog-1.1-en"));
        assert_ne!(pin("1.00a-en"), pin("1.10a-en"));
    }

    #[test]
    fn the_1_1_and_gog_editions_are_supported_with_their_tables() {
        let eds = all().unwrap();
        for (id, exe, dll) in [
            ("1.10a-en", "cstorm-1.10a-en.toml", "cwarsdll-1.10a-en.toml"),
            ("gog-1.1-en", "cstorm-gog-1.1-en.toml", "cwarsdll-gog-1.1-en.toml"),
        ] {
            let e = eds.iter().find(|e| e.id == id).unwrap();
            assert!(e.supported, "{id}");
            assert_eq!(e.cstorm_exe_size, 736_256);
            assert_eq!((e.exe_patches.as_str(), e.dll_patches.as_str()), (exe, dll));
            assert_eq!(e.cybdata4_patched_size, 171_410_526);
        }
        // Every supported edition's hash pair is unique, so identify() is unambiguous.
        let mut pairs: Vec<_> = eds.iter().filter(|e| e.supported).map(|e| (e.cstorm_exe_sha256.clone(), e.cwarsdll_sha256.clone())).collect();
        let n = pairs.len();
        pairs.sort();
        pairs.dedup();
        assert_eq!(pairs.len(), n);
    }

    #[test]
    fn unknown_files_are_refused_with_hashes() {
        let err = identify(b"not the game", b"not the dll").unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("sha256"), "{msg}");
        assert!(msg.contains(&sha256_hex(b"not the game")));
    }

    #[test]
    fn hashing_matches_a_known_vector() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
