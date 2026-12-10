//! The byte-patch tables (`patches/*.toml`) and the one routine that applies them.
//!
//! A patch names an address in the game's file, the bytes that must be there, and the bytes to
//! write. Applying checks the original bytes first and refuses on any difference, naming the
//! patch and the bytes found, so a wrong file, a wrong edition or an already-patched file is
//! reported instead of damaged. The game folder is always rebuilt from the pristine copy and
//! the whole table applied again, so the table is the only description of the working file.

#![forbid(unsafe_code)]

use crate::error::{Error, Result};
use crate::pe::Pe;
use serde::Deserialize;

/// One patch from a table.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Patch {
    /// Short id (P1, D1, ...).
    pub id: String,
    /// Absolute virtual address of the first byte.
    pub va: u32,
    /// The bytes that must be present, as hex pairs separated by spaces.
    pub original: String,
    /// The bytes to write; the same length as `original`.
    pub new: String,
    /// One sentence on what the change does.
    pub effect: String,
    /// Optional patches are applied only when the caller selects them.
    #[serde(default)]
    pub optional: bool,
    /// Free text credit, kept in the table for the record.
    #[serde(default)]
    pub credit: String,
    /// The patch puts back the original maker's bytes (an absolute address included) where the
    /// file still carries their relocation entry, so that entry must stay: [`ranges`] leaves
    /// this patch out of relocation clean-up. Used by the GOG tables (G1a, G1b, G2, G3).
    #[serde(default)]
    pub keep_relocs: bool,
}

/// One picture-scale site as an executable table lists it (`[[site]]`): its id (A, B, C, E1,
/// E2, H1, H2), address and original bytes. See [`crate::cave::EngineMap::from_table`].
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct SiteEntry {
    pub id: String,
    pub va: u32,
    pub original: String,
}

/// A whole table.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Table {
    /// The patches, in file order.
    pub patch: Vec<Patch>,
    /// The edition's engine addresses for the picture-scale caves (executable tables only).
    #[serde(default)]
    pub engine: Option<crate::cave::Engine>,
    /// The seven picture-scale sites (executable tables only).
    #[serde(default)]
    pub site: Vec<SiteEntry>,
    /// The edition's addresses and sites for the Cybrid caves K and A and the shop's combined
    /// design table (design leg 19; executable tables only). See [`crate::cave::Cybrid`].
    #[serde(default)]
    pub cybrid: Option<crate::cave::CybridEntry>,
}

/// Parse "74 4b" style hex into bytes. Whitespace between pairs is optional.
pub fn hex_bytes(s: &str) -> Result<Vec<u8>> {
    let compact: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.len() % 2 != 0 {
        return Err(Error::Format(format!("odd number of hex digits in {s:?}")));
    }
    (0..compact.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&compact[i..i + 2], 16)
                .map_err(|_| Error::Format(format!("bad hex in {s:?}")))
        })
        .collect()
}

/// Load a table from its TOML text and check each patch is well formed.
pub fn load(toml_text: &str) -> Result<Table> {
    let table: Table = toml::from_str(toml_text).map_err(|e| Error::Format(format!("patch table: {e}")))?;
    for p in &table.patch {
        let o = hex_bytes(&p.original)?;
        let n = hex_bytes(&p.new)?;
        if o.is_empty() || o.len() != n.len() {
            return Err(Error::Format(format!("patch {}: original and new must be the same non-zero length", p.id)));
        }
    }
    Ok(table)
}

