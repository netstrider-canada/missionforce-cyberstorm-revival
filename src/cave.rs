//! The picture-fit change (patch P4 in `patches/cstorm-1.00a-en.toml`): a small block of code
//! added to the player's own copy of the game, in a new section, that hands the game's sizing,
//! placement and drawing to Revival's helper DLL, `CSFIT.DLL`, installed beside the game. The
//! picture is then drawn as large as the screen or window allows with nothing cut off, black
//! bars where the shapes differ, and in a window it follows the window as it is resized.
//!
//! The normative design is `docs/investigation/leg14-fit-zoom.md` (section "Design", D1 to D9);
//! it supersedes legs 5 and 11 for caves A, B, C, E1, E2, V1 and V2. Cave H is leg 5's (section
//! 5), patch P8 (the mouse mapping, exact for any ratio and origin) leg 11's; leg 2
//! (`leg2-engine.md`) documents the sizing function and the globals. The game's own stretch
//! modes are unreachable (its draw-mode variable is never written), so the scaling is done in
//! the DLL:
//!
//! - cave A (sizing function, site A): the hint line and the full-client flag as the game did,
//!   then the battle buffer from `fit_size` (as wide or tall as the client at the menus'
//!   factor, height 480..1200);
//! - cave B (placement's tail, site B): the two replaced instructions, then a tail jump to
//!   `fit_place`, which writes the fitted, centred draw rectangle and the game's "scaled" flag;
//! - site C (the one blit call): calls `fit_blit` instead of the game's copy blitter; unscaled it
//!   calls the game's blitter, scaled it renders the dirty part sharp or smoothed;
//! - caves E1, E2 (right-click menu, sites E1/E2): the cursor's buffer coordinate through
//!   `fit_scale_y` / `fit_scale_x`, then the window's position added as before;
//! - cave H (the hint line, sites H1/H2): the hint x is the middle of the drawn picture;
//! - sites V1, V2 (the movie window's two `MoveWindow` calls): call `fit_movie`, which moves the
//!   movie's frame to the draw rectangle and has MCI fill it.
//!
//! The DLL's six functions are imported through a second added section, `.lnci`, built by
//! [`Pe::add_import`]. The cave section `.lnch` is read + execute only; nothing in it is written
//! at run time. At offset 0x100 it holds a read-only table (D4) the DLL reads: a magic, the
//! smoothed-look flag, and the addresses of the game variables it uses. The launcher writes the
//! table when it rebuilds the executable.
//!
//! Register discipline: the game is built with Watcom, whose functions keep EBX, ESI, EDI and
//! EBP for the caller; the DLL keeps them too (the C calling convention). Every cave uses only
//! EAX, ECX and EDX for scratch, except where it reproduces the replaced instructions (cave A's
//! ESI and EBX, cave B's EBP, cave H's EBX), exactly as the original.

#![forbid(unsafe_code)]

use crate::error::{Error, Result};
use crate::pe::{Pe, IMPORT_SECTION_NAME, SECTION_CODE_EXEC_READ};

/// Where one edition of the game keeps the numbers and functions the caves use (absolute
/// addresses), and its nine sites. Read from the `[engine]` table and `[[site]]` entries of the
/// edition's executable patch file (design leg 7, section 2.1), so the same caves serve 1.00,
/// 1.10 and GOG. [`EngineMap::v100`] is the 1.00 map as constants, the oracle the 1.00 table is
/// tested against.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Engine {
    /// Screen position of the game window (written at creation and on WM_MOVE).
    pub win_x: u32,
    pub win_y: u32,
    /// Client width and height of the game window (written by WM_SIZE).
    pub client_w: u32,
    pub client_h: u32,
    /// Height of the hint line under the map (0 when it is on the menu bar).
    pub hint_h: u32,
    /// "The buffer is the whole client" flag.
    pub full_client: u32,
    /// "Hint line under the map" preference flag.
    pub hint_under_map: u32,
    /// A word placement clears on its way out (its tail's `MOV [word],EBP`).
    pub place_tail_word: u32,
    /// Back-buffer width and height.
    pub buf_w: u32,
    pub buf_h: u32,
    /// Where and how large the buffer is drawn in the window, and the "scaled" flag.
    pub draw_x: u32,
    pub draw_y: u32,
    pub draw_w: u32,
    pub draw_h: u32,
    pub scaled: u32,
    /// The copy blitter's function pointer (stdcall, 8 arguments).
    pub blit_ptr: u32,
    /// Returns the hint line height in EAX (no arguments).
    pub hint_height_fn: u32,
    /// The StretchBlt stand-in (stdcall, 10 arguments in WinGStretchBlt order, RET 0x28).
    pub stretch_fn: u32,
    /// Where site A's replacement jumps back to (the 480..1200 height clamp).
    pub site_a_resume: u32,
    /// Import slots (absolute addresses of the import table entries) of the four Windows
    /// functions caves V1 and V2 call: user32's GetClientRect, MoveWindow and wsprintfA, and
    /// winmm's mciSendStringA.
    pub imp_get_client_rect: u32,
    pub imp_move_window: u32,
    pub imp_wsprintf: u32,
    pub imp_mci_send_string: u32,
}

/// One redirected site: `CALL cave` (site A: `CALL cave_a; JMP resume`) padded with NOPs over
/// the original bytes, which are checked before anything is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    /// Short name, used in error messages ("site B").
    pub name: String,
    /// Absolute virtual address of the first replaced byte.
    pub va: u32,
    /// The original bytes.
    pub original: Vec<u8>,
}

/// One code site as a table's `[cybrid]` map lists it: its address and original bytes (hex).
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct CodeEntry {
    pub va: u32,
    pub original: String,
}

/// The `[cybrid]` map of an executable patch table, as written (design leg 19). Turned into a
/// checked [`Cybrid`] by [`Cybrid::from_entry`].
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct CybridEntry {
    /// The live career state (1.00 `004c25b0`); its availability set is at `+0x6fc7`.
    pub gs: u32,
    /// The variable holding the computer's (the Cybrids') side number.
    pub computer_side: u32,
    /// The game's `int test(gs, item)` (cdecl): bit `item` of the availability set.
    pub test_bit: u32,
    /// The game's `void set(gs, item, on)` (cdecl).
    pub set_bit: u32,
    /// The message routine the kill site calls with (0x1a2, 0xa).
    pub message: u32,
    /// The player design table (23 records of 0x2f bytes, then a zero first dword).
    pub player_table: u32,
    /// The enemy design table (Cybrid records of the same size, then a zero first dword).
    pub enemy_table: u32,
    /// How many enemy records have a Cybrid chassis (9 to 17): 49 on 1.00, 51 on 1.10 and GOG.
    pub cybrid_records: u32,
    /// The kill site's last 12 bytes: `push 0xa; push 0x1a2; call message`.
    pub kill_site: CodeEntry,
    /// The instruction after the kill site's `add esp,8`.
    pub kill_resume: u32,
    /// The shop builder's two `call test_bit` (5 bytes each).
    pub shop_calls: Vec<CodeEntry>,
    /// The ten instructions naming the player table, each whole.
    pub table_refs: Vec<CodeEntry>,
    /// Group L's site: the store `mov [ebx+0x3e3],eax` near the start of the routine that opens
    /// Available Components on the Herc upgrade screen (1.00 `0041b1c4`).
    pub lock_site: CodeEntry,
    /// The chassis byte of the upgrade screen's Herc 0 (1.00 `004a4175`); Herc n's is at
    /// `chassis_base + n * 0x10b`.
    pub chassis_base: u32,
}

/// Records in the game's player design table (design leg 19, S1).
pub const PLAYER_RECORDS: usize = 23;
/// Size of one design record, player and enemy alike (leg 19d c.2).
pub const RECORD_LEN: usize = 0x2f;
/// Offset in the section of cave K (the defeat record): right after the picture-fit part, so the
/// picture-fit caves and the CSF1 table at 0x100 do not move.
pub const CAVE_K_OFF: usize = SECTION_LEN;
/// Offset of cave A (the shop's availability test), present with `cybrids_for_sale` only.
pub const CAVE_A_OFF: usize = 0x180;
/// Offset of the combined design table (S1), present with `cybrids_for_sale` only.
pub const DESIGN_TABLE_OFF: usize = 0x200;
/// First and last item of the Cybrid chassis bits (slot 0 starts at 151; chassis 9 to 17).
pub const CHASSIS_ITEMS: (u32, u32) = (160, 168);
/// First and last item of the Cybrid batteries (slot 6 starts at 401; parts 25 to 32).
pub const BATTERY_ITEMS: (u32, u32) = (426, 433);
/// A chassis item minus this is its defeat record item (chassis - 8: items 1 to 9).
pub const DEFEAT_ITEM_OFFSET: u32 = 159;
/// Site L's original bytes, every edition: `mov [ebx+0x3e3],eax` (leg 19d d.2).
pub const LOCK_SITE_ORIGINAL: [u8; 6] = [0x89, 0x83, 0xe3, 0x03, 0x00, 0x00];
/// The battery slot of a Herc (its parts start at item 401; leg 19d d.4, the game's slot table at
/// 1.00 `0048d6f8`).
pub const BATTERY_SLOT: u8 = 6;
/// The size of one Herc record in the upgrade screen's copy of the career state.
pub const HERC_RECORD_LEN: u32 = 0x10b;
/// The added section's size limit: with it the import section `.lnci` always lands on the next
/// page, so the import slots, and with them the picture-fit caves' bytes, never move.
pub const SECTION_MAX: usize = 0x1000;

/// The checked Cybrid map of one edition (design leg 19, sections K and S).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cybrid {
    pub gs: u32,
    pub computer_side: u32,
    pub test_bit: u32,
    pub set_bit: u32,
    pub message: u32,
    pub player_table: u32,
    pub enemy_table: u32,
    pub cybrid_records: usize,
    /// Site Y6: the kill site's 12 bytes.
    pub kill: Site,
    pub kill_resume: u32,
    /// S3: the shop builder's two availability-test calls.
    pub shop_calls: Vec<Site>,
    /// S2: the ten instructions naming the player table.
    pub table_refs: Vec<Site>,
    /// Group L's site: `mov [ebx+0x3e3],eax` (6 bytes), the row being stored by the routine that
    /// opens Available Components.
    pub lock: Site,
    /// The chassis byte of the upgrade screen's Herc 0; Herc n's is `n * 0x10b` further.
    pub chassis_base: u32,
}

impl Cybrid {
    /// Check and convert a table's `[cybrid]` map: the kill site is `push 0xa; push 0x1a2; call
    /// message` and `kill_resume` follows its `add esp,8`; there are two shop calls and both
    /// call `test_bit`; there are ten table references and each names `player_table` exactly
    /// once; no two sites overlap.
    pub fn from_entry(c: &CybridEntry) -> Result<Cybrid> {
        let site = |name: String, e: &CodeEntry| -> Result<Site> {
            Ok(Site { name, va: e.va, original: crate::patch::hex_bytes(&e.original)? })
        };
        let m = Cybrid {
            gs: c.gs,
            computer_side: c.computer_side,
            test_bit: c.test_bit,
            set_bit: c.set_bit,
            message: c.message,
            player_table: c.player_table,
            enemy_table: c.enemy_table,
            cybrid_records: c.cybrid_records as usize,
            kill: site("site Y6".into(), &c.kill_site)?,
            kill_resume: c.kill_resume,
            shop_calls: c.shop_calls.iter().enumerate().map(|(i, e)| site(format!("shop call {}", i + 1), e)).collect::<Result<_>>()?,
            table_refs: c.table_refs.iter().enumerate().map(|(i, e)| site(format!("table reference {}", i + 1), e)).collect::<Result<_>>()?,
            lock: site("site L".into(), &c.lock_site)?,
            chassis_base: c.chassis_base,
        };
        m.check()?;
        Ok(m)
    }

