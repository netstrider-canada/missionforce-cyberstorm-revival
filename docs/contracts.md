# Module contracts

The launcher is one Rust crate. Each module below has a fixed public surface, so a module can
change inside without its callers having to guess. The pure modules (`adpcm`, `cave`, `cstorm_set`,
`editions`, `logging`, `modlayer`, `patch`, `pe`, `picture`, `rbx`, `settings`, `wax`) are
`#![forbid(unsafe_code)]`; the modules that call Windows (`cdrom`, `fetch`, `helpmap`, `install`,
`music`, `report`, `shortcut`, `ui`, `vorbis` and the help opener) use `unsafe` only around those
calls, each block with a one-line reason. Only `fetch` (and `update_check` through it) touches the
network. No test fixture contains a byte of Sierra's files: fixtures are generated.

Short labels such as P4, Y1 to Y7, S1 or cave K are the names the patch tables in `patches/` and
the comments in `src/cave.rs` give to each patch, cave and table; look them up there.

Error type: `pub type Result<T> = std::result::Result<T, Error>` with `Error` an enum in
`src/error.rs` (`Io`, `Format(String)`, `Verify(String)`, `Unsupported(String)`), implementing
`Display` in plain words a user can read in a dialog.

## rbx (`src/rbx.rs`) — the game's archive format

From RBXIT's `unrbx.py`/`rbx.py` (format facts): little-endian; header = 4 magic bytes
`9E 9A A9 0B` then `u32 count`; directory = `count` entries of 16 bytes: 12-byte name (cp1252,
NUL-padded, no NUL after 12) + `u32 absolute offset`; each file block at its offset = `u32 size`
then `size` bytes; no padding, no compression. Directory entries are sorted by name; data blocks
are in the original offset order and must be repacked in that order so the archive stays
byte-comparable.

```rust
pub struct Entry { pub name: String, pub data: Vec<u8> }   // in data order
pub struct Archive { pub entries: Vec<Entry> }
impl Archive {
    pub fn parse(bytes: &[u8]) -> Result<Archive>;         // validates magic, bounds, names
    pub fn write(&self) -> Vec<u8>;                         // directory sorted by name, data in self.entries order
}
```
Round-trip rule: `Archive::parse(&a.write())` equals `a`, and for an unmodified archive
`write()` reproduces the input byte for byte (test with a synthetic archive built by the test).

## picture (`src/picture.rs`) — packed picture sets and the fitted Cybrid pictures

The Cybrid ring pictures fitted to the 80 x 80 cell; the formats were read from the game's
archives. `PKX:` file = `PKX:` + two constant dwords + `u32` method 0xe +
`u32` packed size + `u32` unpacked size + the method-0xe (LZ77, 8-bit flag groups, short and long
group-count forms) stream. Picture set = `u32 count`, 12-byte entries (`u32` offset from the entry
itself, `u16` w, `u16` h, `u8` 0, `u8` method, `u16` 0), then the pictures' method-1 (byte
run-length, index 0 transparent) data. The fit is integer-only, so every machine writes the same
bytes.

```rust
pub struct Pkx { pub constants: [u8; 8], pub data: Vec<u8> }
pub fn pkx_read(bytes: &[u8]) -> Result<Pkx>;                     // refuses a wrong method or size
pub fn pkx_write(constants: &[u8; 8], data: &[u8]) -> Result<Vec<u8>>;
pub fn lz_decode(src: &[u8], expected: usize) -> Result<Vec<u8>>; // exactly `expected` bytes or an error
pub fn lz_encode(data: &[u8]) -> Vec<u8>;                         // greedy, back references up to 4096
pub fn rle_decode(src: &[u8], len: usize) -> Result<(Vec<u8>, usize)>;
pub fn rle_encode(pixels: &[u8]) -> Vec<u8>;
pub struct Picture { pub w: u16, pub h: u16, pub flags: [u8; 4], pub pixels: Vec<u8> }
pub fn set_parse(set: &[u8]) -> Result<Vec<Picture>>;            // method-1 pictures only
pub fn set_write(pictures: &[Picture]) -> Result<Vec<u8>>;
pub fn fit_cell(w: usize, h: usize, pixels: &[u8]) -> Result<Vec<u8>>;   // 80 x 80, see picture.rs
pub enum SetFit { AlreadyFitted, Cell { constants: [u8; 8], cell: Vec<u8> } }
pub fn fit_set_cell(chassis: u8, file: &[u8]) -> Result<SetFit>;        // one DMGMINnn.BMX, fitted cell
pub fn write_fitted_set(constants: &[u8; 8], cell: &[u8], shield: &[u8; 256]) -> Result<Vec<u8>>; // 12 pictures
pub fn dark_to_light(palette: &[u8], indices: &[u8]) -> Vec<u8>;       // by integer luma, ties by index
pub fn shield_map(cybrid: &[u8], human: &[u8]) -> [u8; 256];            // even spread, dark to light
pub fn fit_cybdata1(archive: &[u8]) -> Result<(Vec<u8>, usize)>;        // the nine sets 9 to 17
```