/// Apply the patches `select` accepts to `bytes` (a whole PE file). Every selected patch's
/// original bytes are checked before anything is written. Returns the ids applied, in order.
pub fn apply(pe: &Pe, bytes: &mut [u8], table: &Table, select: &dyn Fn(&Patch) -> bool) -> Result<Vec<String>> {
    let chosen: Vec<&Patch> = table.patch.iter().filter(|p| select(p)).collect();
    // Check everything first so a failure leaves the file untouched.
    let mut plan = Vec::with_capacity(chosen.len());
    for p in chosen {
        let original = hex_bytes(&p.original)?;
        let new = hex_bytes(&p.new)?;
        let off = pe
            .va_to_offset(p.va)
            .ok_or_else(|| Error::Verify(format!("patch {}: address {:#x} is not in the file", p.id, p.va)))?;
        let found = bytes
            .get(off..off + original.len())
            .ok_or_else(|| Error::Verify(format!("patch {}: file ends before {:#x}", p.id, p.va)))?;
        if found != original.as_slice() {
            return Err(Error::Verify(format!(
                "patch {} at {:#x}: expected {} but found {}",
                p.id,
                p.va,
                to_hex(&original),
                to_hex(found)
            )));
        }
        plan.push((p.id.clone(), off, new));
    }
    let mut applied = Vec::with_capacity(plan.len());
    for (id, off, new) in plan {
        bytes[off..off + new.len()].copy_from_slice(&new);
        applied.push(id);
    }
    Ok(applied)
}

/// Patched byte ranges (absolute VA, length) of the selected patches, for relocation clean-up
/// (patches marked `keep_relocs` are left out: their relocation entries must stay).
pub fn ranges(table: &Table, select: &dyn Fn(&Patch) -> bool) -> Vec<(u32, u32)> {
    table
        .patch
        .iter()
        .filter(|p| select(p) && !p.keep_relocs)
        .map(|p| (p.va, hex_bytes(&p.original).map(|b| b.len() as u32).unwrap_or(0)))
        .collect()
}

/// Bytes as space-separated hex pairs.
pub fn to_hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(" ")
}

/// The shipped tables.
pub mod tables {
    /// Executable patches for the English v1.00 disc.
    pub const CSTORM_1_00A_EN: &str = include_str!("../patches/cstorm-1.00a-en.toml");
    /// DLL patches for the English v1.00 disc.
    pub const CWARSDLL_1_00A_EN: &str = include_str!("../patches/cwarsdll-1.00a-en.toml");
    /// Executable patches for English v1.10 (Sierra's official update).
    pub const CSTORM_1_10A_EN: &str = include_str!("../patches/cstorm-1.10a-en.toml");
    /// DLL patches for English v1.10.
    pub const CWARSDLL_1_10A_EN: &str = include_str!("../patches/cwarsdll-1.10a-en.toml");
    /// Executable patches for the GOG release (Sierra's 1.10 with GOG's changes).
    pub const CSTORM_GOG_1_1_EN: &str = include_str!("../patches/cstorm-gog-1.1-en.toml");
    /// DLL patches for the GOG release.
    pub const CWARSDLL_GOG_1_1_EN: &str = include_str!("../patches/cwarsdll-gog-1.1-en.toml");

    /// Every executable table with its file name.
    pub const EXE: [(&str, &str); 3] = [
        ("cstorm-1.00a-en.toml", CSTORM_1_00A_EN),
        ("cstorm-1.10a-en.toml", CSTORM_1_10A_EN),
        ("cstorm-gog-1.1-en.toml", CSTORM_GOG_1_1_EN),
    ];
    /// Every DLL table with its file name.
    pub const DLL: [(&str, &str); 3] = [
        ("cwarsdll-1.00a-en.toml", CWARSDLL_1_00A_EN),
        ("cwarsdll-1.10a-en.toml", CWARSDLL_1_10A_EN),
        ("cwarsdll-gog-1.1-en.toml", CWARSDLL_GOG_1_1_EN),
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex() {
        assert_eq!(hex_bytes("74 4b").unwrap(), vec![0x74, 0x4b]);
        assert_eq!(hex_bytes("744b").unwrap(), vec![0x74, 0x4b]);
        assert!(hex_bytes("7").is_err());
        assert!(hex_bytes("zz").is_err());
    }

    #[test]
    fn shipped_tables_load() {
        let t = load(tables::CSTORM_1_00A_EN).unwrap();
        assert!(t.patch.iter().any(|p| p.id == "P1"));
        assert!(t.patch.iter().any(|p| p.id == "P3" && p.optional));
        assert!(t.patch.iter().any(|p| p.id == "P5" && p.optional));
        let d = load(tables::CWARSDLL_1_00A_EN).unwrap();
        let ids: Vec<&str> = d.patch.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["D1", "D2a", "D2b"]);
        assert_eq!(hex_bytes(&d.patch[0].original).unwrap().len(), 15);
    }

