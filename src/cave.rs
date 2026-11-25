//! The picture-scale change (patch P4 in `patches/cstorm-1.00a-en.toml`): a small block of
//! code added to the player's own copy of the game, in a new section, that lets the game
//! render its picture into a buffer a whole fraction of the window (1/1, 1/2 or 1/3) and draws
//! that buffer F times larger. With a scale of 2 on a 1080p screen the 1996 menus are twice as
//! large; on a 4K screen the game's own 1200-row buffer limit no longer leaves black bars.
//!
//! The normative design is `docs/investigation/leg5-scale-redesign.md` (section 3 for caves
//! A, C, E1, E2; section 5 for cave H) and `leg11-menu-zoom.md` (cave B as rewritten, caves V1
//! and V2, patch P8); leg 2 (`leg2-engine.md`) documents the sizing function and the globals. The game's own stretch modes are unreachable (its draw-mode
//! variable is never written), so the scaling is done here:
//!
//! - cave A (sizing function, site A): the buffer is `client / F`, width a multiple of 4;
//! - cave B (placement's tail, site B): when F > 1 and `buffer * F` fits the client, the draw
//!   rectangle is `buffer * F` and the game's "scaled" flag is raised: at the top-left for the
//!   battle (the buffer is the whole client), centred by the game's own rule for every 640 x 480
//!   screen (menus, base, briefings); when it would not fit (window mode), 1:1 stands;
//! - cave C (the one blit call, site C): with the flag up, the game's dormant StretchBlt
//!   stand-in draws every rectangle F times larger about the draw origin; otherwise it
//!   tail-jumps to the original copy blitter;
//! - caves E1, E2 (right-click menu, sites E1/E2): the menu opens at the scaled cursor;
//! - cave H (the hint line, sites H1/H2): the hint x is the middle of the drawn picture;
//! - caves V1, V2 (the movie window's two `MoveWindow` calls, sites V1/V2): the movie's frame is
//!   F times larger, and on opening MCI is told to draw the movie F times its own size in it.
//!
//! The mouse mapping is fixed in place by patch P8 in each edition's table (the draw origin is
//! taken off before the division), so a click lands right on a centred picture too.
//!
//! The section is read + execute only; nothing in it is written at run time. The scale byte F
//! sits at offset 0x300 and the launcher writes it when it rebuilds the executable. Caves that
//! draw use `eff = ([0050c204] != 0) ? F : 1`, so a run-time switch to the game's window mode
//! falls back to 1:1 by itself.
//!
//! Register discipline: the game is built with Watcom, whose functions keep EBX, ESI, EDI and
//! EBP for the caller; every cave uses only EAX, ECX and EDX for scratch, except where it
//! reproduces the replaced instructions (cave B's EBP, cave H's EBX), exactly as the original.

#![forbid(unsafe_code)]

use crate::error::{Error, Result};
use crate::pe::{Pe, SECTION_CODE_EXEC_READ};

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

/// The MCI command cave V1 formats (the alias is the game's own, `alias mov`).
pub const PUT_FORMAT: &[u8] = b"put mov destination at 0 0 %d %d\0";

/// Name of the added section.
pub const SECTION_NAME: &str = ".lnch";
/// Offset of the scale byte within the section; the code is padded with int3 up to it.
pub const FACTOR_OFF: usize = 0x300;

/// The cave's layout: offsets of each cave and of the scale byte within the section.
pub struct Layout {
    pub cave_a: usize,
    pub cave_b: usize,
    pub cave_c: usize,
    pub cave_e1: usize,
    pub cave_e2: usize,
    pub cave_h: usize,
    pub cave_v1: usize,
    pub cave_v2: usize,
    /// The `put` command's format string (read-only data after the caves).
    pub fmt: usize,
    pub factor: usize,
}

/// A tiny x86-32 emitter with label fix-ups, enough for the caves.
struct Asm {
    code: Vec<u8>,
    base: u32,
    /// (position of the rel8 byte, target label id)
    rel8: Vec<(usize, usize)>,
    /// (position of a 32-bit absolute operand, target label id): the label's absolute address.
    abs32: Vec<(usize, usize)>,
    labels: Vec<Option<usize>>,
}

impl Asm {
    fn new(base: u32) -> Self {
        Asm { code: Vec::new(), base, rel8: Vec::new(), abs32: Vec::new(), labels: Vec::new() }
    }
    fn pos(&self) -> usize {
        self.code.len()
    }
    fn va(&self) -> u32 {
        self.base + self.code.len() as u32
    }
    fn emit(&mut self, b: &[u8]) {
        self.code.extend_from_slice(b);
    }
    /// An opcode followed by an absolute 32-bit address operand.
    fn op_abs(&mut self, op: &[u8], addr: u32) {
        self.emit(op);
        self.emit(&addr.to_le_bytes());
    }
    fn label(&mut self) -> usize {
        self.labels.push(None);
        self.labels.len() - 1
    }
    fn place(&mut self, l: usize) {
        self.labels[l] = Some(self.pos());
    }
    /// A short conditional/unconditional jump: `opcode rel8`.
    fn jump8(&mut self, opcode: u8, l: usize) {
        self.emit(&[opcode, 0]);
        self.rel8.push((self.pos() - 1, l));
    }
    /// `push imm32` of a label's absolute address (filled in by `finish`).
    fn push_label(&mut self, l: usize) {
        self.emit(&[0x68, 0, 0, 0, 0]);
        self.abs32.push((self.pos() - 4, l));
    }
    /// `call rel32` to an absolute address.
    fn call(&mut self, target: u32) {
        let next = self.va() + 5;
        self.emit(&[0xe8]);
        self.emit(&target.wrapping_sub(next).to_le_bytes());
    }
    fn finish(mut self) -> Vec<u8> {
        for (at, l) in &self.rel8 {
            let target = self.labels[*l].expect("label placed");
            let disp = target as isize - (*at as isize + 1);
            assert!((-128..=127).contains(&disp), "short jump out of range");
            self.code[*at] = disp as i8 as u8;
        }
        for (at, l) in &self.abs32 {
            let target = self.base + self.labels[*l].expect("label placed") as u32;
            self.code[*at..*at + 4].copy_from_slice(&target.to_le_bytes());
        }
        self.code
    }
}