`fit_set_cell` refuses, naming the file, a set that does not unpack to its header's size or is
not six equal method-1 pictures of the size `CYBRID_SIZES` lists for that chassis; a
set of twelve 80 x 80 pictures is `AlreadyFitted` (six 80 x 80, an earlier 0.3.1 build, is
refused). A fitted set holds twelve pictures: 0 to 5 the fitted cell, 6 to 11 the same cell
recoloured for the Shields panel ("Green Shields panel pictures": the Cybrid's own indices and
the human sets' `DMGMIN01` to `08` pictures 6 to 11 indices, each ordered dark to light by the
battle palette `SIMGUI.PLX`, mapped evenly). `fit_cybdata1` refuses a missing set by name and
leaves every other entry's bytes and the entry order as they were.

## wax (`src/wax.rs`) — the game's sound container

30-byte header, little-endian, from RBXIT's `wax421.py`: `"WAX:"` (4) | `u32 kind` (1 = PCM,
4 = Sierra ADPCM) | `u32 data_size` (PCM bytes after decode) | `u16 format_tag` (1) |
`u16 channels` | `u32 sample_rate` | `u32 avg_bytes_per_sec` | `u16 block_align` |
`u16 bits_per_sample` | `"da"` (2). Data starts at offset 30, no pad byte. Some headers lie:
channels may say 2 for mono data; bits may say 8. The PCM rewrite sets `kind = 1`,
`bits = 16`, `block_align = 2 * channels`, `avg = rate * block_align`, `data_size = decoded
bytes`, and the channel count the decoder found.

```rust
pub struct Header { pub kind: u32, pub data_size: u32, pub channels: u16, pub rate: u32,
                    pub avg: u32, pub block_align: u16, pub bits: u16 }
pub fn parse_header(bytes: &[u8]) -> Result<(Header, &[u8])>;  // header + payload
pub fn to_pcm(bytes: &[u8]) -> Result<Vec<u8>>;   // kind 1: returned unchanged; kind 4: decoded and re-headed
```
`to_pcm` on a kind-1 file returns the input unchanged (RBXIT leaves PCM files alone).

## adpcm (`src/adpcm.rs`) — Sierra's IMA variant

Standard IMA ADPCM step table (89 entries, 7..32767) and index table (-1,-1,-1,-1,2,4,6,8),
one predictor and index per channel starting at 0. Nibble order, PROVEN against the oracle
2026-11-17: each byte's LOW nibble is the first sample and the HIGH nibble the second (SoX reads
the high nibble first by default, and `wax421.py`'s `-N` flips that, so "reversed" means reversed
relative to SoX). The step is SoX's multiply form, `diff = (step * (2*m + 1)) >> 3` with m the
low three bits of the code, not the textbook shift-and-add form (off by about 2 from the first
sample). Every byte yields exactly two samples; nothing is added or dropped at the end.
Output is signed 16-bit little-endian interleaved. There is no block structure and no header
in the payload (SoX `-t ima` raw). Match SoX's raw-IMA behaviour exactly: predictor starts at
0, index at 0, clamp predictor to i16, clamp index to 0..88, and the channel count is the
header's unless the payload length shows mono: `decode(payload, channels) -> Vec<i16>` decodes,
and `wax` picks the channel count.

```rust
pub fn decode(payload: &[u8], channels: usize) -> Vec<i16>;
```
Tested by encoding a known 16-bit ramp with a reference IMA encoder written in the test
(standard nibble order), swapping nibbles, decoding and comparing within IMA's known error.

## pe (`src/pe.rs`) — minimal PE reader and section appender

PE is the Windows program format (`.exe` and `.dll`); a section is one named block of it.