    #[test]
    fn every_shipped_patch_keeps_its_length_and_no_two_overlap() {
        let t = load(tables::CSTORM_1_00A_EN).unwrap();
        let mut spans = Vec::new();
        for p in &t.patch {
            let o = hex_bytes(&p.original).unwrap();
            assert_eq!(hex_bytes(&p.new).unwrap().len(), o.len(), "{}", p.id);
            spans.push((p.va, p.va + o.len() as u32, p.id.clone()));
        }
        // The cave's sites (P4) take part in the overlap check too.
        for (va, n) in crate::cave::EngineMap::from_table(&t).unwrap().ranges() {
            spans.push((va, va + n, "P4".into()));
        }
        spans.sort();
        for w in spans.windows(2) {
            assert!(w[0].1 <= w[1].0, "{} overlaps {}", w[0].2, w[1].2);
        }
        for id in ["P6", "P7a", "P7b", "P7c", "P7e", "P7f", "P8"] {
            assert!(t.patch.iter().any(|p| p.id == id && !p.optional), "{id} is always applied");
        }
    }

    /// P8 (design leg 11, 4.2) in every executable table: same length as the original (58),
    /// still ends with the original's jump, and subtracts and divides by exactly that edition's
    /// draw origin and size; 1.10 and GOG carry the same bytes (written by hand, not ported).
    #[test]
    fn p8_takes_the_draw_origin_off_before_dividing_in_every_edition() {
        let mut news = Vec::new();
        for (name, text) in tables::EXE {
            let t = load(text).unwrap();
            let e = crate::cave::EngineMap::from_table(&t).unwrap().engine;
            let p = t.patch.iter().find(|p| p.id == "P8").unwrap_or_else(|| panic!("{name}: no P8"));
            assert!(!p.optional, "{name}");
            let (o, n) = (hex_bytes(&p.original).unwrap(), hex_bytes(&p.new).unwrap());
            assert_eq!((o.len(), n.len()), (58, 58), "{name}");
            assert_eq!(&n[56..], &[0xeb, 0x13], "{name}");
            assert_eq!(&o[56..], &[0xeb, 0x13], "{name}");
            let has = |op: &[u8], addr: u32| {
                let mut w = op.to_vec();
                w.extend_from_slice(&addr.to_le_bytes());
                n.windows(w.len()).filter(|x| *x == &w[..]).count()
            };
            assert_eq!(has(&[0xf7, 0x3d], e.draw_w), 1, "{name}: idiv by DRAW_W");
            assert_eq!(has(&[0xf7, 0x3d], e.draw_h), 1, "{name}: idiv by DRAW_H");
            assert_eq!(has(&[0x2b, 0x3d], e.draw_y), 1, "{name}: y - DRAW_Y");
            assert_eq!(has(&[0x2b, 0x15], e.draw_x) + has(&[0x2b, 0x05], e.draw_x), 1, "{name}: x - DRAW_X");
            assert_eq!(has(&[0x8b, 0x0d], e.buf_w), 1, "{name}: BUF_W");
            assert_eq!(has(&[0x8b, 0x15], e.buf_h), 1, "{name}: BUF_H");
            news.push((name, p.va, n));
        }
        let rest: Vec<_> = news.iter().filter(|(name, _, _)| !name.contains("1.00")).collect();
        assert_eq!(rest.len(), 2);
        assert_eq!((rest[0].1, &rest[0].2), (rest[1].1, &rest[1].2), "1.10 and GOG P8 are the same");
    }