/// Assemble the section's contents for `factor` (1..=3) placed at absolute `cave_va`, for the
/// edition whose addresses `e` holds. Deterministic: the same inputs give the same bytes.
pub fn assemble(factor: u8, cave_va: u32, e: &Engine) -> (Vec<u8>, Layout) {
    assert!((1..=3).contains(&factor), "factor must be 1, 2 or 3");
    let fva = cave_va + FACTOR_OFF as u32;
    let mut a = Asm::new(cave_va);

    // ---- cave A: ESI = (client_w / F) & ~3 ; EBX = (client_h - hint) / F ; hint and flag stored
    let cave_a = a.pos();
    a.emit(&[0x31, 0xc0]); // xor eax,eax            (hint = 0)
    a.op_abs(&[0x83, 0x3d], e.hint_under_map); a.emit(&[0x00]); // cmp dword [HINT_UNDER_MAP],0
    let no_hint = a.label();
    a.jump8(0x74, no_hint); // je no_hint
    a.call(e.hint_height_fn); // call hint_height_fn   (EAX = hint height)
    a.place(no_hint);
    a.op_abs(&[0xa3], e.hint_h); // mov [HINT_H],eax
    a.op_abs(&[0xc7, 0x05], e.full_client); a.emit(&[1, 0, 0, 0]); // mov dword [FULL_CLIENT],1
    a.emit(&[0x89, 0xc1]); // mov ecx,eax            (ecx = hint)
    a.op_abs(&[0xa1], e.client_h); // mov eax,[CLIENT_H]
    a.emit(&[0x29, 0xc8]); // sub eax,ecx
    a.op_abs(&[0x0f, 0xb6, 0x0d], fva); // movzx ecx,byte [F]
    a.emit(&[0x99]); // cdq
    a.emit(&[0xf7, 0xf9]); // idiv ecx               (eax = (h - hint) / F)
    a.emit(&[0x89, 0xc3]); // mov ebx,eax
    a.op_abs(&[0xa1], e.client_w); // mov eax,[CLIENT_W]
    a.emit(&[0x99]); // cdq
    a.emit(&[0xf7, 0xf9]); // idiv ecx               (eax = w / F)
    a.emit(&[0x83, 0xe0, 0xfc]); // and eax,-4
    a.emit(&[0x89, 0xc6]); // mov esi,eax
    a.emit(&[0xc3]); // ret

    // ---- cave B (leg 11, 4.1): placement's two replaced instructions, then (F > 1, and
    // BUF * F fits the client) the draw rectangle is BUF * F and the scaled flag goes up: at
    // (0, 0) for the battle (the buffer is the whole client), centred by the game's own rule for
    // a 640 x 480 screen. When it would not fit (window mode), the game's 1:1 placement stands.
    let cave_b = a.pos();
    a.emit(&[0x31, 0xed]); // xor ebp,ebp            (replaced)
    a.op_abs(&[0x89, 0x2d], e.place_tail_word); // mov [tail word],ebp (replaced)
    a.op_abs(&[0x0f, 0xb6, 0x0d], fva); // movzx ecx,byte [F]
    a.emit(&[0x83, 0xf9, 0x01]); // cmp ecx,1
    let b_done = a.label();
    a.jump8(0x76, b_done); // jbe done               (F == 1: the game's placement stands)
    a.op_abs(&[0xa1], e.buf_w); // mov eax,[BUF_W]
    a.emit(&[0x0f, 0xaf, 0xc1]); // imul eax,ecx          (eax = BUF_W * F)
    a.op_abs(&[0x3b, 0x05], e.client_w); // cmp eax,[CLIENT_W]
    a.jump8(0x7f, b_done); // jg done                (would not fit: 1:1 stands)
    a.op_abs(&[0x8b, 0x15], e.buf_h); // mov edx,[BUF_H]
    a.emit(&[0x0f, 0xaf, 0xd1]); // imul edx,ecx          (edx = BUF_H * F)
    a.op_abs(&[0x8b, 0x0d], e.client_h); // mov ecx,[CLIENT_H]
    a.op_abs(&[0x2b, 0x0d], e.hint_h); // sub ecx,[HINT_H]   (ecx = CLIENT_H - HINT_H)
    a.emit(&[0x39, 0xca]); // cmp edx,ecx
    a.jump8(0x7f, b_done); // jg done                (would not fit: 1:1 stands)
    a.op_abs(&[0xa3], e.draw_w); // mov [DRAW_W],eax
    a.op_abs(&[0x89, 0x15], e.draw_h); // mov [DRAW_H],edx
    a.op_abs(&[0xc7, 0x05], e.scaled); a.emit(&[1, 0, 0, 0]); // mov dword [SCALED],1
    a.op_abs(&[0x83, 0x3d], e.full_client); a.emit(&[0x00]); // cmp dword [FULL_CLIENT],0
    let centred = a.label();
    a.jump8(0x74, centred); // je centred
    a.op_abs(&[0xc7, 0x05], e.draw_x); a.emit(&[0, 0, 0, 0]); // mov dword [DRAW_X],0  (the battle)
    a.op_abs(&[0xc7, 0x05], e.draw_y); a.emit(&[0, 0, 0, 0]); // mov dword [DRAW_Y],0
    a.emit(&[0xc3]); // ret
    a.place(centred); // a 640 x 480 screen
    a.op_abs(&[0x2b, 0x05], e.client_w); // sub eax,[CLIENT_W] (DRAW_W - CLIENT_W <= 0)
    a.emit(&[0xf7, 0xd8]); // neg eax
    a.emit(&[0xd1, 0xe8]); // shr eax,1
    a.emit(&[0x83, 0xe0, 0xfc]); // and eax,-4          (the game's own x rule)
    a.op_abs(&[0xa3], e.draw_x); // mov [DRAW_X],eax
    a.emit(&[0x29, 0xd1]); // sub ecx,edx            (CLIENT_H - HINT_H - DRAW_H >= 0)
    a.emit(&[0xd1, 0xe9]); // shr ecx,1
    a.op_abs(&[0x89, 0x0d], e.draw_y); // mov [DRAW_Y],ecx
    a.place(b_done);
    a.emit(&[0xc3]); // ret

    // ---- cave C: stdcall with the copy blitter's 8 arguments. On entry [esp+4] = dstDC,
    // +8 dx, +0xc dy, +0x10 w, +0x14 h, +0x18 srcDC, +0x1c sx, +0x20 sy. Every push moves the
    // remaining slots 4 further away, hence the operands below (checked in a unit test).
    let cave_c = a.pos();
    a.op_abs(&[0x83, 0x3d], e.scaled); a.emit(&[0x00]); // cmp dword [SCALED],0
    let scaled = a.label();
    a.jump8(0x75, scaled); // jne scaled
    a.op_abs(&[0xff, 0x25], e.blit_ptr); // jmp dword ptr [BLIT_PTR] (1:1, stack untouched)
    a.place(scaled);
    a.op_abs(&[0x0f, 0xb6, 0x0d], fva); // movzx ecx,byte [F]
    a.emit(&[0xff, 0x74, 0x24, 0x14]); // push dword [esp+0x14]   hSrc = h
    a.emit(&[0xff, 0x74, 0x24, 0x14]); // push dword [esp+0x14]   wSrc = w
    a.emit(&[0xff, 0x74, 0x24, 0x28]); // push dword [esp+0x28]   ySrc = sy
    a.emit(&[0xff, 0x74, 0x24, 0x28]); // push dword [esp+0x28]   xSrc = sx
    a.emit(&[0xff, 0x74, 0x24, 0x28]); // push dword [esp+0x28]   srcDC
    a.emit(&[0x8b, 0x44, 0x24, 0x28]); // mov eax,[esp+0x28]      h
    a.emit(&[0x0f, 0xaf, 0xc1]); // imul eax,ecx
    a.emit(&[0x50]); // push eax                                 hDst = h * F
    a.emit(&[0x8b, 0x44, 0x24, 0x28]); // mov eax,[esp+0x28]      w
    a.emit(&[0x0f, 0xaf, 0xc1]); // imul eax,ecx
    a.emit(&[0x50]); // push eax                                 wDst = w * F
    a.emit(&[0x8b, 0x44, 0x24, 0x28]); // mov eax,[esp+0x28]      dy
    a.op_abs(&[0x2b, 0x05], e.draw_y); // sub eax,[DRAW_Y]
    a.emit(&[0x0f, 0xaf, 0xc1]); // imul eax,ecx
    a.op_abs(&[0x03, 0x05], e.draw_y); // add eax,[DRAW_Y]
    a.emit(&[0x50]); // push eax                                 yDst = DRAW_Y + (dy - DRAW_Y) * F
    a.emit(&[0x8b, 0x44, 0x24, 0x28]); // mov eax,[esp+0x28]      dx
    a.op_abs(&[0x2b, 0x05], e.draw_x); // sub eax,[DRAW_X]
    a.emit(&[0x0f, 0xaf, 0xc1]); // imul eax,ecx
    a.op_abs(&[0x03, 0x05], e.draw_x); // add eax,[DRAW_X]
    a.emit(&[0x50]); // push eax                                 xDst = DRAW_X + (dx - DRAW_X) * F
    a.emit(&[0xff, 0x74, 0x24, 0x28]); // push dword [esp+0x28]   dstDC
    a.call(e.stretch_fn); // call the stand-in (stdcall, pops its 10 arguments)
    a.emit(&[0xc2, 0x20, 0x00]); // ret 0x20               (our 8 arguments)

    // ---- caves E1, E2: the replaced MOV/ADD with the cursor's buffer coordinate scaled by
    // the effective factor (the stack slot is one return address further away in here).
    let cave_e = |a: &mut Asm, win: u32| {
        let at = a.pos();
        a.emit(&[0x8b, 0x44, 0x24, 0x14]); // mov eax,[esp+0x14]
        a.op_abs(&[0x0f, 0xb6, 0x0d], fva); // movzx ecx,byte [F]
        a.op_abs(&[0x83, 0x3d], e.scaled); a.emit(&[0x00]); // cmp dword [SCALED],0
        let have = a.label();
        a.jump8(0x75, have); // jne have
        a.emit(&[0xb9, 1, 0, 0, 0]); // mov ecx,1
        a.place(have);
        a.emit(&[0x0f, 0xaf, 0xc1]); // imul eax,ecx
        a.op_abs(&[0x03, 0x05], win); // add eax,[WIN_Y|WIN_X]
        a.emit(&[0xc3]); // ret
        at
    };
    let cave_e1 = cave_e(&mut a, e.win_y);
    let cave_e2 = cave_e(&mut a, e.win_x);

    // ---- cave H: EBX (= DRAW_X) += DRAW_W / 2, for the centred hint text (TA_CENTER, P7a).
    let cave_h = a.pos();
    a.op_abs(&[0xa1], e.draw_w); // mov eax,[DRAW_W]
    a.emit(&[0xd1, 0xe8]); // shr eax,1
    a.emit(&[0x01, 0xc3]); // add ebx,eax
    a.emit(&[0xc3]); // ret

    // ---- caves V1, V2 (leg 11, 4.3): stdcall with MoveWindow's 6 arguments; on entry
    // [esp+4] = hwnd, +8 x, +0xc y, +0x10 w, +0x14 h, +0x18 repaint. Both move the movie's frame
    // to w * eff x h * eff at the same place; V1 then has MCI stretch the movie to fill that whole
    // frame (the maintainer, 2026-11-24: the 320 x 240 intro sat in the frame's top-left quarter at its own
    // size times eff). Every push moves the next wanted slot to the same displacement (unit test).
    let fmt = a.label();
    let push_scaled_move = |a: &mut Asm, d: u8| {
        a.emit(&[0xff, 0x74, 0x24, d]); // push dword [esp+d]    repaint
        a.emit(&[0x8b, 0x44, 0x24, d]); // mov eax,[esp+d]       h
        a.emit(&[0x0f, 0xaf, 0xc1]); // imul eax,ecx
        a.emit(&[0x50]); // push eax                             h * eff
        a.emit(&[0x8b, 0x44, 0x24, d]); // mov eax,[esp+d]       w
        a.emit(&[0x0f, 0xaf, 0xc1]); // imul eax,ecx
        a.emit(&[0x50]); // push eax                             w * eff
        a.emit(&[0xff, 0x74, 0x24, d]); // push dword [esp+d]    y
        a.emit(&[0xff, 0x74, 0x24, d]); // push dword [esp+d]    x
        a.emit(&[0xff, 0x74, 0x24, d]); // push dword [esp+d]    hwnd
        a.op_abs(&[0xff, 0x15], e.imp_move_window); // call [MoveWindow]
    };
    let eff_in_ecx = |a: &mut Asm| {
        a.op_abs(&[0x0f, 0xb6, 0x0d], fva); // movzx ecx,byte [F]
        a.op_abs(&[0x83, 0x3d], e.scaled); a.emit(&[0x00]); // cmp dword [SCALED],0
        let have = a.label();
        a.jump8(0x75, have); // jne have
        a.emit(&[0xb9, 1, 0, 0, 0]); // mov ecx,1
        a.place(have);
    };
    let cave_v1 = a.pos();
    a.emit(&[0x83, 0xec, 0x50]); // sub esp,0x50          (rect at [esp], string at [esp+0x10])
    a.emit(&[0x8d, 0x04, 0x24]); // lea eax,[esp]
    a.emit(&[0x50]); // push eax
    a.emit(&[0xff, 0x74, 0x24, 0x58]); // push dword [esp+0x58]   hwnd
    // The movie's own size. Unused since the movie fills the frame (2026-11-24); the call stays so
    // the per-edition import table, the port tool and the cave layout tests are unchanged.
    a.op_abs(&[0xff, 0x15], e.imp_get_client_rect); // call [GetClientRect]
    eff_in_ecx(&mut a);
    push_scaled_move(&mut a, 0x68);
    a.op_abs(&[0x0f, 0xb6, 0x0d], fva); // movzx ecx,byte [F]  (the call clobbered ECX)
    a.op_abs(&[0x83, 0x3d], e.scaled); a.emit(&[0x00]); // cmp dword [SCALED],0
    let v1_done = a.label();
    a.jump8(0x74, v1_done); // je done
    a.emit(&[0x83, 0xf9, 0x01]); // cmp ecx,1
    a.jump8(0x76, v1_done); // jbe done               (eff == 1: no MCI command at all)
    a.emit(&[0x8b, 0x44, 0x24, 0x64]); // mov eax,[esp+0x64]  h (the entry argument)
    a.emit(&[0x0f, 0xaf, 0xc1]); // imul eax,ecx
    a.emit(&[0x50]); // push eax
    a.emit(&[0x8b, 0x44, 0x24, 0x64]); // mov eax,[esp+0x64]  w (one push deeper)
    a.emit(&[0x0f, 0xaf, 0xc1]); // imul eax,ecx
    a.emit(&[0x50]); // push eax
    a.push_label(fmt); // push fmt
    a.emit(&[0x8d, 0x44, 0x24, 0x1c]); // lea eax,[esp+0x1c]  the string buffer
    a.emit(&[0x50]); // push eax
    a.op_abs(&[0xff, 0x15], e.imp_wsprintf); // call [wsprintfA] (cdecl)
    a.emit(&[0x83, 0xc4, 0x10]); // add esp,0x10
    a.emit(&[0x6a, 0x00]); // push 0                  hwndCallback
    a.emit(&[0x6a, 0x00]); // push 0                  cchReturn
    a.emit(&[0x6a, 0x00]); // push 0                  lpstrReturn
    a.emit(&[0x8d, 0x44, 0x24, 0x1c]); // lea eax,[esp+0x1c]
    a.emit(&[0x50]); // push eax                       "put mov destination at 0 0 W H"
    a.op_abs(&[0xff, 0x15], e.imp_mci_send_string); // call [mciSendStringA] (result ignored)
    a.place(v1_done);
    a.emit(&[0x83, 0xc4, 0x50]); // add esp,0x50
    a.emit(&[0xc2, 0x18, 0x00]); // ret 0x18

    let cave_v2 = a.pos();
    eff_in_ecx(&mut a);
    push_scaled_move(&mut a, 0x18);
    a.emit(&[0xc2, 0x18, 0x00]); // ret 0x18

    let fmt_at = a.pos();
    a.place(fmt);
    a.emit(PUT_FORMAT);

    let mut code = a.finish();
    assert!(code.len() < FACTOR_OFF, "cave code must fit before the scale byte");
    code.resize(FACTOR_OFF, 0xcc); // int3 padding: never reached
    code.push(factor);
    code.resize(FACTOR_OFF + 16, 0);
    (code, Layout { cave_a, cave_b, cave_c, cave_e1, cave_e2, cave_h, cave_v1, cave_v2, fmt: fmt_at, factor: FACTOR_OFF })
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

/// Every call site with the offset of the cave it calls, in section order.
fn call_sites<'m>(m: &'m EngineMap, l: &Layout) -> [(&'m Site, usize); 8] {
    [
        (&m.b, l.cave_b),
        (&m.c, l.cave_c),
        (&m.e1, l.cave_e1),
        (&m.e2, l.cave_e2),
        (&m.h1, l.cave_h),
        (&m.h2, l.cave_h),
        (&m.v1, l.cave_v1),
        (&m.v2, l.cave_v2),
    ]
}

/// Add the cave section to `bytes` (the whole executable) and redirect all nine sites of the
/// edition `m` describes, after checking every original byte first (a failure leaves the file
/// untouched). Also neutralises relocation entries inside the sites.
pub fn apply(bytes: &mut Vec<u8>, factor: u8, m: &EngineMap) -> Result<()> {
    if !(1..=3).contains(&factor) {
        return Err(Error::Unsupported(format!("picture scale {factor} (1, 2 or 3 are supported)")));
    }
    let pe = Pe::parse(bytes)?;
    let off = |va: u32, what: &str| pe.va_to_offset(va).ok_or_else(|| Error::Verify(format!("cave {what} is not in the file")));
    let off_a = off(m.a.va, &m.a.name)?;
    check(bytes, off_a, &m.a.original, &m.a.name)?;
    let (probe, probe_layout) = assemble(factor, 0, &m.engine);
    let mut site_offs = Vec::new();
    for (s, _) in call_sites(m, &probe_layout) {
        let o = off(s.va, &s.name)?;
        check(bytes, o, &s.original, &s.name)?;
        site_offs.push(o);
    }
    // The section's address is known only once appended; assemble twice (cheap, deterministic).
    let cave_va = Pe::append_section(bytes, SECTION_NAME, &probe, SECTION_CODE_EXEC_READ)?;
    let (code, layout) = assemble(factor, cave_va, &m.engine);
    let pe = Pe::parse(bytes)?;
    let cave_off = pe
        .va_to_offset(cave_va)
        .ok_or_else(|| Error::Verify("the added section did not map back".into()))?;
    bytes[cave_off..cave_off + code.len()].copy_from_slice(&code);
    bytes[off_a..off_a + SITE_A_LEN].copy_from_slice(&site_a_bytes(m, cave_va + layout.cave_a as u32));
    for ((s, cave), o) in call_sites(m, &layout).into_iter().zip(site_offs) {
        let b = site_call_bytes(s, cave_va + cave as u32);
        bytes[o..o + b.len()].copy_from_slice(&b);
    }
    pe.neutralise_relocs(bytes, &m.ranges())?;
    Ok(())
}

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

    #[test]
    fn site_bytes_point_at_the_caves() {
        let m = EngineMap::v100();
        let a = site_a_bytes(&m, 0x5f0000);
        assert_eq!(a[0], 0xe8);
        assert_eq!(m.a.va as i64 + 5 + rel32(&a, 1) as i64, 0x5f0000);
        assert_eq!(a[5], 0xe9);
        assert_eq!(m.a.va as i64 + 10 + rel32(&a, 6) as i64, m.engine.site_a_resume as i64);
        assert!(a[10..].iter().all(|&x| x == 0x90));
        for s in [&m.b, &m.c, &m.e1, &m.e2, &m.h1, &m.h2, &m.v1, &m.v2] {
            let b = site_call_bytes(s, 0x5f0040);
            assert_eq!(b.len(), s.original.len(), "{}", s.name);
            assert_eq!(s.va as i64 + 5 + rel32(&b, 1) as i64, 0x5f0040, "{}", s.name);
            assert!(b[5..].iter().all(|&x| x == 0x90), "{}", s.name);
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
    fn caves_reference_the_right_places() {
        let m = EngineMap::v100();
        for f in 1..=3u8 {
            let (code, l) = assemble(f, BASE, &m.engine);
            assert_eq!(code[l.factor], f);
            assert_eq!(code.len(), FACTOR_OFF + 16);
            // cave A calls the hint function.
            let ca = l.cave_a + code[l.cave_a..].iter().position(|&x| x == 0xe8).unwrap();
            assert_eq!(call_target(&code, BASE, ca), m.engine.hint_height_fn);
            // cave B starts with the two replaced instructions, byte for byte.
            assert_eq!(&code[l.cave_b..l.cave_b + 8], &m.b.original[..]);
            // cave C: flag check, then the tail jump through the blitter pointer.
            assert_eq!(&code[l.cave_c..l.cave_c + 2], &[0x83, 0x3d]);
            assert_eq!(u32_at(&code, l.cave_c + 2), m.engine.scaled);
            assert_eq!(&code[l.cave_c + 7..l.cave_c + 9], &[0x75, 0x06]);
            assert_eq!(&code[l.cave_c + 9..l.cave_c + 11], &[0xff, 0x25]);
            assert_eq!(u32_at(&code, l.cave_c + 11), m.engine.blit_ptr);
            // cave C's one call reaches the StretchBlt stand-in and is followed by ret 0x20.
            let cc = l.cave_c + code[l.cave_c..l.cave_e1].iter().position(|&x| x == 0xe8).unwrap();
            assert_eq!(call_target(&code, BASE, cc), m.engine.stretch_fn);
            assert_eq!(&code[cc + 5..cc + 8], &[0xc2, 0x20, 0x00]);
            assert_eq!(cc + 8, l.cave_e1);
            // E1/E2 end by adding the window's y and x.
            assert_eq!(u32_at(&code, l.cave_e2 - 5), m.engine.win_y);
            assert_eq!(u32_at(&code, l.cave_h - 5), m.engine.win_x);
            // cave H reads DRAW_W, halves it, adds it to EBX.
            assert_eq!(&code[l.cave_h..l.cave_h + 10], &[0xa1, 0xfc, 0xc1, 0x50, 0x00, 0xd1, 0xe8, 0x01, 0xc3, 0xc3]);
            // Every cave ends just before the next one starts, with ret (or ret 0x20, ret 0x18).
            for end in [l.cave_b, l.cave_c, l.cave_e2, l.cave_h, l.cave_v1] {
                assert_eq!(code[end - 1], 0xc3, "ret before {end:#x}");
            }
            assert_eq!(&code[l.cave_v2 - 3..l.cave_v2], &[0xc2, 0x18, 0x00]);
            assert_eq!(&code[l.fmt - 3..l.fmt], &[0xc2, 0x18, 0x00]);
            // The format string follows the caves, NUL-terminated, then int3 up to the scale byte.
            assert_eq!(&code[l.fmt..l.fmt + PUT_FORMAT.len()], PUT_FORMAT);
            let last_code = code[..l.factor].iter().rposition(|&x| x != 0xcc).unwrap();
            assert_eq!(last_code, l.fmt + PUT_FORMAT.len() - 1);
            assert_eq!(l.factor, 0x300);
            // The scale byte is read exactly eight times: caves A, B, C, E1, E2, V1 (twice), V2.
            let needle = (BASE + l.factor as u32).to_le_bytes();
            assert_eq!(code.windows(4).filter(|w| *w == needle).count(), 8);
            // V1's push of the format string names its absolute address.
            let fmt_va = (BASE + l.fmt as u32).to_le_bytes();
            let mut push_fmt = vec![0x68];
            push_fmt.extend_from_slice(&fmt_va);
            assert_eq!(code[l.cave_v1..l.cave_v2].windows(5).filter(|w| *w == &push_fmt[..]).count(), 1);
            // The four import slots are called through, each from the caves that need it.
            let calls = |slot: u32| {
                let mut n = vec![0xff, 0x15];
                n.extend_from_slice(&slot.to_le_bytes());
                code.windows(6).filter(|w| *w == &n[..]).count()
            };
            assert_eq!(calls(m.engine.imp_get_client_rect), 1);
            assert_eq!(calls(m.engine.imp_move_window), 2);
            assert_eq!(calls(m.engine.imp_wsprintf), 1);
            assert_eq!(calls(m.engine.imp_mci_send_string), 1);
        }
        let (c1, _) = assemble(2, BASE, &m.engine);
        let (c2, _) = assemble(2, BASE, &m.engine);
        assert_eq!(c1, c2, "deterministic");
    }

    /// Cave B is byte for byte the design's (leg 11, 4.1) for the 1.00 map with the section at
    /// 0x0051e000 (scale byte at 0x0051e300): the oracle was assembled and disassembled by hand.
    #[test]
    fn cave_b_is_the_designed_bytes() {
        let oracle = crate::patch::hex_bytes(concat!(
            "31ed892d5ce049000fb60d00e3510083f9017678a1d8c150000fafc13b057cae50007f688b15dcc150000fafd1",
            "8b0d80ae50002b0d8cae500039ca7f4fa3fcc15000891500c25000c70504c2500001000000833d90ae5000007415",
            "c705f4c1500000000000c705f8c1500000000000c32b057cae5000f7d8d1e883e0fca3f4c1500029d1d1e9890df8",
            "c15000c3",
        ))
        .unwrap();
        let (code, l) = assemble(2, BASE, &EngineMap::v100().engine);
        assert_eq!(oracle.len(), 141);
        assert_eq!(&code[l.cave_b..l.cave_c], &oracle[..]);
    }

    /// Model a cave's stack: the symbolic values pushed, the pushes and loads it makes
    /// (`push [esp+d]`, `mov eax,[esp+d]`, `imul eax,ecx`, `push eax`), up to the first `call`.
    /// Returns the stack (top last) and the index of the call.
    fn model_stack(code: &[u8], mut i: usize, mut stack: Vec<i64>) -> (Vec<i64>, usize) {
        let at = |stack: &Vec<i64>, disp: usize| stack[stack.len() - 1 - disp / 4];
        let mut eax = -1i64;
        loop {
            match code[i] {
                0xff if code[i + 1] == 0x74 => {
                    assert_eq!(code[i + 2], 0x24);
                    let v = at(&stack, code[i + 3] as usize);
                    stack.push(v);
                    i += 4;
                }
                0xff if code[i + 1] == 0x15 => return (stack, i),
                0x8b => {
                    assert_eq!(&code[i + 1..i + 3], &[0x44, 0x24]);
                    eax = at(&stack, code[i + 3] as usize);
                    i += 4;
                }
                0x0f => i += 3, // imul eax,ecx
                0x50 => {
                    stack.push(100 + eax); // "derived from slot eax"
                    i += 1;
                }
                b => panic!("unexpected opcode {b:#x} at {i:#x}"),
            }
        }
    }

    /// Caves V1 and V2 pass MoveWindow (hwnd, x, y, w * eff, h * eff, repaint) from their own
    /// six arguments; V1's local frame and its two later calls line up too.
    #[test]
    fn caves_v1_and_v2_move_the_frame_and_scale_the_movie() {
        let m = EngineMap::v100();
        let (code, l) = assemble(2, BASE, &m.engine);
        // Entry stack: [ret, hwnd, x, y, w, h, repaint] as slots 0..6 (top of stack last).
        let entry: Vec<i64> = (0..7).rev().collect();
        // V2: past movzx (7), cmp (7), jne (2), mov ecx,1 (5).
        let (stack, call) = model_stack(&code, l.cave_v2 + 21, entry.clone());
        assert_eq!(&code[call..call + 2], &[0xff, 0x15]);
        assert_eq!(u32_at(&code, call + 2), m.engine.imp_move_window);
        let args: Vec<i64> = stack.iter().rev().take(6).copied().collect();
        assert_eq!(args, vec![1, 2, 3, 104, 105, 6]);
        // V1: sub esp,0x50 makes 20 local slots (rect 0..3, string 4..19), then GetClientRect
        // takes (hwnd, &rect).
        assert_eq!(&code[l.cave_v1..l.cave_v1 + 3], &[0x83, 0xec, 0x50]);
        let mut v1 = entry;
        v1.extend((0..20).map(|k| -1000 - k)); // locals, [esp] = -1019 .. [esp+0x4c] = -1000
        v1.push(-2000); // push eax (&rect)
        let (after_rect_push, call0) = model_stack(&code, l.cave_v1 + 7, v1);
        assert_eq!(u32_at(&code, call0 + 2), m.engine.imp_get_client_rect);
        assert_eq!(after_rect_push.iter().rev().take(2).copied().collect::<Vec<_>>(), vec![1, -2000]);
        let mut frame = after_rect_push;
        frame.truncate(frame.len() - 2); // stdcall: GetClientRect pops its two
        // Past the call (6), movzx (7), cmp (7), jne (2), mov ecx,1 (5).
        let (stack, call1) = model_stack(&code, call0 + 27, frame.clone());
        assert_eq!(u32_at(&code, call1 + 2), m.engine.imp_move_window);
        let args: Vec<i64> = stack.iter().rev().take(6).copied().collect();
        assert_eq!(args, vec![1, 2, 3, 104, 105, 6]);
        // After MoveWindow pops six, the MCI rectangle reads the entry h at [esp+0x64] and, one
        // push deeper, the entry w at [esp+0x64] again, so the movie fills the w*eff x h*eff frame
        // (negative control: the old reads at [esp+0xc] reached the GetClientRect rectangle).
        let mcis: Vec<usize> = (call1..l.cave_v2 - 4)
            .filter(|&i| code[i..i + 3] == [0x8b, 0x44, 0x24] && code[i + 4..i + 7] == [0x0f, 0xaf, 0xc1])
            .collect();
        assert_eq!(mcis.len(), 2, "two scaled reads after MoveWindow");
        assert!(mcis.iter().all(|&i| code[i + 3] == 0x64));
        let slot = |st: &Vec<i64>, d: u8| st[st.len() - 1 - usize::from(d) / 4];
        assert_eq!(slot(&frame, 0x64), 5, "first read is h");
        let mut deeper = frame.clone();
        deeper.push(-3000);
        assert_eq!(slot(&deeper, 0x64), 4, "second read is w");
        assert_ne!(slot(&frame, 0x0c), 5);
        // The string buffer at [esp+0x10] is [esp+0x1c] after three pushes.
        assert_eq!(frame[frame.len() - 1 - 4], -1015);
        // V1 ends add esp,0x50; ret 0x18.
        assert_eq!(&code[l.cave_v2 - 6..l.cave_v2], &[0x83, 0xc4, 0x50, 0xc2, 0x18, 0x00]);
    }

    /// Simulate cave C's pushes on a model stack and check every argument lands in place.
    #[test]
    fn cave_c_passes_the_scaled_rectangle() {
        let m = EngineMap::v100();
        let (code, l) = assemble(3, BASE, &m.engine);
        // Entry stack: [ret, dstDC, dx, dy, w, h, srcDC, sx, sy] as symbolic slot numbers 0..8.
        let mut stack: Vec<i64> = (0..9).rev().collect(); // top of stack is the last element
        let at = |stack: &Vec<i64>, disp: usize| stack[stack.len() - 1 - disp / 4];
        let mut i = l.cave_c + 15 + 7; // past the flag check, the tail jump and movzx
        let mut eax = -1i64;
        loop {
            match code[i] {
                0xff => {
                    // push dword [esp+disp8]
                    assert_eq!(&code[i + 1..i + 3], &[0x74, 0x24]);
                    let v = at(&stack, code[i + 3] as usize);
                    stack.push(v);
                    i += 4;
                }
                0x8b => {
                    assert_eq!(&code[i + 1..i + 3], &[0x44, 0x24]);
                    eax = at(&stack, code[i + 3] as usize);
                    i += 4;
                }
                0x0f => i += 3, // imul eax,ecx
                0x2b | 0x03 => i += 6, // sub/add eax,[DRAW_x]
                0x50 => {
                    stack.push(100 + eax); // marks "derived from slot eax"
                    i += 1;
                }
                0xe8 => break,
                b => panic!("unexpected opcode {b:#x} at {i:#x}"),
            }
        }
        // The callee sees, from [esp] upwards: dstDC, x', y', w', h', srcDC, sx, sy, w, h.
        let args: Vec<i64> = stack.iter().rev().take(10).copied().collect();
        assert_eq!(args, vec![1, 102, 103, 104, 105, 6, 7, 8, 4, 5]);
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
        apply(&mut b, 2, &m).unwrap();
        let pe = Pe::parse(&b).unwrap();
        let sec = pe.sections.last().unwrap();
        assert_eq!(sec.name, SECTION_NAME);
        let cave_va = pe.image_base + sec.va;
        let (code, l) = assemble(2, cave_va, &m.engine);
        assert_eq!(&b[sec.raw as usize..sec.raw as usize + code.len()], &code[..]);
        // Each site calls its cave; both H sites call the same one.
        let target = |va: u32| {
            let o = pe.va_to_offset(va).unwrap();
            call_target(&b, va - o as u32, o)
        };
        assert_eq!(target(m.a.va), cave_va + l.cave_a as u32);
        assert_eq!(target(m.b.va), cave_va + l.cave_b as u32);
        assert_eq!(target(m.c.va), cave_va + l.cave_c as u32);
        assert_eq!(target(m.e1.va), cave_va + l.cave_e1 as u32);
        assert_eq!(target(m.e2.va), cave_va + l.cave_e2 as u32);
        assert_eq!(target(m.h1.va), cave_va + l.cave_h as u32);
        assert_eq!(target(m.h2.va), cave_va + l.cave_h as u32);
        assert_eq!(target(m.v1.va), cave_va + l.cave_v1 as u32);
        assert_eq!(target(m.v2.va), cave_va + l.cave_v2 as u32);
        // Only the nine sites, the headers and the new section changed.
        let inside = |i: usize| {
            m.ranges().iter().any(|&(va, n)| {
                let o = pe.va_to_offset(va).unwrap();
                i >= o && i < o + n as usize
            })
        };
        let changed: Vec<usize> = (0..before.len()).filter(|&i| before[i] != b[i]).collect();
        assert!(changed.iter().all(|&i| inside(i) || i < 0x400), "{changed:x?}");
        // Refuses a second time (the originals are gone), and a bad factor.
        assert!(apply(&mut b, 2, &m).is_err());
        assert!(apply(&mut before.clone(), 4, &m).is_err());
        // A single wrong original byte anywhere refuses and leaves the file untouched.
        let mut bad = before.clone();
        let o = pe.va_to_offset(m.h2.va).unwrap();
        bad[o] ^= 1;
        let snapshot = bad.clone();
        assert!(apply(&mut bad, 2, &m).is_err());
        assert_eq!(bad, snapshot);
    }
}