    /// The consistency checks of [`Cybrid::from_entry`].
    pub fn check(&self) -> Result<()> {
        let bad = |what: &str| Err(Error::Format(format!("cybrid map: {what}")));
        let call_target = |s: &Site, at: usize| -> Option<u32> {
            let b = s.original.get(at..at + 5)?;
            (b[0] == 0xe8).then(|| (s.va + at as u32 + 5).wrapping_add(u32::from_le_bytes([b[1], b[2], b[3], b[4]])))
        };
        let k = &self.kill.original;
        if k.len() != 12 || k[..7] != [0x6a, 0x0a, 0x68, 0xa2, 0x01, 0x00, 0x00] || call_target(&self.kill, 7) != Some(self.message) {
            return bad("the kill site is not push 0xa; push 0x1a2; call message");
        }
        if self.kill_resume != self.kill.va + 12 + 3 {
            return bad("kill_resume is not the instruction after the kill site's add esp,8");
        }
        if self.shop_calls.len() != 2 || self.shop_calls.iter().any(|s| s.original.len() != 5 || call_target(s, 0) != Some(self.test_bit)) {
            return bad("the shop builder's two calls do not both call test_bit");
        }
        if self.table_refs.len() != 10 {
            return bad("there must be exactly ten player-table references");
        }
        for s in &self.table_refs {
            if operand_at(&s.original, self.player_table).is_none() {
                return bad(&format!("{} does not name the player table exactly once", s.name));
            }
        }
        if self.lock.original != LOCK_SITE_ORIGINAL {
            return bad("site L is not mov [ebx+0x3e3],eax");
        }
        if self.cybrid_records == 0 || self.cybrid_records > 100 - PLAYER_RECORDS {
            return bad("cybrid_records is out of range");
        }
        let mut r = self.ranges(true);
        r.sort();
        if !r.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0) {
            return bad("two sites overlap");
        }
        Ok(())
    }

    /// The patched ranges (absolute VA, length): the kill site and site L always, the shop calls
    /// and the table references only with `shop` (`cybrids_for_sale`).
    pub fn ranges(&self, shop: bool) -> Vec<(u32, u32)> {
        let mut r = vec![(self.kill.va, self.kill.original.len() as u32), (self.lock.va, self.lock.original.len() as u32)];
        if shop {
            r.extend(self.shop_calls.iter().chain(&self.table_refs).map(|s| (s.va, s.original.len() as u32)));
        }
        r
    }
}

/// Where in `instr` the 4-byte address `addr` sits, when it appears exactly once.
fn operand_at(instr: &[u8], addr: u32) -> Option<usize> {
    let a = addr.to_le_bytes();
    let mut hits = (0..instr.len().saturating_sub(3)).filter(|&i| instr[i..i + 4] == a);
    let first = hits.next()?;
    hits.next().is_none().then_some(first)
}

/// S1, the combined design table: the [`PLAYER_RECORDS`] player records as they are, then every
/// enemy record whose chassis byte (`+0x18`) is 9 to 17, in the enemy table's order, with its
/// bytes `+0x04` to `+0x17` set to zero (the player-record form), then [`RECORD_LEN`] zero
/// bytes. `player` and `enemy` are the bytes from each table's first record onwards (each walk
/// stops at the first record whose first dword is 0). Refuses when the player table does not
/// hold exactly 23 records, when the enemy table does not hold exactly `cybrid_records` Cybrid
/// records, or when a table runs past its bytes.
pub fn design_table(player: &[u8], enemy: &[u8], cybrid_records: usize) -> Result<Vec<u8>> {
    let walk = |b: &[u8], what: &str| -> Result<Vec<Vec<u8>>> {
        let mut out = Vec::new();
        for i in 0.. {
            let rec = b.get(i * RECORD_LEN..(i + 1) * RECORD_LEN).ok_or_else(|| Error::Verify(format!("the {what} design table runs past the file")))?;
            if rec[..4] == [0, 0, 0, 0] {
                break;
            }
            if i >= 200 {
                return Err(Error::Verify(format!("the {what} design table has no end")));
            }
            out.push(rec.to_vec());
        }
        Ok(out)
    };
    let p = walk(player, "player")?;
    if p.len() != PLAYER_RECORDS {
        return Err(Error::Verify(format!("the player design table holds {} records, expected {PLAYER_RECORDS}", p.len())));
    }
    let cy: Vec<Vec<u8>> = walk(enemy, "enemy")?.into_iter().filter(|r| (9..=17).contains(&r[0x18])).collect();
    if cy.len() != cybrid_records {
        return Err(Error::Verify(format!("the enemy design table holds {} Cybrid records, expected {cybrid_records}", cy.len())));
    }
    let mut t = Vec::with_capacity((p.len() + cy.len() + 1) * RECORD_LEN);
    for r in p {
        t.extend_from_slice(&r);
    }
    for mut r in cy {
        r[0x04..0x18].fill(0);
        t.extend_from_slice(&r);
    }
    t.extend_from_slice(&[0; RECORD_LEN]);
    Ok(t)
}

/// An edition's engine addresses and its nine sites.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineMap {
    /// The Cybrid map (design leg 19): caves K and A, the combined table and their sites.
    pub cybrid: Cybrid,
    pub engine: Engine,
    /// Site A: the full-client branch of the sizing function (43 bytes).
    pub a: Site,
    /// Site B: placement's tail (`XOR EBP,EBP; MOV [word],EBP`).
    pub b: Site,
    /// Site C: the one blit call, `CALL dword ptr [blit_ptr]`.
    pub c: Site,
    /// Site E1: the right-click menu's y, `MOV EAX,[ESP+0x10]; ADD EAX,[win_y]`.
    pub e1: Site,
    /// Site E2: the right-click menu's x, `MOV EAX,[ESP+0x10]; ADD EAX,[win_x]`.
    pub e2: Site,
    /// Site H1: the hint's x, `MOV EAX,[buf_w]; ADD EBX,EAX` (EBX holds DRAW_X).
    pub h1: Site,
    /// Site H2: the same in the twin hint function.
    pub h2: Site,
    /// Site V1: the movie window's move when a movie opens, `CALL dword ptr CS:[MoveWindow]`.
    pub v1: Site,
    /// Site V2: the same move on the main window's WM_SIZE while a movie plays.
    pub v2: Site,
}

/// Site A's length: `call` + `jmp` must fit, and the bytes up to the resume point are replaced.
pub const SITE_A_LEN: usize = 43;

impl EngineMap {
    /// The English v1.00 map (leg 2 and leg 5), as constants.
    pub fn v100() -> EngineMap {
        let site = |name: &str, va: u32, original: &[u8]| Site { name: name.into(), va, original: original.to_vec() };
        let refs: [(u32, &[u8]); 10] = [
            (0x0043f22c, &[0x83, 0xb8, 0x00, 0x83, 0x49, 0x00, 0x00]), // cmp dword [eax+00498300],0
            (0x0043f235, &[0x05, 0x00, 0x83, 0x49, 0x00]), // add eax,00498300
            (0x0043f3f8, &[0x05, 0x00, 0x83, 0x49, 0x00]),
            (0x0043f486, &[0x83, 0xb8, 0x00, 0x83, 0x49, 0x00, 0x00]),
            (0x0043f49b, &[0x8d, 0xb0, 0x00, 0x83, 0x49, 0x00]), // lea esi,[eax+00498300]
            (0x0043f4b8, &[0x05, 0x00, 0x83, 0x49, 0x00]),
            (0x0043f640, &[0x8d, 0xb0, 0x00, 0x83, 0x49, 0x00]),
            (0x0043f8cc, &[0x05, 0x00, 0x83, 0x49, 0x00]),
            (0x0043f99b, &[0x8b, 0xb8, 0x00, 0x83, 0x49, 0x00]), // mov edi,[eax+00498300]
            (0x0043f9c3, &[0x05, 0x00, 0x83, 0x49, 0x00]),
        ];
        EngineMap {
            cybrid: Cybrid {
                gs: 0x004c25b0,
                computer_side: 0x004cc04e,
                test_bit: 0x0043aece,
                set_bit: 0x0043af22,
                message: 0x00467c09,
                player_table: 0x00498300,
                enemy_table: 0x00498914,
                cybrid_records: 49,
                // push 0xa; push 0x1a2; call 00467c09
                kill: site("site Y6", 0x00459c08, &[0x6a, 0x0a, 0x68, 0xa2, 0x01, 0x00, 0x00, 0xe8, 0xf5, 0xdf, 0x00, 0x00]),
                kill_resume: 0x00459c17,
                shop_calls: vec![
                    site("shop call 1", 0x0043f1f4, &[0xe8, 0xd5, 0xbc, 0xff, 0xff]), // call 0043aece
                    site("shop call 2", 0x0043f359, &[0xe8, 0x70, 0xbb, 0xff, 0xff]),
                ],
                table_refs: refs.iter().enumerate().map(|(i, (va, b))| site(&format!("table reference {}", i + 1), *va, b)).collect(),
                lock: site("site L", 0x0041b1c4, &LOCK_SITE_ORIGINAL),
                chassis_base: 0x004a4175,
            },
            engine: Engine {
                win_x: 0x0050ae74,
                win_y: 0x0050ae78,
                client_w: 0x0050ae7c,
                client_h: 0x0050ae80,
                hint_h: 0x0050ae8c,
                full_client: 0x0050ae90,
                hint_under_map: 0x0050aee0,
                place_tail_word: 0x0049e05c,
                buf_w: 0x0050c1d8,
                buf_h: 0x0050c1dc,
                draw_x: 0x0050c1f4,
                draw_y: 0x0050c1f8,
                draw_w: 0x0050c1fc,
                draw_h: 0x0050c200,
                scaled: 0x0050c204,
                blit_ptr: 0x0050cddc,
                hint_height_fn: 0x00470a52,
                stretch_fn: 0x0047a9f0,
                site_a_resume: 0x004726a9,
                imp_get_client_rect: 0x0050d3c8,
                imp_move_window: 0x0050d414,
                imp_wsprintf: 0x0050d47c,
                imp_mci_send_string: 0x0050d0a4,
            },
            a: site(
                "site A",
                0x0047267e,
                &[
                    0x8b, 0x35, 0x7c, 0xae, 0x50, 0x00, // mov esi,[0050ae7c]
                    0x8b, 0x1d, 0x80, 0xae, 0x50, 0x00, // mov ebx,[0050ae80]
                    0xc7, 0x05, 0x90, 0xae, 0x50, 0x00, 0x01, 0x00, 0x00, 0x00, // mov dword [0050ae90],1
                    0x83, 0x3d, 0xe0, 0xae, 0x50, 0x00, 0x00, // cmp dword [0050aee0],0
                    0x74, 0x0c, // jz 004726a9
                    0xe8, 0xb0, 0xe3, 0xff, 0xff, // call 00470a52
                    0xa3, 0x8c, 0xae, 0x50, 0x00, // mov [0050ae8c],eax
                    0x29, 0xc3, // sub ebx,eax
                ],
            ),
            b: site("site B", 0x004728ef, &[0x31, 0xed, 0x89, 0x2d, 0x5c, 0xe0, 0x49, 0x00]),
            c: site("site C", 0x0047afde, &[0xff, 0x15, 0xdc, 0xcd, 0x50, 0x00]),
            e1: site("site E1", 0x00471b61, &[0x8b, 0x44, 0x24, 0x10, 0x03, 0x05, 0x78, 0xae, 0x50, 0x00]),
            e2: site("site E2", 0x00471b72, &[0x8b, 0x44, 0x24, 0x10, 0x03, 0x05, 0x74, 0xae, 0x50, 0x00]),
            h1: site("site H1", 0x00470bad, &[0xa1, 0xd8, 0xc1, 0x50, 0x00, 0x01, 0xc3]),
            h2: site("site H2", 0x00470c0f, &[0xa1, 0xd8, 0xc1, 0x50, 0x00, 0x01, 0xc3]),
            v1: site("site V1", 0x0046f85a, &[0x2e, 0xff, 0x15, 0x14, 0xd4, 0x50, 0x00]),
            v2: site("site V2", 0x0046f67a, &[0x2e, 0xff, 0x15, 0x14, 0xd4, 0x50, 0x00]),
        }
    }