    /// Every table loads, keeps lengths, has no overlapping sites (cave sites included), and
    /// each executable table's engine map passes its self-check.
    #[test]
    fn every_edition_table_is_well_formed() {
        for (name, text) in tables::EXE {
            let t = load(text).unwrap_or_else(|e| panic!("{name}: {e}"));
            let m = crate::cave::EngineMap::from_table(&t).unwrap_or_else(|e| panic!("{name}: {e}"));
            let mut spans: Vec<(u32, u32, String)> = t
                .patch
                .iter()
                .map(|p| (p.va, p.va + hex_bytes(&p.original).unwrap().len() as u32, p.id.clone()))
                .collect();
            // P5 and P5OFF are alternatives at the same address; keep one for the overlap check.
            spans.retain(|s| s.2 != "P5OFF");
            spans.extend(m.ranges().into_iter().map(|(va, n)| (va, va + n, "P4".to_string())));
            // Leg 19's Y6 and group S sites take part too (the shop's, as if it were on).
            spans.extend(m.cybrid.ranges(true).into_iter().map(|(va, n)| (va, va + n, "Y6/S".to_string())));
            spans.sort();
            for w in spans.windows(2) {
                assert!(w[0].1 <= w[1].0, "{name}: {} overlaps {}", w[0].2, w[1].2);
            }
        }
        for (name, text) in tables::DLL {
            let t = load(text).unwrap_or_else(|e| panic!("{name}: {e}"));
            for id in ["D1", "D2a", "D2b"] {
                assert!(t.patch.iter().any(|p| p.id == id && !p.optional), "{name}: {id}");
            }
        }
    }

