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

/// An edition's engine addresses and its nine sites.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineMap {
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
        EngineMap {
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
        let m = EngineMap {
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
        let mut r = self.ranges();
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
/// The section's length: the caves, the table (0x40 bytes) and nothing else (D4).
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
pub fn apply(bytes: &mut Vec<u8>, smooth: bool, m: &EngineMap) -> Result<()> {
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
    // Both sections' addresses follow from the section table: .lnch next, .lnci after it, so the
    // caves can name the import slots before .lnci exists.
    let cave_va = pe.image_base + pe.next_section_rva();
    let lnci_rva = pe.section_rva_after(&[SECTION_LEN as u32]);
    let slots = Slots::from_vec(&Pe::import_slots(bytes, DLL_NAME, &IMPORTS, lnci_rva)?)?;
    let (code, layout) = assemble(smooth, cave_va, &m.engine, &slots);
    let got_va = Pe::append_section(bytes, SECTION_NAME, &code, SECTION_CODE_EXEC_READ)?;
    if got_va != cave_va {
        return Err(Error::Verify("the cave section did not land where it was laid out".into()));
    }
    bytes[off_a..off_a + SITE_A_LEN].copy_from_slice(&site_a_bytes(m, cave_va + layout.cave_a as u32));
    for ((_, b), o) in site_bytes(m, &layout, cave_va, &slots).into_iter().zip(site_offs) {
        bytes[o..o + b.len()].copy_from_slice(&b);
    }
    Pe::parse(bytes)?.neutralise_relocs(bytes, &m.ranges())?;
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

    #[test]
    fn apply_rewrites_a_synthetic_file() {
        let m = EngineMap::v100();
        // A synthetic executable laid out so all nine sites exist at their real addresses.
        let mut b = crate::pe::tests::synthetic();
        let pe = Pe::parse(&b).unwrap();
        let table = pe.opt_offset + pe.opt_size;
        // BEGTEXT at RVA 0x6f000 with 0xd000 raw bytes at file 0x400 (covers 0x46f67a..0x47afe4).
        b[table + 12..table + 16].copy_from_slice(&0x6f000u32.to_le_bytes());
        b[table + 16..table + 20].copy_from_slice(&0xd000u32.to_le_bytes());
        b[table + 8..table + 12].copy_from_slice(&0xd000u32.to_le_bytes());
        // Move DGROUP out of the way (va 0x80000, raw 0xd400) and drop the reloc dir.
        b[table + 40 + 12..table + 40 + 16].copy_from_slice(&0x80000u32.to_le_bytes());
        b[table + 40 + 20..table + 40 + 24].copy_from_slice(&0xd400u32.to_le_bytes());
        b[pe.opt_offset + 96 + 5 * 8..pe.opt_offset + 96 + 5 * 8 + 4].copy_from_slice(&0u32.to_le_bytes());
        b.resize(0xd600, 0);
        let pe = Pe::parse(&b).unwrap();
        let oa = pe.va_to_offset(m.a.va).unwrap();
        b[oa..oa + 43].copy_from_slice(&m.a.original);
        let sites = [&m.b, &m.c, &m.e1, &m.e2, &m.h1, &m.h2, &m.v1, &m.v2];
        for s in sites {
            let o = pe.va_to_offset(s.va).unwrap();
            b[o..o + s.original.len()].copy_from_slice(&s.original);
        }
        let before = b.clone();
        apply(&mut b, false, &m).unwrap();
        let pe = Pe::parse(&b).unwrap();
        let n = pe.sections.len();
        let (sec, imp) = (&pe.sections[n - 2], &pe.sections[n - 1]);
        assert_eq!((sec.name.as_str(), imp.name.as_str()), (SECTION_NAME, IMPORT_SECTION_NAME));
        assert_eq!((sec.vsize, sec.flags), (SECTION_LEN as u32, SECTION_CODE_EXEC_READ));
        // The rebuilt imports name CSFIT.DLL and its six functions, and the caves use its slots.
        let imports = Pe::imports(&b).unwrap();
        assert_eq!(imports.last().unwrap().0, DLL_NAME);
        assert_eq!(imports.last().unwrap().1, IMPORTS.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let ft = u32_at(&b, imp.raw as usize + 16); // the only descriptor: this file had no imports
        let slots = Slots::from_vec(&(0..6).map(|i| pe.image_base + ft + 4 * i).collect::<Vec<_>>()).unwrap();
        let cave_va = pe.image_base + sec.va;
        let (code, l) = assemble(false, cave_va, &m.engine, &slots);
        assert_eq!(&b[sec.raw as usize..sec.raw as usize + code.len()], &code[..]);
        // Each call site calls its cave; both H sites the same one; C and V1/V2 call their slots.
        let target = |va: u32| {
            let o = pe.va_to_offset(va).unwrap();
            call_target(&b, va - o as u32, o)
        };
        assert_eq!(target(m.a.va), cave_va + l.cave_a as u32);
        assert_eq!(target(m.b.va), cave_va + l.cave_b as u32);
        assert_eq!(target(m.e1.va), cave_va + l.cave_e1 as u32);
        assert_eq!(target(m.e2.va), cave_va + l.cave_e2 as u32);
        assert_eq!(target(m.h1.va), cave_va + l.cave_h as u32);
        assert_eq!(target(m.h2.va), cave_va + l.cave_h as u32);
        let at = |va: u32, len: usize| {
            let o = pe.va_to_offset(va).unwrap();
            b[o..o + len].to_vec()
        };
        assert_eq!(at(m.c.va, 6), site_slot_bytes(&m.c, slots.fit_blit));
        assert_eq!(at(m.v1.va, 7), site_slot_bytes(&m.v1, slots.fit_movie));
        assert_eq!(at(m.v2.va, 7), site_slot_bytes(&m.v2, slots.fit_movie));
        // Only the nine sites, the headers and the new sections changed.
        let inside = |i: usize| {
            m.ranges().iter().any(|&(va, n)| {
                let o = pe.va_to_offset(va).unwrap();
                i >= o && i < o + n as usize
            })
        };
        let changed: Vec<usize> = (0..before.len()).filter(|&i| before[i] != b[i]).collect();
        assert!(changed.iter().all(|&i| inside(i) || i < 0x400), "{changed:x?}");
        // The smoothed build differs from the sharp one only in the table's flags word.
        let mut smooth = before.clone();
        apply(&mut smooth, true, &m).unwrap();
        let diff: Vec<usize> = (0..b.len()).filter(|&i| b[i] != smooth[i]).collect();
        assert_eq!(diff, vec![sec.raw as usize + TABLE_OFF + 4]);
        // Refuses a second time.
        assert!(apply(&mut b, false, &m).is_err());
        // A single wrong original byte anywhere refuses and leaves the file untouched.
        let mut bad = before.clone();
        let o = pe.va_to_offset(m.h2.va).unwrap();
        bad[o] ^= 1;
        let snapshot = bad.clone();
        assert!(apply(&mut bad, false, &m).is_err());
        assert_eq!(bad, snapshot);
    }
}