    /// Build the map from an executable patch table's `[engine]` and `[[site]]` entries, and
    /// check it is self-consistent: every site's original bytes must name the addresses the
    /// map says (site A's call reaches the hint function and its jump the resume point, site B
    /// writes the tail word, C calls through the blitter pointer, E1/E2 add the window's y/x,
    /// H1/H2 read the buffer width, V1/V2 call MoveWindow), so a typing slip in a table is
    /// refused, not run.
    pub fn from_table(t: &crate::patch::Table) -> Result<EngineMap> {
        let engine = t.engine.clone().ok_or_else(|| Error::Format("patch table has no [engine] map".into()))?;
        let get = |id: &str| -> Result<Site> {
            let mut found = t.site.iter().filter(|s| s.id == id);
            let s = found.next().ok_or_else(|| Error::Format(format!("patch table has no site {id}")))?;
            if found.next().is_some() {
                return Err(Error::Format(format!("patch table names site {id} twice")));
            }
            Ok(Site { name: format!("site {id}"), va: s.va, original: crate::patch::hex_bytes(&s.original)? })
        };
        let cybrid = Cybrid::from_entry(t.cybrid.as_ref().ok_or_else(|| Error::Format("patch table has no [cybrid] map".into()))?)?;
        let m = EngineMap {
            cybrid,
            engine,
            a: get("A")?,
            b: get("B")?,
            c: get("C")?,
            e1: get("E1")?,
            e2: get("E2")?,
            h1: get("H1")?,
            h2: get("H2")?,
            v1: get("V1")?,
            v2: get("V2")?,
        };
        if t.site.len() != 9 {
            return Err(Error::Format(format!("patch table has {} sites, expected 9", t.site.len())));
        }
        m.check()?;
        Ok(m)
    }

    /// The consistency checks of [`EngineMap::from_table`].
    pub fn check(&self) -> Result<()> {
        let e = &self.engine;
        let bad = |what: &str| Err(Error::Format(format!("engine map: {what}")));
        let u32_at = |b: &[u8], at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
        let a = &self.a.original;
        if a.len() != SITE_A_LEN || a[29] != 0x74 || a[31] != 0xe8 {
            return bad("site A is not the 43-byte sizing branch");
        }
        if self.a.va + 29 + 2 + u32::from(a[30]) != e.site_a_resume {
            return bad("site A's jump does not reach site_a_resume");
        }
        let call_to = (self.a.va + 31 + 5).wrapping_add(u32_at(a, 32).unwrap_or(0));
        if call_to != e.hint_height_fn {
            return bad("site A's call does not reach hint_height_fn");
        }
        if u32_at(a, 2) != Some(e.client_w) || u32_at(a, 8) != Some(e.client_h) || u32_at(a, 14) != Some(e.full_client)
            || u32_at(a, 24) != Some(e.hint_under_map) || u32_at(a, 37) != Some(e.hint_h)
        {
            return bad("site A's operands differ from the map");
        }
        if self.b.original.len() != 8 || u32_at(&self.b.original, 4) != Some(e.place_tail_word) {
            return bad("site B does not write place_tail_word");
        }
        if self.c.original.get(..2) != Some(&[0xff, 0x15][..]) || u32_at(&self.c.original, 2) != Some(e.blit_ptr) {
            return bad("site C does not call through blit_ptr");
        }
        if u32_at(&self.e1.original, 6) != Some(e.win_y) || u32_at(&self.e2.original, 6) != Some(e.win_x) {
            return bad("sites E1/E2 do not add win_y/win_x");
        }
        if u32_at(&self.h1.original, 1) != Some(e.buf_w) || self.h1.original != self.h2.original {
            return bad("sites H1/H2 do not read buf_w");
        }
        if self.v1.original.get(..3) != Some(&[0x2e, 0xff, 0x15][..])
            || u32_at(&self.v1.original, 3) != Some(e.imp_move_window)
            || self.v1.original.len() != 7
            || self.v1.original != self.v2.original
        {
            return bad("sites V1/V2 do not call MoveWindow");
        }
        for s in self.call_sites_unplaced() {
            if s.original.len() < 5 {
                return bad("a call site is shorter than a call");
            }
        }
        self.cybrid.check()?;
        let mut r = self.ranges();
        r.extend(self.cybrid.ranges(true));
        r.sort();
        if !r.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0) {
            return bad("two sites overlap");
        }
        Ok(())
    }

    /// Every site but A, in table order.
    fn call_sites_unplaced(&self) -> [&Site; 8] {
        [&self.b, &self.c, &self.e1, &self.e2, &self.h1, &self.h2, &self.v1, &self.v2]
    }

    /// Every patched range (absolute VA, length), for relocation clean-up and overlap checks.
    pub fn ranges(&self) -> Vec<(u32, u32)> {
        let mut r = vec![(self.a.va, self.a.original.len() as u32)];
        for s in self.call_sites_unplaced() {
            r.push((s.va, s.original.len() as u32));
        }
        r
    }
}

/// Name of the added code section.
pub const SECTION_NAME: &str = ".lnch";
/// Offset of the table within the section; the caves are padded with int3 up to it (D4).
pub const TABLE_OFF: usize = 0x100;
/// The picture-fit part's length: its caves and the table (0x40 bytes) (D4). Design leg 19's
/// caves and table follow it, from [`CAVE_K_OFF`]; the picture-fit part never moves.
pub const SECTION_LEN: usize = 0x140;
/// The table's magic, `CSF1`.
pub const TABLE_MAGIC: &[u8; 4] = b"CSF1";
/// The table's flags bit for the smoothed look.
pub const FLAG_SMOOTH: u32 = 1;
/// The helper DLL the rebuilt executable imports.
pub const DLL_NAME: &str = "CSFIT.DLL";
/// The DLL's functions the caves and sites call, in import order (D5).
pub const IMPORTS: [&str; 6] = ["fit_size", "fit_place", "fit_blit", "fit_scale_x", "fit_scale_y", "fit_movie"];

/// The absolute addresses of the six import slots in `.lnci`, one per [`IMPORTS`] name: a
/// `call dword [slot]` reaches that DLL function once the loader has filled the slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slots {
    pub fit_size: u32,
    pub fit_place: u32,
    pub fit_blit: u32,
    pub fit_scale_x: u32,
    pub fit_scale_y: u32,
    pub fit_movie: u32,
}

impl Slots {
    /// The slots from the addresses [`Pe::add_import`] returns for [`IMPORTS`], in that order.
    pub fn from_vec(v: &[u32]) -> Result<Slots> {
        match v {
            &[fit_size, fit_place, fit_blit, fit_scale_x, fit_scale_y, fit_movie] => {
                Ok(Slots { fit_size, fit_place, fit_blit, fit_scale_x, fit_scale_y, fit_movie })
            }
            _ => Err(Error::Verify(format!("expected {} import slots, got {}", IMPORTS.len(), v.len()))),
        }
    }
}

/// The section's layout: offsets of each cave and of the table within the section.
pub struct Layout {
    pub cave_a: usize,
    pub cave_b: usize,
    pub cave_e1: usize,
    pub cave_e2: usize,
    pub cave_h: usize,
    pub table: usize,
}

/// A tiny x86-32 emitter with label fix-ups, enough for the caves.
struct Asm {
    code: Vec<u8>,
    base: u32,
    /// (position of the rel8 byte, target label id)
    rel8: Vec<(usize, usize)>,
    labels: Vec<Option<usize>>,
}

impl Asm {
    /// An empty emitter for code placed at absolute address `base`.
    fn new(base: u32) -> Self {
        Asm { code: Vec::new(), base, rel8: Vec::new(), labels: Vec::new() }
    }
    /// The offset of the next byte.
    fn pos(&self) -> usize {
        self.code.len()
    }
    /// The absolute address of the next byte.
    fn va(&self) -> u32 {
        self.base + self.code.len() as u32
    }
    /// Raw bytes.
    fn emit(&mut self, b: &[u8]) {
        self.code.extend_from_slice(b);
    }
    /// An opcode followed by an absolute 32-bit address operand.
    fn op_abs(&mut self, op: &[u8], addr: u32) {
        self.emit(op);
        self.emit(&addr.to_le_bytes());
    }
    /// A new, unplaced label.
    fn label(&mut self) -> usize {
        self.labels.push(None);
        self.labels.len() - 1
    }
    /// Place label `l` at the next byte.
    fn place(&mut self, l: usize) {
        self.labels[l] = Some(self.pos());
    }
    /// A short conditional/unconditional jump: `opcode rel8`.
    fn jump8(&mut self, opcode: u8, l: usize) {
        self.emit(&[opcode, 0]);
        self.rel8.push((self.pos() - 1, l));
    }
    /// `call rel32` to an absolute address.
    fn call(&mut self, target: u32) {
        let next = self.va() + 5;
        self.emit(&[0xe8]);
        self.emit(&target.wrapping_sub(next).to_le_bytes());
    }
    /// The code with every short jump resolved.
    fn finish(mut self) -> Vec<u8> {
        for (at, l) in &self.rel8 {
            let target = self.labels[*l].expect("label placed");
            let disp = target as isize - (*at as isize + 1);
            assert!((-128..=127).contains(&disp), "short jump out of range");
            self.code[*at] = disp as i8 as u8;
        }
        self.code
    }
}

/// The table at [`TABLE_OFF`] (D4): magic, flags (bit 0: smoothed), then the absolute addresses
/// of client_w, client_h, hint_h, full_client, buf_w, buf_h, draw_x, draw_y, draw_w, draw_h,
/// scaled, the blitter pointer and mciSendStringA's import slot, then a zero. 0x40 bytes.
pub fn table_bytes(smooth: bool, e: &Engine) -> [u8; 0x40] {
    let mut t = [0u8; 0x40];
    t[..4].copy_from_slice(TABLE_MAGIC);
    let flags = if smooth { FLAG_SMOOTH } else { 0 };
    let words = [
        flags,
        e.client_w,
        e.client_h,
        e.hint_h,
        e.full_client,
        e.buf_w,
        e.buf_h,
        e.draw_x,
        e.draw_y,
        e.draw_w,
        e.draw_h,
        e.scaled,
        e.blit_ptr,
        e.imp_mci_send_string,
        0,
    ];
    for (i, w) in words.iter().enumerate() {
        t[4 + 4 * i..8 + 4 * i].copy_from_slice(&w.to_le_bytes());
    }
    t
}

