# CyberStorm engine, screen size, palette and settings

I worked this on 2026-11-17 on a Linux host, from my Ghidra 12.2 project (Ghidra is a tool that turns a program's machine code back into readable form; `-noanalysis -readOnly`) and from the bytes of the pristine disc copy's `CSTORM.exe` and `CWARSDLL.DLL`. The Ghidra scripts that produced my dumps are in `tools/ghidra/`. Eight-digit hex numbers such as 00472651 are addresses in the program.

How sure each claim is: **[R]** I read it in the decompiled code, the disassembly or the bytes at the address given. **[D]** I deduced it from code I read. **[K]** it comes from my general knowledge of Windows; I did not check it against a source.

## Objectives

Once you have read this you should know:
- how the game sizes the battle map and the window, and what limits that,
- why the width has to be a multiple of 4,
- every place that needs a 256-colour display, and what happens when it doesn't get one,
- what CSTORM.SET holds and what the ten startup flags mean,
- the smallest set of byte patches for Windows 10/11, and what a test on the real game should measure.

## Corrections to earlier assumptions

- **The client-size globals 0050c1d8/0050c1dc are the size of the game's back buffer (the off-screen picture it draws into), not the window's.** They start at 640x480. Start-up code at 00475660 calls the set-up routine 00475b20, which copies a 14-dword (4-byte value) template from the data section DGROUP at 0049e11c into the surface record 0050c1b4+0x1c: row table 0050aef4, pitch 0x280, width 0x280 (0049e124), height 0x1e0 (0049e128), 0x100 colours, 8 bpp, stride 0x280 (0049e138), size 0x4b000 [R].
- **Only one function changes them at run time: 00472651** [R, raw scan of every 0050c1d8/0050c1dc operand].
- **The window's real client size (its inside, without frame and caption) lives in 0050ae7c/0050ae80.** The WM_SIZE handler 00474294 (WM_SIZE is the message Windows sends when a window is resized) writes it there [R].
- **00475a50 is not a fade.** It cycles six palette entries, 10 to 15, with AnimatePalette (a call that changes palette colours in place) [R]. Full-palette changes, which fades would most likely use, go through 00475830 and then the set-palette routine 0047aff0, and that path does update the DIB colour table (the colour list stored with the in-memory picture) [R]. Whether fades actually use it is an open question below.

## Q1. How big the battle map is

**The sequence:**
1. **winmain (00474910)** reads SM_CXSCREEN/SM_CYSCREEN into 0050ae84/88 [R]. In fill-screen mode (0050aec8≠0) the window is the screen size plus 2×SM_CXBORDER/SM_CYBORDER (metrics 5 and 6, not SM_CXFRAME). It is placed at (−border, −border) with style 0x018a0000 (WS_MAXIMIZE|WS_BORDER|WS_SYSMENU|WS_MINIMIZEBOX) when 0050aed4=0. Otherwise the style is WS_OVERLAPPEDWINDOW and the window is sized from 0050c1d8/dc plus SM_CXFRAME/SM_CYFRAME, SM_CYCAPTION and SM_CYMENU, with x rounded down to a multiple of 4 [R].
2. **WM_SIZE (00474294)** stores the client width and height in 0050ae7c/80, then calls 00472740 [R].
3. **The battle screen (00448950) calls 00472651 with width and height both −1**, meaning "use the window's size". Briefing, menu and other screens (00448d60, 0044455d, 004431f4) call it with 640 and 480 [R]. Those screens draw their 640x480 art centred in the bigger buffer: the x offset is half of the buffer width less 640 (00446bb0) [R].
4. **00472651** [R] does this only when the extra screen space option is on (0050aee4 ≠ 0):
   - Given −1 for both sizes, it takes the window's client size (0050ae7c/80) and sets the full-client flag 0050ae90. When the hint line sits under the map (0050aee0 ≠ 0), it asks 00470a52 for the hint line's height, keeps it in 0050ae8c and takes it off the height.
   - It holds the height between 480 and 1200. The width has no limit.
   - When the size differs from the buffer's (0050c1d8/dc), it stores the new size and builds a new DIB (device-independent bitmap, the in-memory picture; 00475bc0, then 004756d0 on the surface record 0050c1b4).
   - It then calls 00472740 with the draw mode 0050ae94.

   When 0050aee4=0 nothing changes and the buffer stays 640x480.
5. **00472740** picks where the buffer goes in the window. With 0050ae94=0 it is drawn 1:1, centred, with an x offset of half the client width less the drawn width, rounded down to a multiple of 4. Mode 1 is stretch keeping 4:3 and mode 2 is stretch to the whole client [R]. **0050ae94 is never written** (only read, at 004726fb and 004742d2) [R], so the game always draws 1:1 [D].
6. **The battle layout is set in 004492a0** [R]. H' is the buffer height, less 20 when SM_CYSCREEN < 500.
   - Left column: x 0..0x93 (148 px). Its top block is 0..0x8c (141 px); the strip below runs to H'−1.
   - Bottom panel: y from H'−0x56 to H'−1 (86 px), x from 0x94 to W−1.
   - **Terrain: x=0x94, y=0, width W−148, height H'−86**, passed to 00429800 (terrain view at 004cc870 +0x28..+0x34).
   - So at 640x480 the terrain is 492x394. A 1920-wide buffer gives 1772 wide [D].
7. **The terrain drawer (00429850)** works out how many tiles to draw from the view width: n is the width divided by the cell size, rounded up, plus one, and the range is n/2 + n/8 + 2, clamped to between 5 and 2×map size. **If range > 0x28 (40) it clears bit 0 of the view flags and zeroes entry 0x1e of the record it was given**, a distance-scaled term [R]. I have not identified what that bit controls; a test on the running game should compare a wide view against a narrow one. The same function aligns the x origin to 4 when the zoom bits &3 are 0 [R].

**Hard limits found:**
- **Height: 480 to 1200** (00472651). The 1200 comes from the row-offset table at 0050aef4: 1200 dwords (cleared with 0x12c0 bytes in 004756d0), ending exactly at the surface record 0050c1b4 [R]. It cannot be raised without moving the table [D].
- **Width: no clamp anywhere in the sizing path** [R]. I did not exhaustively check every renderer buffer: a constant scan for 0x400/0x500/0x780/0x800 in the terrain code found no width cap [R, partial].
- **Cosmetic 2000-pixel limit:** a Rectangle call (a fill) in 00470b15, 00470bd4 and 0046f687 clears only up to x and y 2000, so a client wider than 2000 px may leave stale pixels past x=2000 around the hint line and the movies [R/D].
- **Minimum client size 640x480:** WM_GETMINMAXINFO (the message where a window sets its size limits) at 00473feb [R].

**Where "Use extra screen real-estate" takes effect:** CSTORM.SET+0x18 (0050acb4) → 0050aed8 → 0050aee4 in 00474844, which gates 00472651 [R]. It is read only at start-up. After the preferences dialog, 004724ad compares SET+0x18..+0x2f and, if changed, shows message string 200, which is non-fatal [R]; I read this as: it takes effect at the next start [D]. On a screen shorter than 550 px, the small-screen table forces it on [R].

## Q2. The multiple-of-4 width rule

- **The cause:** 004756d0 sets the row stride (bytes from one row to the next) to the width (00475754) and fills the row table bottom-up: row h−1−i starts at i × stride [R]. 0047ae00 makes a bottom-up 8-bit DIB [R], whose rows are padded to 4 bytes [K]. So **rows line up only when width % 4 == 0**; otherwise each row drifts by (4 − w%4) bytes and the picture skews [D].
- **When it bites:** only in battle with the extra screen space option on, where width = client width (0050ae7c). The x roundings in winmain and 00472740 only centre the picture; they do not fix the stride [R].
- **Would rounding SM_CXSCREEN down be enough? No.** The width comes from WM_SIZE, not from SM_CXSCREEN [R]. The fix belongs in 00472651 (patch P2). On 1920, 2560 and 3840 wide screens nothing is needed; 1366 needs it [D].

## Q3. Every place that needs a 256-colour display

**CSTORM.exe** (GetDeviceCaps is not imported; no BITSPIXEL, RC_PALETTE or NUMCOLORS checks) [R]:

| Call site | What it does | On a 32-bit desktop |
|---|---|---|
| 0047aefe GetSystemPaletteEntries for all 256 entries, in the surface-create routine 0047ae00 | When it returns non-zero, it builds the BITMAPINFO from those entries and calls WinGCreateBitmap; otherwise it logs an error and returns no surface [R] | Returns 0 [K] → no surface → winmain shows "Unable to run" (00474cbe) [R] |
| 0047b0e9 / 0047b0ff GetSystemPaletteEntries for entries 0 to 9 and 246 to 255, in the set-palette routine 0047aff0 | Return values ignored. Reads the 20 system colours into the surface's own table, which already holds the game colours (copied in at 0047b0d5) [R] | Returns 0 and probably leaves the buffer alone [K], so the game colours survive [D] |
| The set-palette routine 0047aff0, then 0050cdd4 (SetDIBColorTable stand-in 0047a950) | **Updates the DIB colour table**, then CreatePalette, SelectPalette and RealizePalette [R] | The colour-table update works on any display [D] |
| 00475a50 colour cycling | SelectPalette, AnimatePalette on entries 10 to 15, RealizePalette; **no DIB colour table update** [R]. Only caller: 0044e630 [R] | Changes only the logical palette, so the cycling freezes [D]. Fixable with patch P3 |
| 0047408b WM_QUERYNEWPALETTE / WM_PALETTECHANGED | 00475810 → the set-palette routine re-selects; RealizePalette; InvalidateRect if anything changed [R] | Harmless [D] |
| 0047acc0 / 0047ad40 | SelectPalette into and out of the DC at teardown and DC rebinding [R] | Harmless [D] |
| 0046f861, the MCI command giving the movie a palette | Hands MCI the handle in 004f4260, **which is never written**, so 0; an error only raises a message box [R] | Non-fatal [R] |

- **Could cycling go through SetDIBColorTable? Yes, without new code.** The set-palette routine already converts the entries and calls SetDIBColorTable, so calling it from 00475a50 with the surface (0050c270), the palette 00475a50 was given, first entry 10 and count 6 does it (patch P3). The six entries sit 0x28 to 0x3f bytes into that palette, four bytes per entry [R/D].
- **Whether fades use 00475830:** it has callers in 18 functions (00405708, 00427f58, 004281d7, 0044e280, 0046f687, …) [R]. I did not confirm which one is the fade loop.

**CWARSDLL.DLL** (built on MFC, Microsoft's C++ windowing library; drawing in dialogs only) [R]:
- **10003280** builds a 256-entry logical palette from GetSystemPaletteEntries. On a non-palette display the LOGPALETTE stays uninitialised heap memory [D], so dialog colour swatches may be wrong. Cosmetic.
- **10007510 and 10009710** SelectPalette and RealizePalette for RoundRect and colour drawing.
- **GetDeviceCaps** is called for LOGPIXELSX/Y (0x58/0x5a) at 1001cf2b and 1002633c, for HORZRES/VERTRES (8/10) at 10026422 (MFC print preview), and for index 0xc (BITSPIXEL) at 10009710 line ~227, whose branch I did not trace.
- None of these blocks the dialog.

## Q4. The ten flags and CSTORM.SET

**Order in 00474844** [R]:
1. Load SET.
2. Copy 10 dwords from 0049e094 (when SET+0x24≠0) or 0049e0bc into 0050aec4.
3. aee0 = (SET+0x20 == 0); aed8 = SET+0x18; aedc = 0.
4. If SM_CYSCREEN < 0x226 (550), copy table 0049e06c over the whole block.
5. aee4 = aed8; aecc = SET+0x2c; aee8 = SET+0x28; if aec8 == 0 then aee0 = 0.

Table contents [R bytes]:
- 0049e0bc (default): 0,0,0,1,1,0,0,0,0,1
- 0049e094 (fill): 0,1,0,1,0,0,0,1,0,1
- 0049e06c (small screen): 1,1,0,0,0,1,0,0,0,1

| Flag | Meaning (who reads it) |
|---|---|
| 0050aec4 | Shift picture up by SM_CYCAPTION/2 (00472740) — small screens only [R] |
| 0050aec8 | **Fill screen** (winmain sizing 00474a70; 0044a1f0 edge scroll) [R] |
| 0050aecc | Stay on top of the taskbar: on activate, SetWindowPos HWND_TOPMOST (00473f89) [R] |
| 0050aed0 | Force the menu bar on (004725a2, WM_ENTERMENULOOP path 004740b9) [R] |
| 0050aed4 | Captioned, movable window: style 0xcf0000 and SC_MOVE/SC_SIZE allowed (00474b84, 00473e15) [R] |
| 0050aed8 | Extra screen space (copied to aee4) [R] |
| 0050aedc | Always 0; no reader found [R] |
| 0050aee0 | Hint line under the map: subtracts its height (00472651); 0046fb46 picks hint mode [R] |
| 0050aee4 | Extra screen space gate (00472651) [R] |
| 0050aee8 | Cursor set: ≠0 loads MCursor6/7 instead of IDC_ARROW/IDC_WAIT (00470fa8) [R] |

**CSTORM.SET**: read by 00470ccc, which requires the file to be exactly 0xd3 bytes or it falls back to defaults; written by 00470d50 [R]. Dialog labels come from CWARSDLL dialog resources 154–159, tied to fields through the page load and save functions 10007df0/10007e20, 10008ab0/10008ae0, 100091b0, 10008630/10008670 and 10008220 and their DDX code [R].

| Offset | Default (00470d92) | Meaning |
|---|---|---|
| 0x00 | 1 | **Play intro** (checkbox 1138; gates the movies in 00404b90 and 0040595c) [R] |
| 0x04 | 100 (25*) | Slider, probably "Base ambient animation" 1080 [D] |
| 0x08 | 100 (100*) | Digital sound effects, 1085 [R] |
| 0x0c | 100 (50*) | Voice playback, 1089 [R] |
| 0x10 | 100 (0*) | Voice volume, 1097 [R] |
| 0x14 | 100 (0*) | **Background music**, 1093; when raised, 004724ad restarts CD audio [R] |
| 0x18 | 0, or 1 for a "Pro" or >100 CPU | **Use extra screen real-estate**, 1143 [R] |
| 0x1c | 1 | Display Windows menu bar, 1144; **no reader in the exe found** [R] |
| 0x20 | 0 | Hint text: 0 = below the game window, ≠0 = on the menu bar (radio 1081/1082) [R] |
| 0x24 | 1 | **Game fills entire screen**, 1145 [R] |
| 0x28 | 1 | Disable custom Windows cursors, 1201 → aee8 [R]; the code loads MCursor6/7 when it is set, which looks backwards, so test it [D] |
| 0x2c | 0 | Window stays on top of the taskbar, 1202 [R] |
| 0x30 | 1 | Terrain-page checkbox; read as edge scroll in 0044a1f0 [R]; the exact label in 1139–1142 is not tied [D] |
| 0x34/0x38/0x3c | 50/0/25, 75/25/50 or 100/50/75 by CPU class | Detail and speed sliders [D] |
| 0x40 | 4 | Terrain page |
| 0x44 | 1 (0 for class 4) | — |
| 0x48 | 1 | — |
| 0x4c, 0x50 | 10, 10 | — |
| 0x54 | 0 | — |
| 0x58, 0x5c, 0x60 | 1, 1, 1 | — |
| 0x64, 0x68 | 0, 0 | — |
| 0x6c..0x7b | 0 | 0x6c is passed to the dialog as the start page (10002050) [R] |
| 0x7c..0xbd | 0x42 bytes from 0046f3c4 | Not decoded |
| 0xbe..0xd2 | 0 | — |

- \* The starred values apply when `CYBDATA1.RBX` does not exist in the current directory (00478b00) [R]. I read this as "running from the CD" [D].
- **The CPU class** comes from SIERRA.INI [Config], read through 00470d92: "486" gives class 1, "Pro" gives 4, otherwise a number: under 67 gives 2, 67–100 gives 3, over 100 gives 4 [R].

**What CWARSDLL writes:**
- The game's preferences go out through the DLL's exported preferences function (10002310), which takes the window, the settings record and its size; 004724ad calls it on the SET record in memory [R].
- The only registry and INI writer is MFC's CWinApp::WriteProfileInt (1001fc69). It writes to HKCU\Software\<registry key>\<profile>\… (key built by 1002c2e6) or to WritePrivateProfileString. Its one caller writes the print-preview page count (1002e23c), and only when it is non-zero [R].
- So the DLL stores nothing the launcher needs [D].
- The name CStorm.ini in the exe (0047130c) is a file read out of the game archive and matched against encoded strings in OPTIONS.bin to turn on a cheats menu. It is not a settings file [R].

## Q5. Windows version checks

- **0047aaa0** calls GetVersion; WinG (an old Microsoft fast-drawing add-on) is used only if the major version is below 4 and the high bit is set (Win32s, the 32-bit add-on for Windows 3.1) [R].
- **0048385e:** the Watcom C runtime start-up (0047a344) stores the version bytes in 0049eeb3..b5. It gates nothing [R].
- **The DLL's four uses are all library start-up:**
  - 1000f7bb: C runtime version variables.
  - 1001e8f3: Win32s TLS work-around.
  - 1001cb6d: MFC afxData version and flags.
  - 1002c6c7: Win32s check.
- None of them blocks NT, 10 or 11 [R].

## Q6. Disk and memory checks

- **Disk:** 00478c70 calls GetDiskFreeSpaceA for the current drive and computes clusters×sectors×bytes in 32 bits; a weak overflow guard turns some overflows into 0x7fffffff [R]. Its one caller, 0046fb46, shows message string 0x139 through 004716c1, a non-fatal message box, when the result is under 30,000,000 bytes [R].
- **The risk on a big modern disk:** the product can wrap below 30 MB, giving a spurious warning only [D]. Whether Windows caps what this call reports is [K]; measure it.
- **The RBXIT free-disk entry:** I found no other free-disk check in the binary, so it presumably silences this warning [D].
- **Memory:** 00478ce0 calls GlobalMemoryStatus, but **I found no caller** (Ghidra's cross-references, plus a scan of every E8 call byte for 00478ce0 and for the 004834f8 thunk, a one-jump forwarder) [R]. No memory threshold is in effect [D].

## Q7. The movie (AVI/MCI) path, 0046f687

1. Clears the screen DC (Windows' drawing handle for the screen) up to 2000x2000, then opens MCI's AVI video device (MCI is Windows' old media-player interface) [R].
2. Looks for the movie's file in the AVI folder on each data path [R].
3. Opens it through MCI as a child window of the game's window (command text at 0048593e) [R].
4. Asks MCI for the movie's window handle and moves that child to (c1f4,c1f8), **640x480 fixed** — no scaling [R].
5. Gives the movie palette handle 0 (004f4260 is never written); an error is only a message box [R].
6. Takes mouse capture and greys the system-menu items for move, size, minimise and close (SC_MOVE, SC_SIZE, SC_MINIMIZE, SC_CLOSE) [R].
7. Plays with notify, loops until notify or a mouse button, then closes and restores all 256 palette entries through 00475830 [R].
8. While a movie plays, WM_SIZE re-centres the child through 0046f618 [R].

Which callers skip it: 00404b90 and 0040595c run it only when SET+0 (Play intro) ≠ 0 [R]. The call in 004029df (an end-sequence branch for state 0x47/0x48) does not check SET+0 [R]. I did not trace the second call in 00404b90, at 00404dde, to its gate.

## Q8. Smallest patch set (specified, not applied)

| # | VA (file offset) | Original | New | Effect and why |
|---|---|---|---|---|
| P1 | 0047af07 (0x7a307) | `74 4b` | `90 90` | Surface creation goes ahead when GetSystemPaletteEntries returns 0. The initial colour table comes from the unread buffer until the first call of the set-palette routine, which runs SetDIBColorTable [R/D]. This removes the whole 256-colour requirement at creation |
| P2 | 0047268a (0x71a8a) | `c7 05 90 ae 50 00 01 00 00 00` | `41 89 0d 90 ae 50 00 83 e6 fc` | The new bytes set the full-client flag 0050ae90 to 1 from ECX plus one, and round the width in ESI down to a multiple of 4 (ECX and ESI are processor registers). ECX is 0 here (00472668) and unused until it is reloaded [R]. In the full-client path the buffer width is rounded down to a multiple of 4; 00472740 centres it with black at the edges [R]. Fixes Q2 for any screen width |
| P3 | 00475ac2 (0x74ec2), 21 bytes | `8b 1d 70 c2 50 00 6a 00 8b 5b 10 53 8b 15 64 ae 50 00 52 83 c6` | `6a 06 6a 0a 56 a1 70 c2 50 00 50 e8 1e 55 00 00 83 c4 10 eb 36` | The new bytes call the set-palette routine 0047aff0 with the surface (0050c270), the palette, first entry 10 and count 6, take the four arguments back off the stack and jump to 00475b0d. The cycle then updates the DIB colour table (the caller cleans up the stack after that routine: 0047588f) [R]. Optional; it only matters if the frozen cycling is visible |

**No patch is needed for these:**
- Extra screen space, fill screen and no hint line are set through CSTORM.SET bytes 0x18=1, 0x24=1, 0x20=1. Let the game write a valid 0xd3-byte file first, then edit it.
- The OS version checks.
- The disk warning, which is non-fatal.

**Not patchable cheaply:** the 1200-row height cap. The largest 16:9 buffer is 2132x1200 [D]. On a 1440p or 2160p desktop the battle buffer is clamped to 1200 tall and drawn 1:1, centred, because 0050ae94 is always 0. So the useful targets are a 1920x1080 desktop, or a wrapper that presents a ≤2132x1200 virtual desktop and scales it.

**A trap for wrappers** (stand-in drawing DLLs): WM_DISPLAYCHANGE (the message Windows sends when the screen mode changes; 00473f2f) posts 0x812. Its handler (00473e55) resizes the window to 660x530 at (50,50) unless the new screen is exactly 640x480 [R]. A wrapper that changes the reported mode after start-up will knock the game out of fill-screen [D].

## Globals identified

| Address | Meaning | Written by | Read by |
|---|---|---|---|
| 0050ae84/88 | Screen W/H | 00474910; 00473f34/48 (WM_DISPLAYCHANGE); 00473e5e/6c | winmain, 0x812 handler, edge test 00474168/90, 004492a0/0044abbe (<500 rule) |
| 0050ae74/78 | Window x,y | 00474910; WM_MOVE 00474276/8a | popup menus 00471b23 |
| 0050ae7c/80 | Window size at creation, then client W/H | 00474910; WM_SIZE 004742c7/cd | 00472651, 00472740, 004728fc |
| 0050c1d8/dc | Back-buffer W/H (struct 0050c1b4 +0x24/+0x28) | ctor 00475b20 (template 0049e124/28); 00472651 | about 45 sites: layout, mouse clamp 00477af0 |
| 0050c1d0 | Row-offset table pointer → 0050aef4 (1200 dwords) | 00475b20 | blitters 004794a4, 0047b31d … |
| 0050c1ec | Row stride = width | 004756d0 | blitters [D] |
| 0050c1f4/f8, c1fc/c200, c204 | Draw offset, draw size, scaling flag | 00472740 | WM_MOUSE mapping 004741b3, 00471b23 |
| 0050ae94 | Draw mode 0/1/2 | never | 004726fb, 004742d2 |
| 0050ae8c / 0050ae90 | Hint-line height / full-client flag | 00472651 | 00472740 |
| 0050aec4..aee8 | Ten flags (Q4) | 00474844 | as listed |
| 0050ac9c..ad6e | CSTORM.SET record | 00470ccc / 00470d92, prefs dialog | many |
| 0050c270 | Pointer to the game's drawing surface | 004756d0 | present 004757a0/d0, callers of the set-palette routine, 00475a50 |
| 0050cdc4..cde0 | WinG or GDI stand-in pointers | 0047aaa0 | surface code |
| 004cc870 | Terrain view (rect at +0x28) | 00429800 from 004492a0 | 00429850 |
| 004f4260 | AVI palette handle | never | 0046f861 |

## Open questions for a test on the real game

1. With P1 on a 32-bit desktop: does the first frame have the right colours, and does the terrain colour cycling run with and without P3?
2. In fill-screen with the menu on, what client size does Windows 10/11 give the WS_MAXIMIZE|WS_BORDER window: the full screen, or the work area? Log WM_SIZE.
3. On a screen width not divisible by 4, for example 1366, without P2: confirm the skew; with P2: confirm it is clean.
4. A wide view over 40 tiles: what visibly changes when bit 0 of the view flags is cleared (00429850)?
5. A client wider than 2000 px: stale pixels in the hint-line area or around movies?
6. Does CSTORM.SET+0x1c (menu bar) do anything? I found no reader in the exe.
7. SET+0x28 cursors: which value gives the normal Windows cursor?
8. Does the free-disk warning (string 0x139) appear on a large empty drive?
9. Which callers of 00475830 make up the fade-in and fade-out, and do they look right on 32-bit?

I did not check: the content of SET 0x7c..0xbd; the full renderer for width-sized buffers; the gate on the AVI call at 00404dde.