```rust
pub struct Section { pub name: String, pub va: u32, pub vsize: u32, pub raw: u32, pub rawsize: u32, pub flags: u32 }
pub struct Pe { pub image_base: u32, pub sections: Vec<Section>, pub section_align: u32, pub file_align: u32 }
impl Pe {
    pub fn parse(bytes: &[u8]) -> Result<Pe>;
    pub fn va_to_offset(&self, va: u32) -> Option<usize>;   // through the section table only
    /// Append a new section (name <= 8 bytes, flags e.g. 0x60000020 code|execute|read), fixing
    /// NumberOfSections, SizeOfImage and the section table; returns the new section's VA.
    pub fn append_section(bytes: &mut Vec<u8>, name: &str, data: &[u8], flags: u32) -> Result<u32>;
}
```
Must handle this executable's quirks: Watcom PE with section names BEGTEXT/DGROUP, data
directories the standard loaders accept but the Ghidra disassembler could not map, image base
0x400000, and a
DLL at 0x10000000. Tested on a synthetic PE the test writes (headers + two sections).

## modlayer (`src/modlayer.rs`) — the mod layer

```rust
pub const LOADER_DLL: &str = "injector.dll";       // beside the game; imported for LOADER_EXPORT
pub const SECTION_NAME: &str = ".lncm";            // the section add_loader adds, after .lnch and .lnci
pub const STACK_RESERVE: u32 = 0x10_0000;
/// The import and the stack reserve, on a program that has every other change. Uses
/// pe::Pe::add_import_in (add_import with the section's name given) and pe::Pe::set_stack_reserve.
pub fn add_loader(bytes: &mut Vec<u8>) -> Result<()>;
/// mods\revival.txt: loader version, edition id, SHA-256 of the program as built, one line per mod.
pub fn record_text(edition: &str, game_sha256: &str, mods: &[InstalledMod]) -> Result<String>;
/// The layer's files in game\ (the loader, settings.toml, mods.log, the record, each recorded mod).
pub fn game_outputs(record: Option<&str>) -> Vec<String>;
/// One value changed in settings.toml's text, every other byte kept.
pub fn set_setting(text: &str, section: &str, key: &str, value: &str) -> Result<String>;
/// A mod's description (embedded beside its DLL): name, about, and for the Mods tab of Settings
/// title, group (one of GROUPS but "Other"), note and editions, each optional; its settings.
pub struct Description { pub name: String, pub about: String, pub title: Option<String>, pub group: Option<String>,
    pub note: Option<String>, pub editions: Option<Vec<String>>, pub settings: Vec<SettingDescription> }
pub const GROUPS: [&str; 5] = ["Balance", "Tweaks", "Quality of life", "Time savers", "Other"];
pub const ENABLED_BY_DEFAULT: bool = true;          // the loader's default for a mod settings.toml does not mention
/// The Mods tab without a window: the mods in name order, the values in settings.toml (saved) and
/// on screen (now), and whether the file has a mistake in it (broken).
pub struct ModsTab { pub edition: String, pub mods: Vec<Description>, pub saved: Vec<ModValues>, pub now: Vec<ModValues>, pub broken: bool }
impl ModsTab {
    pub fn load(mods: Vec<Description>, edition: &str, file: Option<&[u8]>) -> ModsTab;
    pub fn groups(&self) -> Vec<(String, usize, usize)>;        // "All mods" when two or more groups, then each group: (name, on, all)
    pub fn edits(&self) -> Vec<(String, String, String)>;      // what Save writes: changed values only, none for a mod not for the game
    pub fn apply(&self, text: &str) -> Result<String>;          // the file after Save, through set_setting
    pub fn status(&self) -> String;                             // "N mods. M on." and " K changed since the last Save."
    pub fn recommend(&mut self);                                // Use recommended settings
    pub fn fresh_file(&self) -> Result<String>;                 // Use recommended settings, for a broken file
}
/// A fixture build's made-up descriptions (CYBERSTORM_MODS_FIXTURE); empty in every other build.
pub const FIXTURE: &[&str];
```
The loader is not in public releases yet: `install::modlayer_bytes()` returns it only in a build made
with `resources/injector.dll` present (`cfg(modlayer_embedded)`); every other build installs no
mod layer, and step 8 then takes a leftover loader and record away. The record is written after
the program, from the program's final bytes. Uninstall deletes exactly `game_outputs`.