/// Assemble the section's contents placed at absolute `cave_va`, for the edition whose
/// addresses `e` holds, calling the DLL through the import slots `s`, with the table's smoothed
/// flag `smooth`. Deterministic: the same inputs give the same bytes. Always [`SECTION_LEN`]
/// bytes.
pub fn assemble(smooth: bool, cave_va: u32, e: &Engine, s: &Slots) -> (Vec<u8>, Layout) {
    let mut a = Asm::new(cave_va);

    // ---- cave A: the hint and full-client part as before, then the buffer from the DLL.
    let cave_a = a.pos();
    a.emit(&[0x31, 0xc0]); // xor eax,eax            (hint = 0)
    a.op_abs(&[0x83, 0x3d], e.hint_under_map); a.emit(&[0x00]); // cmp dword [HINT_UNDER_MAP],0
    let no_hint = a.label();
    a.jump8(0x74, no_hint); // je no_hint
    a.call(e.hint_height_fn); // call hint_height_fn   (EAX = hint height)
    a.place(no_hint);
    a.op_abs(&[0xa3], e.hint_h); // mov [HINT_H],eax
    a.op_abs(&[0xc7, 0x05], e.full_client); a.emit(&[1, 0, 0, 0]); // mov dword [FULL_CLIENT],1
    a.op_abs(&[0xff, 0x15], s.fit_size); // call dword [fit_size]  (EAX = BW, EDX = BH)
    a.emit(&[0x89, 0xc6]); // mov esi,eax
    a.emit(&[0x89, 0xd3]); // mov ebx,edx
    a.emit(&[0xc3]); // ret

    // ---- cave B: placement's two replaced instructions, then the DLL places the picture.
    let cave_b = a.pos();
    a.emit(&[0x31, 0xed]); // xor ebp,ebp            (replaced)
    a.op_abs(&[0x89, 0x2d], e.place_tail_word); // mov [tail word],ebp (replaced)
    a.op_abs(&[0xff, 0x25], s.fit_place); // jmp dword [fit_place] (returns to the game)

    // ---- caves E1, E2: the replaced MOV/ADD with the cursor's buffer coordinate scaled by the
    // DLL (the stack slot is one return address further away in here).
    let cave_e = |a: &mut Asm, slot: u32, win: u32| {
        let at = a.pos();
        a.emit(&[0x8b, 0x44, 0x24, 0x14]); // mov eax,[esp+0x14]
        a.emit(&[0x50]); // push eax
        a.op_abs(&[0xff, 0x15], slot); // call dword [fit_scale_y|fit_scale_x] (stdcall, 1 arg)
        a.op_abs(&[0x03, 0x05], win); // add eax,[WIN_Y|WIN_X]
        a.emit(&[0xc3]); // ret
        at
    };
    let cave_e1 = cave_e(&mut a, s.fit_scale_y, e.win_y);
    let cave_e2 = cave_e(&mut a, s.fit_scale_x, e.win_x);

    // ---- cave H: EBX (= DRAW_X) += DRAW_W / 2, for the centred hint text (TA_CENTER, P7a).
    let cave_h = a.pos();
    a.op_abs(&[0xa1], e.draw_w); // mov eax,[DRAW_W]
    a.emit(&[0xd1, 0xe8]); // shr eax,1
    a.emit(&[0x01, 0xc3]); // add ebx,eax
    a.emit(&[0xc3]); // ret

    let mut code = a.finish();
    assert!(code.len() < TABLE_OFF, "cave code must end before the table");
    code.resize(TABLE_OFF, 0xcc); // int3 padding: never reached
    code.extend_from_slice(&table_bytes(smooth, e));
    assert_eq!(code.len(), SECTION_LEN);
    (code, Layout { cave_a, cave_b, cave_e1, cave_e2, cave_h, table: TABLE_OFF })
}

/// The Cybrid part of the section (design leg 19), placed at `cave_va + CAVE_K_OFF`: cave K, and
/// with `design_table` (the S1 table, `cybrids_for_sale` on) cave A at [`CAVE_A_OFF`] and the
/// table at [`DESIGN_TABLE_OFF`], int3 between them. Without it the part ends at
/// [`CAVE_A_OFF`]. Deterministic. The bytes follow the picture-fit part, which is unchanged.
///
/// Cave K (site Y6; on entry ESI = the dead unit's Herc record, EDI = its sim object):
/// when the dead unit is the computer's, `set(gs, chassis - 8, 1)`; then, in every case, the
/// message the site showed (`push 0xa; push 0x1a2; call message; add esp,8`) and `ret`.
///
/// Cave A (S3; `int cave_a(gs, item)`, cdecl, the shop builder's test): items 426 to 433 (the
/// Cybrid batteries) give 1; items 160 to 168 (the Cybrid chassis) give `test(gs, item) &&
/// test(gs, item - 159)` (the bit the rank grants and the defeat record of that kind); any other
/// item gives `test(gs, item)`, through a tail jump with the stack untouched.
pub fn assemble_cybrid(cave_va: u32, c: &Cybrid, design_table: Option<&[u8]>) -> Vec<u8> {
    let mut a = Asm::new(cave_va + CAVE_K_OFF as u32);
    // ---- cave K
    a.emit(&[0x8b, 0x57, 0x08]); // mov edx,[edi+8]          (the dead unit's side)
    a.op_abs(&[0x3b, 0x15], c.computer_side); // cmp edx,[computer side]
    let show = a.label();
    a.jump8(0x75, show); // jne show                  (not the computer's: no record)
    a.emit(&[0x0f, 0xb6, 0x46, 0x12]); // movzx eax,byte [esi+0x12] (its chassis, 9 to 17 here)
    a.emit(&[0x83, 0xe8, 0x08]); // sub eax,8                (item 1 to 9)
    a.emit(&[0x6a, 0x01]); // push 1
    a.emit(&[0x50]); // push eax
    a.op_abs(&[0x68], c.gs); // push gs
    a.call(c.set_bit); // call set
    a.emit(&[0x83, 0xc4, 0x0c]); // add esp,0xc
    a.place(show);
    a.emit(&[0x6a, 0x0a]); // push 0xa                 (the site's own message, as before)
    a.emit(&[0x68, 0xa2, 0x01, 0x00, 0x00]); // push 0x1a2
    a.call(c.message); // call message
    a.emit(&[0x83, 0xc4, 0x08]); // add esp,8
    a.emit(&[0xc3]); // ret
    assert!(SECTION_LEN + a.pos() <= CAVE_A_OFF, "cave K must end before cave A");
    let Some(table) = design_table else {
        let mut code = a.finish();
        code.resize(CAVE_A_OFF - CAVE_K_OFF, 0xcc);
        return code;
    };
    while SECTION_LEN + a.pos() < CAVE_A_OFF {
        a.emit(&[0xcc]);
    }
    // ---- cave A
    let (plain, chassis, done) = (a.label(), a.label(), a.label());
    a.emit(&[0x8b, 0x44, 0x24, 0x08]); // mov eax,[esp+8]          (item)
    a.emit(&[0x3d]); a.emit(&BATTERY_ITEMS.0.to_le_bytes()); // cmp eax,426
    a.jump8(0x7c, chassis); // jl chassis
    a.emit(&[0x3d]); a.emit(&BATTERY_ITEMS.1.to_le_bytes()); // cmp eax,433
    a.jump8(0x7f, chassis); // jg chassis
    a.emit(&[0xb8, 0x01, 0x00, 0x00, 0x00]); // mov eax,1                (a Cybrid battery: known)
    a.emit(&[0xc3]); // ret
    a.place(chassis);
    a.emit(&[0x3d]); a.emit(&CHASSIS_ITEMS.0.to_le_bytes()); // cmp eax,160
    a.jump8(0x7c, plain); // jl plain
    a.emit(&[0x3d]); a.emit(&CHASSIS_ITEMS.1.to_le_bytes()); // cmp eax,168
    a.jump8(0x7f, plain); // jg plain
    a.emit(&[0x50]); // push eax                 (item)
    a.emit(&[0xff, 0x74, 0x24, 0x08]); // push dword [esp+8]        (gs)
    a.call(c.test_bit); // call test
    a.emit(&[0x83, 0xc4, 0x08]); // add esp,8
    a.emit(&[0x85, 0xc0]); // test eax,eax
    a.jump8(0x74, done); // je done                  (the rank's chassis bit is clear: 0)
    a.emit(&[0x8b, 0x44, 0x24, 0x08]); // mov eax,[esp+8]          (item)
    a.emit(&[0x2d]); a.emit(&DEFEAT_ITEM_OFFSET.to_le_bytes()); // sub eax,159  (the defeat record item)
    a.emit(&[0x50]); // push eax
    a.emit(&[0xff, 0x74, 0x24, 0x08]); // push dword [esp+8]        (gs)
    a.call(c.test_bit); // call test
    a.emit(&[0x83, 0xc4, 0x08]); // add esp,8
    a.place(done);
    a.emit(&[0xc3]); // ret
    a.place(plain);
    a.emit(&[0xe9]); // jmp test                  (tail jump: test sees (gs, item))
    let next = a.va() + 4;
    a.emit(&c.test_bit.wrapping_sub(next).to_le_bytes());
    let mut code = a.finish();
    assert!(SECTION_LEN + code.len() <= DESIGN_TABLE_OFF, "cave A must end before the design table");
    code.resize(DESIGN_TABLE_OFF - CAVE_K_OFF, 0xcc);
    code.extend_from_slice(table);
    code
}

/// Where cave L (group L) sits in the section: after everything else, so nothing before it moves.
/// Without the shop that is [`CAVE_A_OFF`] (the end of cave K's block; cave A is not there); with
/// it, the first 4-byte boundary after the combined design table of `design_len` bytes.
pub fn cave_l_off(design_len: Option<usize>) -> usize {
    match design_len {
        None => CAVE_A_OFF,
        Some(n) => (DESIGN_TABLE_OFF + n + 3) & !3,
    }
}

/// Cave L, the parts lock (design leg 19, group L), placed at absolute `va`. Site L, the store
/// `mov [ebx+0x3e3],eax` in the routine that opens Available Components on the Herc upgrade
/// screen, calls it with EBX = the screen and EAX = the clicked row (0 to 22). It reads the
/// Herc's chassis byte (`[ebx+0x3dc]` is the Herc's index, its chassis byte is at
/// `chassis_base + index * 0x10b`).
///
/// - Chassis outside 9 to 17 (a human Herc): the replaced store, then back: the list opens.
/// - Locked form (`refit` false), chassis 9 to 17: refuse. The return into the routine is dropped
///   and the routine's own `pop ebx; ret` is done here, so it returns to the screen's dispatcher
///   as if it had run, with no list opened, nothing bought and no message.
/// - Refit form (`refit` true), chassis 9 to 17: refuse only for the battery row. The routine
///   maps a row to its slot through the screen's row table (`[ebx+0x3cc]`, 12 bytes a row, the
///   slot in the row's first dword; built by the game for the Herc's present slots), so the row's
///   slot is read from there and compared with [`BATTERY_SLOT`]; any other row opens the list,
///   which the game itself limits to parts researched and within the rank.
///
/// Uses EDX (and ECX in the refit form) as scratch; EAX is kept for the store. Deterministic.
pub fn assemble_cave_l(va: u32, c: &Cybrid, refit: bool) -> Vec<u8> {
    let mut a = Asm::new(va);
    let normal = a.label();
    a.emit(&[0x0f, 0xb6, 0x93, 0xdc, 0x03, 0x00, 0x00]); // movzx edx,byte [ebx+0x3dc] (the Herc's index)
    a.emit(&[0x69, 0xd2]); a.emit(&HERC_RECORD_LEN.to_le_bytes()); // imul edx,edx,0x10b
    a.op_abs(&[0x8a, 0x92], c.chassis_base); // mov dl,[edx+chassis_base] (its chassis)
    a.emit(&[0x80, 0xea, 0x09]); // sub dl,9
    a.emit(&[0x80, 0xfa, 0x08]); // cmp dl,8
    a.jump8(0x77, normal); // ja normal               (not a Cybrid: the list opens)
    if refit {
        a.emit(&[0x8b, 0x93, 0xcc, 0x03, 0x00, 0x00]); // mov edx,[ebx+0x3cc]     (the row table)
        a.emit(&[0x8d, 0x0c, 0x40]); // lea ecx,[eax+eax*2]
        a.emit(&[0x83, 0x3c, 0x8a, BATTERY_SLOT]); // cmp dword [edx+ecx*4],6 (the row's slot)
        a.jump8(0x75, normal); // jne normal              (not the battery: the list opens)
    }
    a.emit(&[0x83, 0xc4, 0x04]); // add esp,4                (drop the return into the routine)
    a.emit(&[0x5b]); // pop ebx                  (the routine's own epilogue)
    a.emit(&[0xc3]); // ret                      (back to the dispatcher)
    a.place(normal);
    a.emit(&[0x89, 0x83, 0xe3, 0x03, 0x00, 0x00]); // mov [ebx+0x3e3],eax     (the replaced store)
    a.emit(&[0xc3]); // ret
    a.finish()
}

/// The replacement bytes for site Y6: `call cave_k`, then `jmp short` to `kill_resume` (over the
/// site's `add esp,8`, which cave K does itself), padded with NOPs to 12 bytes.
pub fn site_kill_bytes(c: &Cybrid, cave_k_va: u32) -> Vec<u8> {
    let va = c.kill.va;
    let mut b = vec![0x90u8; c.kill.original.len()];
    b[0] = 0xe8;
    b[1..5].copy_from_slice(&cave_k_va.wrapping_sub(va + 5).to_le_bytes());
    b[5] = 0xeb;
    let disp = c.kill_resume as i64 - (va as i64 + 7);
    assert!((0..=127).contains(&disp), "kill_resume out of short-jump range");
    b[6] = disp as u8;
    b
}