    /// The 1.10 and GOG tables are the 1.00 one moved: the same ids and effects, and every new
    /// byte equal to 1.00's except inside a moved address operand. D1's bytes are the same in all.
    #[test]
    fn the_1_10_and_gog_tables_follow_the_1_00_table() {
        let t100 = load(tables::CSTORM_1_00A_EN).unwrap();
        let t110 = load(tables::CSTORM_1_10A_EN).unwrap();
        let gog = load(tables::CSTORM_GOG_1_1_EN).unwrap();
        let ids = |t: &Table| t.patch.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&t100), ids(&t110));
        for (a, b) in t100.patch.iter().zip(&t110.patch) {
            assert_eq!(a.effect, b.effect);
            assert_eq!(hex_bytes(&a.new).unwrap().len(), hex_bytes(&b.new).unwrap().len(), "{}", a.id);
        }
        for id in ["P6", "P7a", "P7c", "P7f"] {
            let a = t100.patch.iter().find(|p| p.id == id).unwrap();
            let b = t110.patch.iter().find(|p| p.id == id).unwrap();
            assert_eq!(a.new, b.new, "{id} has no address operand, so its bytes are unchanged");
        }
        // GOG: no P1; P5/P5OFF from _INMM.dll; P6 from GOG's NOPs to 1.10's bytes; G1a/G1b.
        assert!(!gog.patch.iter().any(|p| p.id == "P1"));
        let g = |id: &str| gog.patch.iter().find(|p| p.id == id).unwrap_or_else(|| panic!("{id}"));
        assert!(g("P5").original.starts_with("5f 49 4e 4d 4d"));
        assert!(g("P5OFF").original.starts_with("5f 49 4e 4d 4d") && g("P5OFF").new.starts_with("57 49 4e 4d 4d"));
        let p6 = hex_bytes(&g("P6").original).unwrap();
        assert_eq!(&p6[15..17], &[0x90, 0x90]);
        assert_eq!(g("P6").new, t110.patch.iter().find(|p| p.id == "P6").unwrap().new);
        for id in ["G1a", "G1b", "G3"] {
            assert!(g(id).keep_relocs, "{id}");
        }
        let maps = [&t110, &gog].map(|t| crate::cave::EngineMap::from_table(t).unwrap());
        assert_eq!(maps[0], maps[1], "GOG's sites are Sierra 1.10's");
        let d100 = load(tables::CWARSDLL_1_00A_EN).unwrap();
        for (name, text) in tables::DLL {
            let d = load(text).unwrap();
            assert_eq!(d.patch.iter().find(|p| p.id == "D1").unwrap().new, d100.patch[0].new, "{name}");
            // D2 (leg 15): the hook procedure is byte-identical, 0x40 higher in 1.10 and GOG.
            let shift = if name.contains("1.00a") { 0 } else { 0x40 };
            for id in ["D2a", "D2b"] {
                let (a, b) = (d100.patch.iter().find(|p| p.id == id).unwrap(), d.patch.iter().find(|p| p.id == id).unwrap());
                assert_eq!((&a.original, &a.new), (&b.original, &b.new), "{name}: {id}");
                assert_eq!(b.va, a.va + shift, "{name}: {id}");
            }
        }
        let gd = load(tables::CWARSDLL_GOG_1_1_EN).unwrap();
        assert!(gd.patch.iter().any(|p| p.id == "G2" && p.keep_relocs));
    }

    /// The game's help command text `%sMANUAL\MVIEWER2 -i %s METALSTO.MVB` and its four zero
    /// bytes, 40 bytes, at this address per executable table (leg 20a 1.1).
    const HELP_TEXT_AT: [(&str, u32); 3] = [("cstorm-1.00a-en.toml", 0x00485b5c), ("cstorm-1.10a-en.toml", 0x0048beac), ("cstorm-gog-1.1-en.toml", 0x0048beac)];

    /// The first patch (or the cave) in `t` that is named M1 or touches the 40 bytes at `va`.
    fn touches_help_text(t: &Table, va: u32) -> Option<String> {
        if let Some(p) = t.patch.iter().find(|p| p.id == "M1") {
            return Some(p.id.clone());
        }
        let clear = |start: u32, len: u32| start + len <= va || start >= va + 40;
        for p in &t.patch {
            if !clear(p.va, hex_bytes(&p.original).unwrap().len() as u32) {
                return Some(p.id.clone());
            }
        }
        crate::cave::EngineMap::from_table(t).unwrap().ranges().into_iter().find(|(c, n)| !clear(*c, *n)).map(|_| "P4".into())
    }

    /// M1 (design leg 17) is retired (design leg 20): in every executable table no patch is named
    /// M1 and none touches the game's help command text, so the game keeps its original text and
    /// runs Revival's help opener.
    #[test]
    fn the_help_command_text_is_the_games_own_in_every_edition() {
        assert_eq!(tables::EXE.len(), HELP_TEXT_AT.len());
        for (name, text) in tables::EXE {
            let va = HELP_TEXT_AT.iter().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("{name}: no help text address")).1;
            assert_eq!(touches_help_text(&load(text).unwrap(), va), None, "{name}");
        }
    }

    /// Negative control: the 1.00 table with leg 17's M1 put back (its exact bytes) is caught.
    #[test]
    fn a_patch_over_the_help_command_text_is_caught() {
        let m1 = "\n[[patch]]\nid = \"M1\"\nva = 0x00485b5c\noriginal = \"25 73 4d 41 4e 55 41 4c 5c 4d 56 49 45 57 45 52 32 20 2d 69 20 25 73 20 4d 45 54 41 4c 53 54 4f 2e 4d 56 42 00 00 00 00\"\nnew = \"65 78 70 6c 6f 72 65 72 20 68 74 74 70 73 3a 2f 2f 77 77 77 2e 63 6f 72 67 6f 2e 6f 72 67 2f 63 73 2d 68 65 6c 70 2f 00\"\neffect = \"leg 17\"\n";
        let mut t = load(&format!("{}{m1}", tables::CSTORM_1_00A_EN)).unwrap();
        assert_eq!(touches_help_text(&t, 0x00485b5c).as_deref(), Some("M1"));
        // Renamed, the range check still catches it.
        t.patch.last_mut().unwrap().id = "X9".into();
        assert_eq!(touches_help_text(&t, 0x00485b5c).as_deref(), Some("X9"));
    }

    /// Group F (design leg 19): Y1 to Y5 (Y7 has its own test below) are in every executable table, always applied, the same
    /// length as their originals; 1.10 and GOG carry the same addresses and bytes; every call the
    /// new bytes make goes to the same routine the original called (the rel32 recomputed for the
    /// call's new place); and the four picture bounds (Y3a to Y3d) test the index against the
    /// set's count and skip to an `add esp,8` that ends the patch or is followed by one `nop`.
    #[test]
    fn group_f_fixes_for_a_players_cybrid_in_every_edition() {
        const IDS: [&str; 9] = ["Y1", "Y2a", "Y2b", "Y3a", "Y3b", "Y3c", "Y3d", "Y4", "Y5"];
        let rel_target = |va: u32, b: &[u8], at: usize| va.wrapping_add(at as u32 + 5).wrapping_add(i32::from_le_bytes(b[at + 1..at + 5].try_into().unwrap()) as u32);
        // The offsets of the E8 call in (original, new) for the patches that make one.
        let calls: [(&str, usize, usize); 6] = [("Y1", 22, 18), ("Y3a", 36, 30), ("Y3b", 43, 37), ("Y3c", 42, 36), ("Y3d", 32, 27), ("Y5", 42, 31)];
        let mut by_table = Vec::new();
        for (name, text) in tables::EXE {
            let t = load(text).unwrap();
            let get = |id: &str| t.patch.iter().find(|p| p.id == id).unwrap_or_else(|| panic!("{name}: no {id}")).clone();
            for id in IDS {
                let p = get(id);
                assert!(!p.optional && !p.keep_relocs, "{name}: {id} is always applied");
            }
            for (id, co, cn) in calls {
                let p = get(id);
                let (o, n) = (hex_bytes(&p.original).unwrap(), hex_bytes(&p.new).unwrap());
                assert_eq!((o[co], n[cn]), (0xe8, 0xe8), "{name}: {id} call");
                assert_eq!(rel_target(p.va, &n, cn), rel_target(p.va, &o, co), "{name}: {id} calls the same routine");
            }
            for id in ["Y3a", "Y3b", "Y3c", "Y3d"] {
                let p = get(id);
                let n = hex_bytes(&p.new).unwrap();
                let j = n.iter().position(|&x| x == 0x73).unwrap_or_else(|| panic!("{name}: {id} has no jae"));
                assert_eq!(n[j - 2], 0x3b, "{name}: {id} compares the index with the count before the jae");
                let skip = j + 2 + n[j + 1] as usize;
                assert_eq!(&n[skip..skip + 3], &[0x83, 0xc4, 0x08], "{name}: {id} skip drops the two pushed arguments");
                assert!(n[skip + 3..].iter().all(|&x| x == 0x90), "{name}: {id} ends after the skip");
                assert_eq!(n[skip - 2], 0xeb, "{name}: {id} jumps over the skip after the draw");
                assert_eq!(skip + n[skip - 1] as usize, n.len(), "{name}: {id} the jump lands just past the patch");
            }
            let y2a = hex_bytes(&get("Y2a").new).unwrap();
            assert_eq!(&y2a[..8], &[0x89, 0x43, 0x6c, 0x89, 0x43, 0x68, 0xeb, 0x32], "{name}: Y2a");
            assert_eq!((get("Y2b").original.as_str(), get("Y2b").new.as_str()), ("74 09", "74 15"), "{name}: Y2b");
            by_table.push((name, IDS.map(|id| { let p = get(id); (p.va, p.original, p.new, p.effect) })));
        }
        assert_eq!(by_table[1].1, by_table[2].1, "1.10 and GOG carry the same group F");
        for i in 0..IDS.len() {
            assert_eq!(by_table[0].1[i].3, by_table[1].1[i].3, "{}: same effect in every table", IDS[i]);
        }
    }

    /// Y7a and Y7b (design leg 19, the upgrade-screen repaint, leg 19i E1) in every executable
    /// table: always applied; Y7a only retargets the no-wireframe `je` from the routine's return to
    /// its timer (0x8f bytes earlier); Y7b first tests the stream length and returns when it is 0,
    /// on the same return the original `je` reached, then draws with the call reaching the same
    /// routine, and ends in `nop`s; 1.10 and GOG carry the same bytes.
    #[test]
    fn y7_cleans_a_cybrids_upgrade_screen_in_every_edition() {
        let rel_target = |va: u32, b: &[u8], at: usize| va.wrapping_add(at as u32 + 5).wrapping_add(i32::from_le_bytes(b[at + 1..at + 5].try_into().unwrap()) as u32);
        let mut by_table = Vec::new();
        for (name, text) in tables::EXE {
            let t = load(text).unwrap();
            let get = |id: &str| t.patch.iter().find(|p| p.id == id).unwrap_or_else(|| panic!("{name}: no {id}")).clone();
            let (a, b) = (get("Y7a"), get("Y7b"));
            for p in [&a, &b] {
                assert!(!p.optional && !p.keep_relocs, "{name}: {} is always applied", p.id);
            }
            let (ao, an) = (hex_bytes(&a.original).unwrap(), hex_bytes(&a.new).unwrap());
            assert_eq!((ao.len(), an.len()), (6, 6), "{name}: Y7a");
            assert_eq!(&ao[..2], &[0x0f, 0x84], "{name}: Y7a original is a je");
            assert_eq!(&an[..2], &[0x0f, 0x84], "{name}: Y7a new is a je");
            let jt = |b: &[u8]| a.va.wrapping_add(6).wrapping_add(i32::from_le_bytes(b[2..6].try_into().unwrap()) as u32);
            let ret = jt(&ao);
            assert_eq!(ret - jt(&an), 0xf1, "{name}: Y7a now lands on the timer, before the return");
            assert_eq!(a.va + 0x8f, jt(&an), "{name}: Y7a timer address");
            assert_eq!(b.va + 0x78, ret, "{name}: Y7b's block sits 0x78 before the routine's return");
            let (bo, bn) = (hex_bytes(&b.original).unwrap(), hex_bytes(&b.new).unwrap());
            assert_eq!((bo.len(), bn.len()), (56, 56), "{name}: Y7b");
            assert_eq!(&bn[..5], &[0x83, 0x7b, 0x6c, 0x00, 0x74], "{name}: Y7b tests the length first");
            assert_eq!(b.va + 6 + bn[5] as u32, ret, "{name}: Y7b returns where the original je did");
            assert_eq!(&bn[6..24], &bo[..18], "{name}: Y7b keeps the current-picture store and the position");
            assert_eq!((bo[48], bn[46]), (0xe8, 0xe8), "{name}: Y7b call");
            assert_eq!(rel_target(b.va, &bn, 46), rel_target(b.va, &bo, 48), "{name}: Y7b calls the same routine");
            assert_eq!(&bn[51..54], &[0x83, 0xc4, 0x10], "{name}: Y7b pops the draw's arguments");
            assert!(bn[54..].iter().all(|&x| x == 0x90), "{name}: Y7b ends in nops");
            by_table.push((a.va, a.new, b.va, b.original, b.new, a.effect, b.effect));
        }
        assert_eq!(by_table[1], by_table[2], "1.10 and GOG carry the same Y7");
        assert_eq!((&by_table[0].5, &by_table[0].6), (&by_table[1].5, &by_table[1].6), "same effect in every table");
    }

    /// P6's two short jumps land where the design says: `jc` on the saturating MOV, `jns` past
    /// the original `MOV EAX,EBX` at 00478cd2, on the epilogue at 00478cd4.
    #[test]
    fn p6_jumps_land_on_the_documented_addresses() {
        let t = load(tables::CSTORM_1_00A_EN).unwrap();
        let p = t.patch.iter().find(|p| p.id == "P6").unwrap();
        let b = hex_bytes(&p.new).unwrap();
        assert_eq!(b.len(), 22);
        let target = |at: usize| p.va as i64 + at as i64 + 2 + b[at + 1] as i8 as i64;
        assert_eq!(b[10], 0x72, "jc");
        assert_eq!(target(10), 0x00478ccc);
        assert_eq!(&b[16..21], &[0xbb, 0xff, 0xff, 0xff, 0x7f], "sat: mov ebx,0x7fffffff at 00478ccc");
        assert_eq!(p.va + 16, 0x00478ccc);
        assert_eq!(b[14], 0x79, "jns");
        assert_eq!(target(14), 0x00478cd4);
        assert_eq!(p.va + 22, 0x00478cd2, "the untouched MOV EAX,EBX follows");
    }

    /// D2's two short jumps land where design leg 15 says (1.10 addresses: the 1.00 table is
    /// the same bytes 0x40 lower): D2a's `je` on the existing `xor eax,eax; jmp` at 10016f9a,
    /// D2b's `jmp` back on the lookup's `push ebp` at 10016f1f, after `mov ebp,eax`.
    #[test]
    fn d2_jumps_land_on_the_documented_addresses() {
        let t = load(tables::CWARSDLL_1_10A_EN).unwrap();
        let p = |id: &str| t.patch.iter().find(|p| p.id == id).unwrap().clone();
        let (a, b) = (p("D2a"), p("D2b"));
        let (na, nb) = (hex_bytes(&a.new).unwrap(), hex_bytes(&b.new).unwrap());
        assert_eq!((a.va, na[0]), (0x10016f39, 0x74), "je");
        assert_eq!(a.va as i64 + 2 + na[1] as i8 as i64, 0x10016f9a);
        assert_eq!(b.va, 0x10016f42);
        assert_eq!(&nb[0..2], &[0x8b, 0xe8], "mov ebp,eax");
        assert_eq!(nb[2], 0xeb, "jmp");
        assert_eq!(b.va as i64 + 4 + nb[3] as i8 as i64, 0x10016f1f);
        assert!(nb[4..].iter().all(|&x| x == 0x90));
    }

    #[test]
    fn applies_and_refuses() {
        let mut b = crate::pe::tests::synthetic();
        b[0x400..0x402].copy_from_slice(&[0x74, 0x4b]);
        let pe = Pe::parse(&b).unwrap();
        let t = load(
            r#"
            [[patch]]
            id = "T1"
            va = 0x00401000
            original = "74 4b"
            new = "90 90"
            effect = "test"
            [[patch]]
            id = "T2"
            va = 0x00401010
            original = "00 00"
            new = "01 02"
            effect = "test"
            optional = true
            "#,
        )
        .unwrap();
        let applied = apply(&pe, &mut b, &t, &|p| !p.optional).unwrap();
        assert_eq!(applied, vec!["T1"]);
        assert_eq!(&b[0x400..0x402], &[0x90, 0x90]);
        assert_eq!(&b[0x410..0x412], &[0, 0], "optional patch not applied");
        // Applying again must refuse: the original bytes are gone, and the file is untouched.
        let before = b.clone();
        let err = apply(&pe, &mut b, &t, &|_| true).unwrap_err();
        assert!(matches!(err, Error::Verify(_)), "{err}");
        assert_eq!(b, before);
        assert_eq!(ranges(&t, &|_| true), vec![(0x401000, 2), (0x401010, 2)]);
    }
}