**The Mods tab of Settings** (`src/ui/settings_screen.rs`, `src/ui/mods_pane.rs`) is shown only
in a build that carries a mod. Values are read as the loader reads them: a mod is on unless its
section says `enabled = false`, and a setting that is missing or holds no choice of it has its
default. Save writes only the values that differ from the file, never anything for a mod that has
no addresses for the player's edition, and nothing at all to a `settings.toml` that is not TOML or
not UTF-8; that file is replaced only by the Mods page's own "Use recommended settings" (shown
in the pane's place, the shared button of that name hidden on the page meanwhile), after the
player says OK. A mod's settings are greyed while it is off. The group list is owner-drawn so
its counts line up on the right edge (a list box's own tab stops are left stops only). The pane
scrolls in whole mods: its top is always a mod's first line, never a line cut in half.

**A fixture build**, for looking at the tab: `CYBERSTORM_MODS_FIXTURE=tests/fixtures/mods-tab`
at build time lists those made-up descriptions on the Mods tab (they have no DLL and are never
installed), and the Settings title then says TEST BUILD. `tools/release.sh` refuses to run while
the variable is set. `tools/review-shots.sh` reviews the tab in such a build, and
`tools/settings-test.sh` with `SETTINGS_GOG` proves a real mod switched off and on through it.

## patch (`src/patch.rs`) — the patch tables

```rust
#[derive(serde::Deserialize)] pub struct Patch { pub id: String, pub va: u32, pub original: String, pub new: String, pub effect: String, #[serde(default)] pub optional: bool }
#[derive(serde::Deserialize)] pub struct Table { pub patch: Vec<Patch> }
pub fn load(toml_text: &str) -> Result<Table>;
/// Apply the selected patches to `bytes` (a PE image): for each, map va, compare the original
/// bytes exactly (error names the id and the bytes found), then write. Returns the ids applied.
pub fn apply(pe: &Pe, bytes: &mut [u8], table: &Table, select: &dyn Fn(&Patch) -> bool) -> Result<Vec<String>>;
pub fn hex_bytes(s: &str) -> Result<Vec<u8>>;   // "74 4b" -> [0x74, 0x4b]
```
The tables ship inside the binary with `include_str!` from `patches/`.

## cave (`src/cave.rs`) — the picture-fit code cave (P4)

A code cave is a block of our own machine code added to the program, which a patched site in the
game's code calls. This module builds the machine code for caves A, B, E1, E2 and H
(hand-assembled x86-32 bytes, each instruction commented with its mnemonic) and the read-only table at offset 0x100 (magic `CSF1`, the smoothed flag, the game-variable addresses the
helper DLL uses), appends it as section `.lnch` (0x140 bytes, read + execute, never written at
run time) through `Pe::append_section`, adds `CSFIT.DLL` and its six functions to the imports
through `Pe::add_import` (section `.lnci`), and redirects nine sites after checking every
original byte first: site A (`CALL caveA; JMP 004726a9` + NOPs over 43 bytes at 0047267e),
`CALL cave` + NOP sites B 004728ef (8), E1 00471b61 (10), E2 00471b72 (10), H1 00470bad (7), H2
00470c0f (7), and `CALL [slot]` sites C 0047afde (6, `fit_blit`), V1 0046f85a and V2 0046f67a
(7 each, `fit_movie`) (1.00 addresses; each edition's table names its own). Relocation entries
inside all nine are neutralised (relocation entries tell Windows which bytes to adjust if the
program loads at another address). The fixed patches P6, P7, P8 (the mouse mapping) and Y1 to Y5
and Y7 (a player's Cybrid: battle set-up, the upgrade screen and its repaint, the list pictures,
the Shields panel and an empty Overview) live in the table and are applied before the cave.

Playing as the Cybrids adds a Cybrid part after the picture-fit part, which keeps its offsets (caves from 0, the CSF1 table at 0x100, 0x140 bytes): cave K (the
defeat record) at 0x140, always, called from site Y6 (the kill site's last 12 bytes, `call caveK;
jmp` past the `add esp,8`); and, only with `cybrids_for_sale`, cave A (the shop's availability
test) at 0x180, called from the shop builder's two test calls, and the combined design table at
0x200 (23 player records, the enemy table's Cybrid records with header bytes zeroed, a zero
record; built from the player's own exe and refused on a wrong count), named by the ten
player-table references. Each edition's `[cybrid]` table map lists the addresses and sites
(`EngineMap::cybrid`). Group L follows everything else, always: cave L (the parts lock), at
0x180 with the shop off and at the first 4-byte boundary after the design table with it on
(`cave_l_off`), called from site L (`mov [ebx+0x3e3],eax` near the start of the routine that opens
Available Components on the Herc upgrade screen; 1.00 `0041b1c4`, 1.10/GOG `0041bcb8`), in its
locked form (39 bytes: a player's Cybrid opens no parts list) or, with `cybrid_refit` and
`cybrids_for_sale`, its refit form (54 bytes: only the row whose slot is 6, the battery, opens
nothing). Nothing before cave L moves, and the section never passes `SECTION_MAX` (0x1000), so the
import section and its slots stay put.

```rust
pub fn apply(bytes: &mut Vec<u8>, smooth: bool, cybrids_for_sale: bool, cybrid_refit: bool, map: &EngineMap) -> Result<()>;
pub fn assemble(smooth: bool, cave_va: u32, e: &Engine, s: &Slots) -> (Vec<u8>, Layout); // pure, the 0x140-byte picture-fit part
pub fn assemble_cybrid(cave_va: u32, c: &Cybrid, design_table: Option<&[u8]>) -> Vec<u8>; // pure, from 0x140
pub fn design_table(player: &[u8], enemy: &[u8], cybrid_records: usize) -> Result<Vec<u8>>; // S1, the combined design table
pub fn cave_l_off(design_len: Option<usize>) -> usize; // where cave L sits
pub fn assemble_cave_l(va: u32, c: &Cybrid, refit: bool) -> Vec<u8>; // pure, group L
pub fn table_bytes(smooth: bool, e: &Engine) -> [u8; 0x40];
impl EngineMap { pub fn ranges(&self) -> Vec<(u32, u32)>; } // the nine picture-fit ranges
impl Cybrid { pub fn ranges(&self, shop: bool) -> Vec<(u32, u32)>; } // Y6, plus S2/S3 with the shop
```

`Pe::add_import(bytes, dll, names) -> Result<Vec<u32>>` (`src/pe.rs`) returns each new import
address slot; `Pe::import_slots` and `Pe::section_rva_after` give the same addresses before the
sections exist.

## editions (`src/editions.rs`)

Loads `patches/editions.toml` (`include_str!`), identifies an edition from the SHA-256 of
`CSTORM.exe` and `CWARSDLL.DLL`, exposes the expected patched archive sizes.

## cstorm_set (`src/cstorm_set.rs`) — the game's 211-byte settings record

Layout from `docs/investigation/leg2-engine.md` Q4. `pub const LEN: usize = 0xD3`.
`pub struct CstormSet([u8; LEN])` with `default_for(cpu_class: u8, from_cd: bool)` reproducing
00470d92's defaults, typed getters/setters for play_intro (0x00), music_volume (0x14),
extra_terrain (0x18), menu_bar (0x1c), hint_on_menu (0x20), fill_screen (0x24),
custom_cursors (0x28), stay_on_top (0x2c), and `to_bytes`/`from_bytes` (length-checked).

## cdrom (`src/cdrom.rs`, device calls Windows only)

`find_discs() -> Vec<Disc { letter, label }>` (DRIVE_CDROM drives with a loaded volume whose
label is `CYBERSTORM1` or whose root holds `CSTORM\CSTORM.exe`), `toc(letter) -> Vec<Track {
number, is_data, start_lba }>` (the disc's track list) through IOCTL_CDROM_READ_TOC (an IOCTL is
a direct request to the drive's driver; 0x24000; MSF, a minutes-seconds-frames position, to LBA,
a sector number, as (m*60+s)*75+f-150), `read_audio(letter, start_lba, sectors, progress) -> Vec<u8>` through
IOCTL_CDROM_RAW_READ (0x2403E, RAW_READ_INFO { disk_offset = lba*2048, sector_count, track_mode
= 2 CDDA }) in 20-sector chunks, retrying a failed chunk up to 50 times with a 50 ms sleep.
I first proved the same reads on Windows on 2026-11-17 in PowerShell (three tracks, zero retries).
The pure half (`parse_toc`, `msf_to_lba`, `track_lengths`, `wav_bytes`) builds on every target,
so the host `cargo test` runs its unit tests; the device calls are Windows-only.

## vorbis (`src/vorbis.rs`, Windows) and `src/wav2ogg.c`

`encode(pcm: &[i16], channels: u16, rate: u32, quality: f32) -> Vec<u8>` calling the C shim
`wav2ogg_encode` (vorbis_info_init, vorbis_encode_init_vbr, comment, headers, analysis loop
in 1024-frame blocks, ogg_stream pages to a write callback). The shim is about 150 lines of C.

## install (`src/install.rs`, Windows)

The install steps (`step_source` to `step_record`), each a function returning `Result<StepReport { name, hashes_before,
hashes_after, notes }>`, orchestrated by `run(plan: &Plan, progress: &mut dyn FnMut(Progress))`.
The whole game folder is rebuilt from `pristine\` whenever settings change (`rebuild_game`).
`rebuild_game` ends by stamping `launcher_version` in `install.toml` with the running version
when the record names this install; `recorded_version()` reads it back, and Welcome rebuilds the
game folder before Play when it differs.

## fetch (`src/fetch.rs`) — downloads

`download_spec(transport, &Spec, dir, cancel, progress, deadline) -> Result<PathBuf, Failure>`.
A `Spec` names the start address, the allowed hosts (`Hosts::ArchiveOrg` for Sierra's update,
`Hosts::GitHub` = `github.com` and `*.githubusercontent.com` for Revival's own), the file name,
the exact size or a cap, and the SHA-256 when known. HTTPS only, redirects followed by this code
and only to allowed hosts (at most 5), a `200` with an acceptable `Content-Length` before any
body is read, the body hashed while written to `<name>.part` and renamed only when size and
fingerprint match. `download_with` is `download_spec(Spec::sierra())`.

## update_check (`src/update_check.rs`) — Revival's own updates

`Choice` is `%LOCALAPPDATA%\CyberStormRevival\update.toml` (`check`, off by default;
`last_check_unix`; `latest_seen`; `last_result`); `due(now)` is true only when `check` is on and
a day has passed. `latest_version(transport)` sends one GET to `LATEST_URL` and reads the tag from
the redirect (`read_latest`: only `.../releases/tag/v<x>.<y>.<z>` of our own repository on
github.com counts). `fetch_new_exe(source, ...)` gets `CyberStormRevival.new.exe` beside the
running program, checked against the release's `SHA256SUMS`; `swap_files` renames the running
file to `CyberStormRevival.old.exe` and the new one into its place (undoing the first rename if
the second fails); `restart` starts it with `--updated-from <old>`. The test hook
`--update-from <folder>` offers the release in a folder holding `CyberStormRevival.exe`,
`SHA256SUMS` and `VERSION`, through every one of the same checks; it exists for
`tools/self-update-test.sh` and nothing else.

## settings (`src/settings.rs`), logging (`src/logging.rs`), report (`src/report.rs`), ui (`src/ui/`)

`Settings` (`launcher.toml`) also carries the two Cybrid choices, `cybrids_for_sale` (group S in the rebuilt exe) and `cybrid_refit`, both `false`
by default, both left `false` by `Settings::recommended()`, and `normalise()` (run by `load`)
forces `cybrid_refit` off while `cybrids_for_sale` is off. `Plan` and `GameOptions` carry them
through to `install::step_exe` (`GameOptions::cybrids_for_sale`, `GameOptions::cybrid_refit`,
the latter honoured only with the first). The Settings dialog shows them in its "Cybrids" group
(`IDC_SET_CYBRIDS`, `IDC_SET_CYBRID_REFIT`; the second enabled only while the first is ticked and
cleared when it is unticked); Save writes both and rebuilds the game, and Use recommended settings
clears both. `ui` owns `resources/dialogs.rc` (templates IDD_WELCOME,
IDD_INSTALL, IDD_SETTINGS, IDD_PLAY, IDD_REPORT, IDD_REMOVE, IDD_CREDITS, IDD_MODS_PANE), `resources/app.rc` (includes dialogs.rc, the
icon and the manifest), `resources/app.manifest` (asInvoker, PerMonitorV2, longPathAware,
common-controls v6). Control ids in `src/ui/ids.rs`, shared with the `.rc` through the hand-written
header `resources/ids.h`; the tests in `ids.rs` parse both files and `dialogs.rc` and fail when
they drift (they run in the host `cargo test` through the `ui_ids` test module in `lib.rs`).

`report::contents` carries the mod layer only when the game folder has
one (`game\injector.dll` or `game\mods\revival.txt` exists): `game/mods.log`,
`game/settings.toml` and `game/mods/revival.txt` in the zip, through the same redaction as every
other text file, a missing one named in `missing.txt`; and in `game-hashes.sha256` the loader and
every `mods\*.dll`, plus `(missing)` for a mod the record names that is not there. Without a mod
layer the report carries nothing about it and lists nothing of it as missing.