/// The replacement bytes for one S2 table reference: the instruction with its player-table
/// operand replaced by `table_va`.
pub fn table_ref_bytes(s: &Site, player_table: u32, table_va: u32) -> Vec<u8> {
    let mut b = s.original.clone();
    let at = operand_at(&b, player_table).expect("checked by Cybrid::check");
    b[at..at + 4].copy_from_slice(&table_va.to_le_bytes());
    b
}

/// The replacement bytes for site A: `call cave_a; jmp resume` padded with NOPs to 43 bytes.
pub fn site_a_bytes(m: &EngineMap, cave_a_va: u32) -> [u8; SITE_A_LEN] {
    let mut b = [0x90u8; SITE_A_LEN];
    b[0] = 0xe8;
    b[1..5].copy_from_slice(&cave_a_va.wrapping_sub(m.a.va + 5).to_le_bytes());
    b[5] = 0xe9;
    b[6..10].copy_from_slice(&m.engine.site_a_resume.wrapping_sub(m.a.va + 10).to_le_bytes());
    b
}

/// The replacement bytes for a call site: `call cave` padded with NOPs to the site's length.
pub fn site_call_bytes(site: &Site, cave_va: u32) -> Vec<u8> {
    let mut b = vec![0x90u8; site.original.len()];
    b[0] = 0xe8;
    b[1..5].copy_from_slice(&cave_va.wrapping_sub(site.va + 5).to_le_bytes());
    b
}

/// The replacement bytes for a direct site: `call dword [slot]` (`ff 15 <slot>`) padded with
/// NOPs to the site's length (site C: 6 bytes, V1 and V2: 7).
pub fn site_slot_bytes(site: &Site, slot: u32) -> Vec<u8> {
    let mut b = vec![0x90u8; site.original.len()];
    b[0] = 0xff;
    b[1] = 0x15;
    b[2..6].copy_from_slice(&slot.to_le_bytes());
    b
}

/// Every site but A with its new bytes, for the section at `cave_va` and the slots `s`.
fn site_bytes<'m>(m: &'m EngineMap, l: &Layout, cave_va: u32, s: &Slots) -> [(&'m Site, Vec<u8>); 8] {
    let call = |site: &Site, cave: usize| site_call_bytes(site, cave_va + cave as u32);
    [
        (&m.b, call(&m.b, l.cave_b)),
        (&m.c, site_slot_bytes(&m.c, s.fit_blit)),
        (&m.e1, call(&m.e1, l.cave_e1)),
        (&m.e2, call(&m.e2, l.cave_e2)),
        (&m.h1, call(&m.h1, l.cave_h)),
        (&m.h2, call(&m.h2, l.cave_h)),
        (&m.v1, site_slot_bytes(&m.v1, s.fit_movie)),
        (&m.v2, site_slot_bytes(&m.v2, s.fit_movie)),
    ]
}

/// Add the cave section `.lnch` (caves and table) and the import section `.lnci` (`CSFIT.DLL`
/// and its six functions) to `bytes` (the whole executable, its fixed patches already applied)
/// and redirect all nine sites of the edition `m` describes, after checking every original byte
/// first (a failure leaves the file untouched). `smooth` sets the table's smoothed-look flag.
/// Also neutralises relocation entries inside the sites (D5).
///
/// Design leg 19: the section then holds cave K at [`CAVE_K_OFF`] and site Y6 calls it, always.
/// With `cybrids_for_sale` it also holds cave A and the combined design table, built here from
/// this file's own two design tables ([`design_table`], refused on a wrong count), the shop
/// builder's two test calls call cave A, and the ten player-table references name the combined
/// table. The picture-fit part (the first [`SECTION_LEN`] bytes) is the same either way.
///
/// Group L, always: cave L ([`assemble_cave_l`]) follows everything else in the section
/// ([`cave_l_off`]) and site L calls it; its locked form, or with `cybrid_refit` (honoured only
/// with `cybrids_for_sale`) its refit form. Nothing before cave L moves, and the section never
/// grows past [`SECTION_MAX`], so the import slots stay where they were.
pub fn apply(bytes: &mut Vec<u8>, smooth: bool, cybrids_for_sale: bool, cybrid_refit: bool, m: &EngineMap) -> Result<()> {
    // The refit form needs the shop (design leg 19: off/on is built as off/off).
    let refit = cybrid_refit && cybrids_for_sale;
    let pe = Pe::parse(bytes)?;
    if pe.sections.iter().any(|s| s.name == SECTION_NAME || s.name == IMPORT_SECTION_NAME) {
        return Err(Error::Verify("the executable already has Revival's added sections".into()));
    }
    let off = |va: u32, what: &str| pe.va_to_offset(va).ok_or_else(|| Error::Verify(format!("cave {what} is not in the file")));
    let off_a = off(m.a.va, &m.a.name)?;
    check(bytes, off_a, &m.a.original, &m.a.name)?;
    let mut site_offs = Vec::new();
    for s in m.call_sites_unplaced() {
        let o = off(s.va, &s.name)?;
        check(bytes, o, &s.original, &s.name)?;
        site_offs.push(o);
    }
    let c = &m.cybrid;
    let off_k = off(c.kill.va, &c.kill.name)?;
    check(bytes, off_k, &c.kill.original, &c.kill.name)?;
    let off_l = off(c.lock.va, &c.lock.name)?;
    check(bytes, off_l, &c.lock.original, &c.lock.name)?;
    let mut shop_offs = Vec::new();
    let mut table = None;
    if cybrids_for_sale {
        for s in c.shop_calls.iter().chain(&c.table_refs) {
            let o = off(s.va, &s.name)?;
            check(bytes, o, &s.original, &s.name)?;
            shop_offs.push(o);
        }
        let from = |va: u32, what: &str| off(va, what).map(|o| &bytes[o..]);
        table = Some(design_table(from(c.player_table, "player design table")?, from(c.enemy_table, "enemy design table")?, c.cybrid_records)?);
    }
    // Both sections' addresses follow from the section table: .lnch next, .lnci after it, so the
    // caves can name the import slots before .lnci exists.
    let cave_va = pe.image_base + pe.next_section_rva();
    let mut cybrid_part = assemble_cybrid(cave_va, c, table.as_deref());
    let l_off = cave_l_off(table.as_ref().map(Vec::len));
    cybrid_part.resize(l_off - CAVE_K_OFF, 0xcc);
    cybrid_part.extend_from_slice(&assemble_cave_l(cave_va + l_off as u32, c, refit));
    let section_len = SECTION_LEN + cybrid_part.len();
    if section_len > SECTION_MAX {
        return Err(Error::Verify(format!("Revival's added section would be {section_len:#x} bytes, over {SECTION_MAX:#x}")));
    }
    let lnci_rva = pe.section_rva_after(&[section_len as u32]);
    let slots = Slots::from_vec(&Pe::import_slots(bytes, DLL_NAME, &IMPORTS, lnci_rva)?)?;
    let (mut code, layout) = assemble(smooth, cave_va, &m.engine, &slots);
    code.extend_from_slice(&cybrid_part);
    let got_va = Pe::append_section(bytes, SECTION_NAME, &code, SECTION_CODE_EXEC_READ)?;
    if got_va != cave_va {
        return Err(Error::Verify("the cave section did not land where it was laid out".into()));
    }
    bytes[off_a..off_a + SITE_A_LEN].copy_from_slice(&site_a_bytes(m, cave_va + layout.cave_a as u32));
    for ((_, b), o) in site_bytes(m, &layout, cave_va, &slots).into_iter().zip(site_offs) {
        bytes[o..o + b.len()].copy_from_slice(&b);
    }
    let k = site_kill_bytes(c, cave_va + CAVE_K_OFF as u32);
    bytes[off_k..off_k + k.len()].copy_from_slice(&k);
    let l = site_call_bytes(&c.lock, cave_va + l_off as u32);
    bytes[off_l..off_l + l.len()].copy_from_slice(&l);
    if cybrids_for_sale {
        let cave_a = cave_va + CAVE_A_OFF as u32;
        let table_va = cave_va + DESIGN_TABLE_OFF as u32;
        let news = c.shop_calls.iter().map(|s| site_call_bytes(s, cave_a)).chain(c.table_refs.iter().map(|s| table_ref_bytes(s, c.player_table, table_va)));
        for (b, o) in news.zip(shop_offs) {
            bytes[o..o + b.len()].copy_from_slice(&b);
        }
    }
    let mut ranges = m.ranges();
    ranges.extend(c.ranges(cybrids_for_sale));
    Pe::parse(bytes)?.neutralise_relocs(bytes, &ranges)?;
    let got = Slots::from_vec(&Pe::add_import(bytes, DLL_NAME, &IMPORTS)?)?;
    if got != slots {
        return Err(Error::Verify("the import slots did not land where the caves expect them".into()));
    }
    Ok(())
}

/// Check that `bytes` holds `original` at `off`; the error names the site and both byte runs.
fn check(bytes: &[u8], off: usize, original: &[u8], what: &str) -> Result<()> {
    let found = bytes
        .get(off..off + original.len())
        .ok_or_else(|| Error::Verify(format!("{what}: file ends early")))?;
    if found != original {
        return Err(Error::Verify(format!(
            "{what}: expected {} but found {}",
            crate::patch::to_hex(original),
            crate::patch::to_hex(found)
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel32(b: &[u8], at: usize) -> i32 {
        i32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
    }

    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
    }

    /// Absolute target of the `call rel32` at `at` in code placed at `base`.
    fn call_target(code: &[u8], base: u32, at: usize) -> u32 {
        assert_eq!(code[at], 0xe8, "call at {at:#x}");
        (base as i64 + at as i64 + 5 + rel32(code, at + 1) as i64) as u32
    }

    const BASE: u32 = 0x0051e000;

    /// The 1.00 table's map is exactly the 1.00 constants, so moving the addresses into the
    /// table changed nothing (the reference executable hashes in install_pure.rs agree).
    #[test]
    fn the_1_00_table_map_equals_the_constants() {
        let t = crate::patch::load(crate::patch::tables::CSTORM_1_00A_EN).unwrap();
        assert_eq!(EngineMap::from_table(&t).unwrap(), EngineMap::v100());
    }

    #[test]
    fn a_map_with_a_wrong_address_is_refused() {
        let mut m = EngineMap::v100();
        m.engine.hint_height_fn += 1;
        assert!(m.check().is_err());
        let mut m = EngineMap::v100();
        m.engine.win_y = m.engine.win_x;
        assert!(m.check().is_err());
        let mut m = EngineMap::v100();
        m.c.original[2] ^= 1;
        assert!(m.check().is_err());
    }

    /// Slots at made-up but distinct addresses, for the assembly tests.
    fn slots() -> Slots {
        Slots::from_vec(&[0x0060_0010, 0x0060_0014, 0x0060_0018, 0x0060_001c, 0x0060_0020, 0x0060_0024]).unwrap()
    }

    #[test]
    fn site_bytes_point_at_the_caves_and_slots() {
        let m = EngineMap::v100();
        let a = site_a_bytes(&m, 0x5f0000);
        assert_eq!(a[0], 0xe8);
        assert_eq!(m.a.va as i64 + 5 + rel32(&a, 1) as i64, 0x5f0000);
        assert_eq!(a[5], 0xe9);
        assert_eq!(m.a.va as i64 + 10 + rel32(&a, 6) as i64, m.engine.site_a_resume as i64);
        assert!(a[10..].iter().all(|&x| x == 0x90));
        for s in [&m.b, &m.e1, &m.e2, &m.h1, &m.h2] {
            let b = site_call_bytes(s, 0x5f0040);
            assert_eq!(b.len(), s.original.len(), "{}", s.name);
            assert_eq!(s.va as i64 + 5 + rel32(&b, 1) as i64, 0x5f0040, "{}", s.name);
            assert!(b[5..].iter().all(|&x| x == 0x90), "{}", s.name);
        }
        // Site C: call dword [fit_blit], the same length as the original call through blit_ptr.
        let s = slots();
        let l = assemble(false, BASE, &m.engine, &s).1;
        let sites = site_bytes(&m, &l, BASE, &s);
        let c = &sites[1];
        assert_eq!(c.0.name, "site C");
        assert_eq!(c.1, [&[0xff, 0x15][..], &s.fit_blit.to_le_bytes()].concat());
        // V1, V2: call dword [fit_movie]; nop (the original had a CS: prefix byte).
        for v in [&sites[6], &sites[7]] {
            assert_eq!(v.1, [&[0xff, 0x15][..], &s.fit_movie.to_le_bytes(), &[0x90]].concat(), "{}", v.0.name);
        }
    }

    #[test]
    fn original_site_bytes_are_the_documented_instructions() {
        let m = EngineMap::v100();
        m.check().unwrap();
        // Site A: the jz skips to the resume point; the call reaches the hint function.
        assert_eq!(m.a.va + 29 + 2 + m.a.original[30] as u32, m.engine.site_a_resume);
        let call_at = m.a.va + 31;
        assert_eq!(call_at as i64 + 5 + rel32(&m.a.original, 32) as i64, m.engine.hint_height_fn as i64);
        // Site B writes the tail word; site C calls through the blitter pointer.
        assert_eq!(u32_at(&m.b.original, 4), m.engine.place_tail_word);
        assert_eq!(&m.c.original[..2], &[0xff, 0x15]);
        assert_eq!(u32_at(&m.c.original, 2), m.engine.blit_ptr);
        // E1 adds the window's y, E2 its x; H1/H2 read the buffer width.
        assert_eq!(u32_at(&m.e1.original, 6), m.engine.win_y);
        assert_eq!(u32_at(&m.e2.original, 6), m.engine.win_x);
        assert_eq!(u32_at(&m.h1.original, 1), m.engine.buf_w);
        assert_eq!(m.h1.original, m.h2.original);
        // Every call site is long enough for a call rel32, and no two sites overlap.
        // V1 and V2 call MoveWindow through its import slot.
        assert_eq!(&m.v1.original[..3], &[0x2e, 0xff, 0x15]);
        assert_eq!(u32_at(&m.v1.original, 3), m.engine.imp_move_window);
        assert_eq!(m.v1.original, m.v2.original);
        let mut r = m.ranges();
        assert_eq!(r.len(), 9);
        assert!(r.iter().all(|&(_, n)| n >= 5));
        r.sort();
        assert!(r.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0), "{r:x?}");
    }

    #[test]
    fn caves_are_the_documented_instructions() {
        let m = EngineMap::v100();
        let e = &m.engine;
        let s = slots();
        let (code, l) = assemble(false, BASE, e, &s);
        assert_eq!(code.len(), SECTION_LEN);
        let abs = |v: u32| v.to_le_bytes().to_vec();
        let cat = |parts: &[&[u8]]| parts.concat();
        // Cave A: the hint and full-client part as 0.1.0 had it, then fit_size into ESI and EBX.
        let hint_call = l.cave_a + 11;
        assert_eq!(call_target(&code, BASE, hint_call), e.hint_height_fn);
        let a_bytes = cat(&[
            &[0x31, 0xc0, 0x83, 0x3d],
            &abs(e.hint_under_map),
            &[0x00, 0x74, 0x05],
            &code[hint_call..hint_call + 5],
            &[0xa3],
            &abs(e.hint_h),
            &[0xc7, 0x05],
            &abs(e.full_client),
            &[1, 0, 0, 0, 0xff, 0x15],
            &abs(s.fit_size),
            &[0x89, 0xc6, 0x89, 0xd3, 0xc3],
        ]);
        assert_eq!(&code[l.cave_a..l.cave_b], &a_bytes[..]);
        // Cave B: the replaced instructions byte for byte, then the tail jump to fit_place.
        let b_bytes = cat(&[&m.b.original, &[0xff, 0x25], &abs(s.fit_place)]);
        assert_eq!(&code[l.cave_b..l.cave_e1], &b_bytes[..]);
        // Caves E1, E2: [esp+0x14] through fit_scale_y / fit_scale_x, plus the window's y / x.
        let e_bytes = |slot: u32, win: u32| cat(&[&[0x8b, 0x44, 0x24, 0x14, 0x50, 0xff, 0x15], &abs(slot), &[0x03, 0x05], &abs(win), &[0xc3]]);
        assert_eq!(&code[l.cave_e1..l.cave_e2], &e_bytes(s.fit_scale_y, e.win_y)[..]);
        assert_eq!(&code[l.cave_e2..l.cave_h], &e_bytes(s.fit_scale_x, e.win_x)[..]);
        // Cave H unchanged: reads DRAW_W, halves it, adds it to EBX.
        assert_eq!(&code[l.cave_h..l.cave_h + 10], &[0xa1, 0xfc, 0xc1, 0x50, 0x00, 0xd1, 0xe8, 0x01, 0xc3, 0xc3]);
        // int3 from the end of cave H up to the table.
        assert!(code[l.cave_h + 10..TABLE_OFF].iter().all(|&x| x == 0xcc));
        assert_eq!(l.table, 0x100);
        // Each slot is called (or jumped through) exactly where the design says, nowhere else.
        let uses = |slot: u32| code[..TABLE_OFF].windows(4).filter(|w| *w == &slot.to_le_bytes()[..]).count();
        assert_eq!([uses(s.fit_size), uses(s.fit_place), uses(s.fit_scale_x), uses(s.fit_scale_y)], [1, 1, 1, 1]);
        assert_eq!([uses(s.fit_blit), uses(s.fit_movie)], [0, 0], "C, V1 and V2 call their slots directly");
        // Deterministic, and the smoothed flag changes only the table's flags word.
        assert_eq!(assemble(false, BASE, e, &s).0, code);
        let smooth = assemble(true, BASE, e, &s).0;
        let diff: Vec<usize> = (0..code.len()).filter(|&i| code[i] != smooth[i]).collect();
        assert_eq!(diff, vec![TABLE_OFF + 4]);
    }

    /// The table's layout is D4's, field by field.
    #[test]
    fn the_table_is_the_designed_layout() {
        let e = EngineMap::v100().engine;
        let t = table_bytes(true, &e);
        assert_eq!(&t[..4], b"CSF1");
        let at = |o: usize| u32_at(&t, o);
        assert_eq!(at(0x04), 1, "bit 0: smoothed");
        assert_eq!(table_bytes(false, &e)[4], 0);
        let want = [
            (0x08, e.client_w),
            (0x0c, e.client_h),
            (0x10, e.hint_h),
            (0x14, e.full_client),
            (0x18, e.buf_w),
            (0x1c, e.buf_h),
            (0x20, e.draw_x),
            (0x24, e.draw_y),
            (0x28, e.draw_w),
            (0x2c, e.draw_h),
            (0x30, e.scaled),
            (0x34, e.blit_ptr),
            (0x38, e.imp_mci_send_string),
            (0x3c, 0),
        ];
        for (o, v) in want {
            assert_eq!(at(o), v, "table +{o:#x}");
        }
    }

    /// A design record: first dword `id`, header bytes `hdr` at +0x04..+0x17, chassis `chassis`
    /// at +0x18 and 22 more part bytes.
    fn record(id: u32, hdr: u8, chassis: u8) -> Vec<u8> {
        let mut r = vec![0u8; RECORD_LEN];
        r[..4].copy_from_slice(&id.to_le_bytes());
        r[4..0x18].fill(hdr);
        r[0x18] = chassis;
        for (i, b) in r[0x19..].iter_mut().enumerate() {
            *b = (i as u8 % 5) + 1;
        }
        r
    }

    /// The two tables as the game lays them out: `players` player records then a zero record;
    /// `cybrids` enemy records with chassis 9 to 17 (header bytes set) with one human-chassis
    /// enemy record among them, then a zero record.
    fn tables(players: usize, cybrids: usize) -> (Vec<u8>, Vec<u8>) {
        let mut p: Vec<u8> = (0..players).flat_map(|i| record(0x66 + i as u32, 0, 1 + (i % 8) as u8)).collect();
        p.extend_from_slice(&[0; RECORD_LEN]);
        let mut e = Vec::new();
        for i in 0..cybrids {
            if i == 3 {
                e.extend(record(0x384, 7, 10 - 7)); // a human chassis (3): left out
            }
            e.extend(record(0x353 + i as u32, 0x5a, 9 + (i % 9) as u8));
        }
        e.extend_from_slice(&[0; RECORD_LEN]);
        (p, e)
    }

    /// S1: 23 player records as they are, then the Cybrid records in order with +0x04..+0x17
    /// zeroed and everything else kept, then one zero record; refused on any other count or a
    /// table with no end.
    #[test]
    fn the_design_table_is_the_players_then_the_cybrids_then_a_zero_record() {
        let (p, e) = tables(23, 49);
        let t = design_table(&p, &e, 49).unwrap();
        assert_eq!(t.len(), (23 + 49 + 1) * RECORD_LEN);
        assert_eq!(&t[..23 * RECORD_LEN], &p[..23 * RECORD_LEN], "player records unchanged");
        let enemy: Vec<&[u8]> = e.chunks(RECORD_LEN).filter(|r| r[..4] != [0; 4] && (9..=17).contains(&r[0x18])).collect();
        assert_eq!(enemy.len(), 49);
        for (k, src) in enemy.iter().enumerate() {
            let r = &t[(23 + k) * RECORD_LEN..(24 + k) * RECORD_LEN];
            assert_eq!(&r[..4], &src[..4], "record {k}: id kept");
            assert!(r[4..0x18].iter().all(|&b| b == 0), "record {k}: header bytes zeroed");
            assert_eq!(&r[0x18..], &src[0x18..], "record {k}: the 23 part bytes kept");
        }
        assert!(!t.chunks(RECORD_LEN).any(|r| r[0x18] == 3 && r[..4] == 0x384u32.to_le_bytes()), "the human-chassis enemy record is left out");
        assert!(t[(23 + 49) * RECORD_LEN..].iter().all(|&b| b == 0), "a zero record ends it");
        // The 1.10/GOG count.
        let (p, e) = tables(23, 51);
        assert_eq!(design_table(&p, &e, 51).unwrap().len(), 75 * RECORD_LEN);
        // Refusals: a wrong Cybrid count, a wrong player count, a table with no end.
        assert!(design_table(&p, &e, 49).is_err());
        for n in [22, 24] {
            let (p, e) = tables(n, 49);
            assert!(design_table(&p, &e, 49).unwrap_err().to_string().contains("player design table holds"), "{n}");
        }
        let (p, e) = tables(23, 49);
        assert!(design_table(&p[..23 * RECORD_LEN], &e, 49).is_err(), "no zero record before the end");
    }

    /// Cave K and cave A, byte for byte, and the three site forms.
    #[test]
    fn the_cybrid_caves_are_the_documented_instructions() {
        let m = EngineMap::v100();
        let c = &m.cybrid;
        let abs = |v: u32| v.to_le_bytes().to_vec();
        let k_va = BASE + CAVE_K_OFF as u32;
        let off = assemble_cybrid(BASE, c, None);
        assert_eq!(off.len(), CAVE_A_OFF - CAVE_K_OFF, "without the shop the part ends at cave A");
        // Cave K.
        let set_call = 3 + 6 + 2 + 4 + 3 + 2 + 1 + 5;
        let msg_call = set_call + 5 + 3 + 2 + 5;
        assert_eq!(call_target(&off, k_va, set_call), c.set_bit);
        assert_eq!(call_target(&off, k_va, msg_call), c.message);
        let k = [
            &[0x8b, 0x57, 0x08, 0x3b, 0x15][..], // mov edx,[edi+8]; cmp edx,[computer side]
            &abs(c.computer_side),
            &[0x75, 0x17], // jne over the record
            &[0x0f, 0xb6, 0x46, 0x12, 0x83, 0xe8, 0x08, 0x6a, 0x01, 0x50, 0x68], // movzx eax,[esi+0x12]; sub eax,8; push 1; push eax; push gs
            &abs(c.gs),
            &off[set_call..set_call + 5],
            &[0x83, 0xc4, 0x0c, 0x6a, 0x0a, 0x68, 0xa2, 0x01, 0x00, 0x00], // add esp,0xc; push 0xa; push 0x1a2
            &off[msg_call..msg_call + 5],
            &[0x83, 0xc4, 0x08, 0xc3], // add esp,8; ret
        ]
        .concat();
        assert_eq!(&off[..k.len()], &k[..]);
        assert_eq!(off[10] as usize + 11, set_call + 5 + 3, "the jne lands on push 0xa");
        assert!(off[k.len()..].iter().all(|&b| b == 0xcc));
        // With the shop: cave K the same, cave A at 0x180, the table at 0x200.
        let table = vec![0xabu8; 3 * RECORD_LEN];
        let on = assemble_cybrid(BASE, c, Some(&table));
        assert_eq!(&on[..k.len()], &k[..]);
        assert_eq!(on.len(), DESIGN_TABLE_OFF - CAVE_K_OFF + table.len());
        assert_eq!(&on[DESIGN_TABLE_OFF - CAVE_K_OFF..], &table[..]);
        let a = &on[CAVE_A_OFF - CAVE_K_OFF..DESIGN_TABLE_OFF - CAVE_K_OFF];
        let a_va = BASE + CAVE_A_OFF as u32;
        let (t1, t2, tail) = (0x2b, 0x45, 0x4e);
        assert_eq!(call_target(a, a_va, t1), c.test_bit);
        assert_eq!(call_target(a, a_va, t2), c.test_bit);
        let want = [
            &[0x8b, 0x44, 0x24, 0x08][..], // mov eax,[esp+8] (item)
            &[0x3d], &abs(426), &[0x7c, 0x0d], // cmp eax,426; jl chassis
            &[0x3d], &abs(433), &[0x7f, 0x06], // cmp eax,433; jg chassis
            &[0xb8, 0x01, 0x00, 0x00, 0x00, 0xc3], // mov eax,1; ret (a battery)
            &[0x3d], &abs(160), &[0x7c, 0x2f], // chassis: cmp eax,160; jl plain
            &[0x3d], &abs(168), &[0x7f, 0x28], // cmp eax,168; jg plain
            &[0x50, 0xff, 0x74, 0x24, 0x08], &a[t1..t1 + 5], &[0x83, 0xc4, 0x08], // test(gs, item)
            &[0x85, 0xc0, 0x74, 0x16], // test eax,eax; je done
            &[0x8b, 0x44, 0x24, 0x08, 0x2d], &abs(159), // mov eax,item; sub eax,159
            &[0x50, 0xff, 0x74, 0x24, 0x08], &a[t2..t2 + 5], &[0x83, 0xc4, 0x08], // test(gs, item - 159)
            &[0xc3], // done: ret
            &[0xe9], // plain: jmp test
        ]
        .concat();
        assert_eq!(&a[..want.len()], &want[..]);
        assert_eq!(want.len(), tail + 1);
        let jmp_to = (a_va + tail as u32 + 5).wrapping_add(u32::from_le_bytes(a[tail + 1..tail + 5].try_into().unwrap()));
        assert_eq!(jmp_to, c.test_bit, "the plain case tail-jumps to test");
        assert!(a[tail + 5..].iter().all(|&b| b == 0xcc));
        // The jumps land: jl/jg at 0x09/0x10 on the chassis test (0x18); jl/jg at 0x1d/0x24 on
        // plain (0x4e); je at 0x35 on done (0x4d).
        let land = |at: usize| at + 2 + a[at + 1] as usize;
        assert_eq!([land(0x09), land(0x10), land(0x1d), land(0x24), land(0x35)], [0x18, 0x18, 0x4e, 0x4e, 0x4d]);
        // Site Y6: call cave K, jmp short to kill_resume, NOPs.
        let s = site_kill_bytes(c, k_va);
        assert_eq!(s.len(), 12);
        assert_eq!(call_target(&s, c.kill.va, 0), k_va);
        assert_eq!((s[5], c.kill.va + 7 + s[6] as u32), (0xeb, c.kill_resume));
        assert!(s[7..].iter().all(|&b| b == 0x90));
        // S2: only the four operand bytes change, to the table's address; the battle template
        // read is not among the references.
        for r in &c.table_refs {
            let n = table_ref_bytes(r, c.player_table, 0x0060_0200);
            let at = n.windows(4).position(|w| w == 0x0060_0200u32.to_le_bytes()).unwrap();
            assert_eq!([&n[..at], &n[at + 4..]], [&r.original[..at], &r.original[at + 4..]], "{}", r.name);
        }
        assert!(!c.table_refs.iter().any(|r| r.va == 0x00465a97));
    }

    /// Cave L, both forms, byte for byte (leg 19d d.2's experiment, plus the battery-row test of
    /// the refit form), where each jump lands, and site L's call.
    #[test]
    fn cave_l_is_the_documented_instructions() {
        let c = &EngineMap::v100().cybrid;
        let head = [
            &[0x0f, 0xb6, 0x93, 0xdc, 0x03, 0x00, 0x00][..], // movzx edx,byte [ebx+0x3dc]
            &[0x69, 0xd2, 0x0b, 0x01, 0x00, 0x00], // imul edx,edx,0x10b
            &[0x8a, 0x92, 0x75, 0x41, 0x4a, 0x00], // mov dl,[edx+004a4175]
            &[0x80, 0xea, 0x09, 0x80, 0xfa, 0x08], // sub dl,9; cmp dl,8
        ]
        .concat();
        let refuse = [0x83, 0xc4, 0x04, 0x5b, 0xc3]; // add esp,4; pop ebx; ret
        let normal = [0x89, 0x83, 0xe3, 0x03, 0x00, 0x00, 0xc3]; // mov [ebx+0x3e3],eax; ret
        let locked = assemble_cave_l(0x0051e180, c, false);
        assert_eq!(locked, [&head[..], &[0x77, 0x05], &refuse, &normal].concat());
        assert_eq!(locked.len(), 39, "the 39 bytes of leg 19d d.2's experiment");
        let refit = assemble_cave_l(0x0051e180, c, true);
        let slot = [&[0x8b, 0x93, 0xcc, 0x03, 0x00, 0x00][..], &[0x8d, 0x0c, 0x40], &[0x83, 0x3c, 0x8a, 0x06]].concat(); // the row's slot
        assert_eq!(refit, [&head[..], &[0x77, 0x14], &slot, &[0x75, 0x05], &refuse, &normal].concat());
        // Both forms: ja lands on the replaced store; the refit form's jne too.
        let land = |code: &[u8], at: usize| at + 2 + code[at + 1] as usize;
        assert_eq!(land(&locked, head.len()), locked.len() - normal.len());
        assert_eq!(land(&refit, head.len()), refit.len() - normal.len());
        assert_eq!(land(&refit, head.len() + 2 + slot.len()), refit.len() - normal.len());
        assert_eq!(&normal[..6], &c.lock.original[..], "the store cave L does is the one site L replaced");
        // 1.10/GOG read the chassis from their own screen copy.
        let t = crate::patch::load(crate::patch::tables::EXE[1].1).unwrap();
        let c110 = EngineMap::from_table(&t).unwrap().cybrid;
        assert_eq!((c110.lock.va, c110.chassis_base), (0x0041bcb8, 0x004aa175));
        assert_eq!(&assemble_cave_l(0, &c110, false)[13..19], &[0x8a, 0x92, 0x75, 0xa1, 0x4a, 0x00]);
        // Site L: call cave L; nop.
        let s = site_call_bytes(&c.lock, 0x0051e180);
        assert_eq!((s.len(), s[5]), (6, 0x90));
        assert_eq!(call_target(&s, c.lock.va, 0), 0x0051e180);
        // Where it sits: after cave K's block without the shop, after the table with it, and the
        // largest build (1.10/GOG, 75 records, refit) stays inside one page.
        assert_eq!(cave_l_off(None), CAVE_A_OFF);
        assert_eq!(cave_l_off(Some(73 * RECORD_LEN)), 0xf68);
        assert_eq!(cave_l_off(Some(75 * RECORD_LEN)), 0xfc8);
        assert!(SECTION_LEN + (cave_l_off(Some(75 * RECORD_LEN)) - CAVE_K_OFF) + refit.len() <= SECTION_MAX);
    }

    /// Every table's Cybrid map passes its checks, 1.10 and GOG are the same, and a slip is refused.
    #[test]
    fn every_table_has_a_checked_cybrid_map() {
        let maps: Vec<Cybrid> = crate::patch::tables::EXE.iter().map(|(_, t)| EngineMap::from_table(&crate::patch::load(t).unwrap()).unwrap().cybrid).collect();
        assert_eq!(maps[0], EngineMap::v100().cybrid);
        assert_eq!(maps[1], maps[2], "GOG's Cybrid sites are Sierra 1.10's");
        assert_eq!((maps[0].cybrid_records, maps[1].cybrid_records), (49, 51));
        assert!(!maps[1].table_refs.iter().any(|r| r.va == 0x0046aa29), "1.10: the battle template read is left alone");
        let mut c = maps[0].clone();
        c.kill_resume += 1;
        assert!(c.check().is_err());
        let mut c = maps[0].clone();
        c.shop_calls[1].original[1] ^= 1;
        assert!(c.check().is_err(), "a shop call that does not reach test_bit");
        let mut c = maps[0].clone();
        c.table_refs[4].original[3] ^= 1;
        assert!(c.check().is_err(), "a reference that does not name the table");
        let mut c = maps[0].clone();
        c.table_refs.pop();
        assert!(c.check().is_err());
        let mut c = maps[0].clone();
        c.lock.original[1] ^= 1;
        assert!(c.check().unwrap_err().to_string().contains("site L"));
        let mut c = maps[0].clone();
        c.lock.va = c.kill.va + 4;
        assert!(c.check().is_err(), "site L overlapping site Y6");
    }

    /// A synthetic executable laid out so every site (the nine picture-fit sites, Y6, the two
    /// shop calls and the ten table references) and the two design tables exist at their real
    /// 1.00 addresses.
    fn synthetic_game(m: &EngineMap, players: usize, cybrids: usize) -> Vec<u8> {
        let mut b = crate::pe::tests::synthetic();
        let pe = Pe::parse(&b).unwrap();
        let table = pe.opt_offset + pe.opt_size;
        // BEGTEXT at RVA 0x1b000 with 0x61000 raw bytes at file 0x400 (covers 0x41b000..0x47c000).
        b[table + 12..table + 16].copy_from_slice(&0x1b000u32.to_le_bytes());
        b[table + 16..table + 20].copy_from_slice(&0x61000u32.to_le_bytes());
        b[table + 8..table + 12].copy_from_slice(&0x61000u32.to_le_bytes());
        // DGROUP at RVA 0x98000 (raw 0x61400, 0x2000 bytes) for the design tables; no reloc dir.
        b[table + 40 + 12..table + 40 + 16].copy_from_slice(&0x98000u32.to_le_bytes());
        b[table + 40 + 16..table + 40 + 20].copy_from_slice(&0x2000u32.to_le_bytes());
        b[table + 40 + 20..table + 40 + 24].copy_from_slice(&0x61400u32.to_le_bytes());
        b[pe.opt_offset + 96 + 5 * 8..pe.opt_offset + 96 + 5 * 8 + 4].copy_from_slice(&0u32.to_le_bytes());
        b.resize(0x63400, 0);
        let pe = Pe::parse(&b).unwrap();
        let c = &m.cybrid;
        let sites = [&m.a, &m.b, &m.c, &m.e1, &m.e2, &m.h1, &m.h2, &m.v1, &m.v2, &c.kill, &c.lock];
        for s in sites.into_iter().chain(&c.shop_calls).chain(&c.table_refs) {
            let o = pe.va_to_offset(s.va).unwrap();
            b[o..o + s.original.len()].copy_from_slice(&s.original);
        }
        let (p, e) = tables(players, cybrids);
        let (op, oe) = (pe.va_to_offset(c.player_table).unwrap(), pe.va_to_offset(c.enemy_table).unwrap());
        b[op..op + p.len()].copy_from_slice(&p);
        b[oe..oe + e.len()].copy_from_slice(&e);
        b
    }

    #[test]
    fn apply_rewrites_a_synthetic_file() {
        let m = EngineMap::v100();
        let c = &m.cybrid;
        let before = synthetic_game(&m, 23, 49);
        let mut b = before.clone();
        apply(&mut b, false, false, false, &m).unwrap();
        let pe = Pe::parse(&b).unwrap();
        let n = pe.sections.len();
        let (sec, imp) = (&pe.sections[n - 2], &pe.sections[n - 1]);
        assert_eq!((sec.name.as_str(), imp.name.as_str()), (SECTION_NAME, IMPORT_SECTION_NAME));
        let locked_len = assemble_cave_l(0, c, false).len();
        assert_eq!((sec.vsize, sec.flags), ((CAVE_A_OFF + locked_len) as u32, SECTION_CODE_EXEC_READ));
        // The rebuilt imports name CSFIT.DLL and its six functions, and the caves use its slots.
        let imports = Pe::imports(&b).unwrap();
        assert_eq!(imports.last().unwrap().0, DLL_NAME);
        assert_eq!(imports.last().unwrap().1, IMPORTS.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let ft = u32_at(&b, imp.raw as usize + 16); // the only descriptor: this file had no imports
        let slots = Slots::from_vec(&(0..6).map(|i| pe.image_base + ft + 4 * i).collect::<Vec<_>>()).unwrap();
        let cave_va = pe.image_base + sec.va;
        let (code, l) = assemble(false, cave_va, &m.engine, &slots);
        let raw = sec.raw as usize;
        assert_eq!(&b[raw..raw + SECTION_LEN], &code[..], "the picture-fit caves and table at their offsets");
        assert_eq!(&b[raw + CAVE_K_OFF..raw + CAVE_A_OFF], &assemble_cybrid(cave_va, c, None)[..]);
        // Each call site calls its cave; both H sites the same one; C and V1/V2 call their slots.
        let target = |b: &[u8], va: u32| {
            let o = pe.va_to_offset(va).unwrap();
            call_target(b, va - o as u32, o)
        };
        let at_site = |b: &[u8], pe: &Pe, s: &Site| {
            let o = pe.va_to_offset(s.va).unwrap();
            b[o..o + s.original.len()].to_vec()
        };
        assert_eq!(target(&b, m.a.va), cave_va + l.cave_a as u32);
        assert_eq!(target(&b, m.b.va), cave_va + l.cave_b as u32);
        assert_eq!(target(&b, m.e1.va), cave_va + l.cave_e1 as u32);
        assert_eq!(target(&b, m.e2.va), cave_va + l.cave_e2 as u32);
        assert_eq!(target(&b, m.h1.va), cave_va + l.cave_h as u32);
        assert_eq!(target(&b, m.h2.va), cave_va + l.cave_h as u32);
        assert_eq!(target(&b, c.kill.va), cave_va + CAVE_K_OFF as u32, "site Y6 calls cave K");
        // Group L without the shop: cave L, locked, right after cave K's block; site L calls it.
        let l_va = cave_va + CAVE_A_OFF as u32;
        assert_eq!(&b[raw + CAVE_A_OFF..raw + CAVE_A_OFF + locked_len], &assemble_cave_l(l_va, c, false)[..]);
        assert_eq!(at_site(&b, &pe, &c.lock), site_call_bytes(&c.lock, l_va), "site L calls cave L");
        let at = |b: &[u8], va: u32, len: usize| {
            let o = pe.va_to_offset(va).unwrap();
            b[o..o + len].to_vec()
        };
        assert_eq!(at(&b, m.c.va, 6), site_slot_bytes(&m.c, slots.fit_blit));
        assert_eq!(at(&b, m.v1.va, 7), site_slot_bytes(&m.v1, slots.fit_movie));
        assert_eq!(at(&b, m.v2.va, 7), site_slot_bytes(&m.v2, slots.fit_movie));
        assert_eq!(at(&b, c.kill.va, 12), site_kill_bytes(c, cave_va + CAVE_K_OFF as u32));
        // Only the nine sites, Y6, the headers and the new sections changed: the shop is untouched.
        let inside = |i: usize, ranges: &[(u32, u32)]| {
            ranges.iter().any(|&(va, n)| {
                let o = pe.va_to_offset(va).unwrap();
                i >= o && i < o + n as usize
            })
        };
        let mut off_ranges = m.ranges();
        off_ranges.extend(c.ranges(false));
        let changed: Vec<usize> = (0..before.len()).filter(|&i| before[i] != b[i]).collect();
        assert!(changed.iter().all(|&i| inside(i, &off_ranges) || i < 0x400), "{changed:x?}");

        // Cybrids for sale: the same section start, then cave A and the combined table.
        let mut s = before.clone();
        apply(&mut s, false, true, false, &m).unwrap();
        let pe_s = Pe::parse(&s).unwrap();
        let sec_s = &pe_s.sections[pe_s.sections.len() - 2];
        let table = design_table(&before[pe.va_to_offset(c.player_table).unwrap()..], &before[pe.va_to_offset(c.enemy_table).unwrap()..], 49).unwrap();
        let l_off = cave_l_off(Some(table.len()));
        assert_eq!(l_off, (DESIGN_TABLE_OFF + table.len() + 3) & !3);
        assert_eq!(sec_s.vsize as usize, l_off + locked_len);
        assert_eq!((sec_s.va, sec_s.raw), (sec.va, sec.raw), "the section starts where it did");
        let lnci_s = &pe_s.sections[pe_s.sections.len() - 1];
        let ft_s = u32_at(&s, lnci_s.raw as usize + 16);
        let slots_s = Slots::from_vec(&(0..6).map(|i| pe_s.image_base + ft_s + 4 * i).collect::<Vec<_>>()).unwrap();
        let (code_s, l_s) = assemble(false, cave_va, &m.engine, &slots_s);
        assert_eq!((l_s.cave_a, l_s.cave_b, l_s.cave_e1, l_s.cave_e2, l_s.cave_h, l_s.table), (l.cave_a, l.cave_b, l.cave_e1, l.cave_e2, l.cave_h, TABLE_OFF), "no picture-fit cave moved");
        assert_eq!(&s[raw..raw + SECTION_LEN], &code_s[..]);
        assert_eq!(&s[raw + TABLE_OFF..raw + SECTION_LEN], &b[raw + TABLE_OFF..raw + SECTION_LEN], "the CSF1 table is the same bytes at 0x100");
        assert_eq!(&s[raw + CAVE_K_OFF..raw + DESIGN_TABLE_OFF + table.len()], &assemble_cybrid(cave_va, c, Some(&table))[..]);
        assert!(s[raw + DESIGN_TABLE_OFF + table.len()..raw + l_off].iter().all(|&x| x == 0xcc));
        assert_eq!(&s[raw + l_off..raw + l_off + locked_len], &assemble_cave_l(cave_va + l_off as u32, c, false)[..], "shop on, refit off: cave L locked, after the table");
        assert_eq!(at_site(&s, &pe_s, &c.lock), site_call_bytes(&c.lock, cave_va + l_off as u32));
        // Shop on, refit on: everything before cave L is byte-for-byte the shop-on build (the
        // picture-fit caves, the CSF1 table at 0x100, cave K, cave A and the design table did not
        // move), and cave L is the refit form; off/on is built exactly as off/off.
        let mut r = before.clone();
        apply(&mut r, false, true, true, &m).unwrap();
        let pe_r = Pe::parse(&r).unwrap();
        let sec_r = &pe_r.sections[pe_r.sections.len() - 2];
        let refit_len = assemble_cave_l(0, c, true).len();
        assert_eq!((sec_r.va, sec_r.raw, sec_r.vsize as usize), (sec.va, sec.raw, l_off + refit_len));
        assert_eq!(&r[raw..raw + l_off], &s[raw..raw + l_off], "nothing before cave L moved");
        assert_eq!(&r[raw + l_off..raw + l_off + refit_len], &assemble_cave_l(cave_va + l_off as u32, c, true)[..]);
        assert_eq!(pe_r.sections.last().unwrap().va, pe_s.sections.last().unwrap().va, "the import section did not move");
        let diff: Vec<usize> = (0..s.len().min(r.len())).filter(|&i| s[i] != r[i]).collect();
        assert!(diff.iter().all(|&i| i >= raw + l_off || i < 0x400), "refit changes only cave L and the headers: {diff:x?}");
        let mut x = before.clone();
        apply(&mut x, false, false, true, &m).unwrap();
        assert_eq!(x, b, "refit without the shop is the off/off build");
        let cave_a = cave_va + CAVE_A_OFF as u32;
        for call in &c.shop_calls {
            assert_eq!(target(&s, call.va), cave_a, "{} calls cave A", call.name);
        }
        for r in &c.table_refs {
            assert_eq!(at(&s, r.va, r.original.len()), table_ref_bytes(r, c.player_table, cave_va + DESIGN_TABLE_OFF as u32), "{}", r.name);
        }
        let mut on_ranges = m.ranges();
        on_ranges.extend(c.ranges(true));
        let changed: Vec<usize> = (0..before.len()).filter(|&i| before[i] != s[i]).collect();
        assert!(changed.iter().all(|&i| inside(i, &on_ranges) || i < 0x400), "{changed:x?}");
        // The smoothed build differs from the sharp one only in the table's flags word, either way.
        for shop in [false, true] {
            let (mut sharp, mut smooth) = (before.clone(), before.clone());
            apply(&mut sharp, false, shop, false, &m).unwrap();
            apply(&mut smooth, true, shop, false, &m).unwrap();
            let diff: Vec<usize> = (0..sharp.len()).filter(|&i| sharp[i] != smooth[i]).collect();
            assert_eq!(diff, vec![raw + TABLE_OFF + 4], "shop {shop}");
        }
        // Refuses a second time.
        assert!(apply(&mut b, false, false, false, &m).is_err());
        // A single wrong original byte refuses and leaves the file untouched: in a picture-fit
        // site always, in a shop site only when the shop is asked for.
        let mut bad = before.clone();
        let o = pe.va_to_offset(m.h2.va).unwrap();
        bad[o] ^= 1;
        let snapshot = bad.clone();
        assert!(apply(&mut bad, false, false, false, &m).is_err());
        assert_eq!(bad, snapshot);
        let mut bad = before.clone();
        let o = pe.va_to_offset(c.kill.va).unwrap();
        bad[o + 3] ^= 1;
        let snapshot = bad.clone();
        assert!(apply(&mut bad, false, false, false, &m).unwrap_err().to_string().contains("site Y6"));
        assert_eq!(bad, snapshot);
        let mut bad = before.clone();
        let o = pe.va_to_offset(c.table_refs[9].va).unwrap();
        bad[o] ^= 1;
        let snapshot = bad.clone();
        assert!(apply(&mut bad, false, true, false, &m).unwrap_err().to_string().contains("table reference 10"));
        assert_eq!(bad, snapshot);
        apply(&mut bad, false, false, false, &m).unwrap();
        // A wrong original byte at site L refuses every form and leaves the file untouched.
        for (shop, refit) in [(false, false), (true, false), (true, true)] {
            let mut bad = before.clone();
            let o = pe.va_to_offset(c.lock.va).unwrap();
            bad[o + 2] ^= 1;
            let snapshot = bad.clone();
            assert!(apply(&mut bad, false, shop, refit, &m).unwrap_err().to_string().contains("site L"), "{shop} {refit}");
            assert_eq!(bad, snapshot);
        }
        // A wrong Cybrid count refuses the shop and nothing else.
        let short = synthetic_game(&m, 23, 48);
        let mut x = short.clone();
        assert!(apply(&mut x, false, true, false, &m).unwrap_err().to_string().contains("48 Cybrid records, expected 49"));
        assert_eq!(x, short);
        apply(&mut x, false, false, false, &m).unwrap();
    }
}
