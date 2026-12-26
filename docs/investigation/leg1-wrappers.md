# Drawing-layer replacements for MissionForce: CyberStorm (Windows 10/11)

I researched this on 2026-11-17 on a Linux host. Tiers: **[R]** = I read it first-hand (page or source code opened), **[Q]** = quoted second-hand (a search-engine summary or a third party; I did not open the page), **[D]** = I deduced it.

A drawing layer (or wrapper) here is a stand-in DLL that sits between the game and Windows and redraws its picture for a modern screen.

## Objectives

When you have read this you should know:

- which replacement drawing layers can work at all for this game,
- which two are worth testing on the real game first,
- and what each would need from the launcher: a file it drops, an INI (settings file) it writes, any injection (forcing a DLL into the running game).

The test that matters: the largest 16:9 desktop the game can be made to see, with the most terrain visible and menus still readable.

**The key correction.** CSTORM.EXE's import table (the list of DLLs it loads at start) shows **no ddraw.dll** (DirectDraw, the old DirectX drawing library). The game draws with GDI (Windows' built-in drawing calls) and WinG (an old Microsoft fast-drawing add-on), loading WING32.DLL at run time. So a plain "drop in ddraw.dll" wrapper is **never loaded** by this game unless something else pulls it in. Everything below rests on that.

## (a) Comparison table

| Candidate | 1. Licence, source, last release | 2. 8-bit palette without "reduced colour" | 3. Virtual desktop size | 4. Scaling | 5. Silent INI | 6. GDI / WinG interception | 7. Same-era Dynamix use | 8. Win11 24H2/25H2 |
|---|---|---|---|---|---|---|---|---|
| **DxWnd** | GPL v3 [Q], source on SF; v2.06.16, 2026-10-16 [R]; active | Yes, by GDI emulation [R: RBXIT] | Yes: Video > "Initial resolution" and "Max resolution" [Q] | Window, stretched; several filters [Q] | Yes: dxwnd.ini plus `dxwnd.exe /R:n` [Q] | **Yes**: hooks WinG32 (remapped to GDI) [R: source] and GDI | **CyberStorm 1 proven** (RBXIT, v2.03.82) [R]; CS2 and ES2 threads [R/Q] | EmulateHeap broken since 23H2 [Q]; CS2 crash on gho's Win11 laptop [R] |
| **DDrawCompat** | 0BSD [R]; v0.7.2, 2026-10-14 [R]; active | For DirectDraw, yes. For GDI, emulates colour depth (`DesktopColorDepth=8`, `GdiInterops=colors`) [R] | Yes: `DesktopResolution=WxH`, `SupportedResolutions` [R] | `DisplayFilter=integer`, `DisplayAspectRatio`, borderless/exclusive [R] | Yes: `DDrawCompat-CSTORM.ini` [R] | Partial. Hooks GDI palette calls [R: source], but **only after it is loaded** as ddraw.dll or dciman32.dll [R: source] | None found | Older builds broken by 24H2; "win11-24h2" rebuilds and v0.7.x fixed it [Q] |
| **cnc-ddraw** | MIT [R]; v7.1.0.0, 2024-12-28; master pushed 2026-08-30 [R] | DirectDraw only; `fake_mode=WxHx8` fakes 8-bit device caps to GDI [R: source] | Partial: `fake_mode` changes HORZRES/VERTRES reported to the desktop DC [R: source] | `maintas`, `boxing` (integer), `fullscreen`+`windowed` = borderless [R] | Yes: ddraw.ini with `[exename]` sections [R] | Some GDI hooks (BitBlt, StretchDIBits, GetDeviceCaps, RealizePalette) [R]; **no WinG** [R: file list] | None found | None found |
| **dgVoodoo2** | Closed freeware; 2.87.6, 2026-10-26 [R] | DirectDraw; `DesktopBitDepth=8` [R] | Resolution override for DX apps [R] | Centred, scaled, aspect-kept [R] | Yes: dgVoodoo.conf [R] | GDI hook "x86-DX only" (`SystemHookFlags`) [R] | None found | None found |
| **Wine-derived wing32.dll** (Wine/ReactOS, bcc2528/WinG32) | Wine: LGPL 2.1+ [R]; bcc2528: no licence file [R], release 2026-08-31 [R] | No: plain pass-through to GDI [R] | No | No | n/a | Replaces WinG only [R] | bcc2528 lists 4 non-Dynamix games on Win10 [R] | None found |

pal-ddraw (github.com/ayuanx/pal-ddraw) is a ddraw-only 8-bit palette emulator [Q], so it is out like the other ddraw-only wrappers.

## (b) Facts with sources

### About the game and the RBXIT patch

- CSTORM.EXE imports no ddraw.dll. It uses GDI32 palette and DIB calls and loads WING32.DLL by name. [R, from the parsed executable]
- With RBXIT (the community fix patch), the author's own Windows 10 setup has nothing ticked on the compatibility tab. The patch installs `CyberStorm1AppCompatibilityDB.sdb` (a Windows compatibility database) for 256-colour mode. Without it the game fails with "GFXCDSSurface::create: Failed to create a surface." [R] https://github.com/juanitogan/rbxit/wiki/CyberStorm-1
- The current RBXIT wiki names no ddraw wrapper. The author writes: "If I could find a drop-in GDI-to-DirectX wrapper that works like DxWnd or Win10, I might include it." [R] same page
- On Windows 10, the game's AVIs play in 24-bit colour. On Windows 7, only DxWnd fixed them. [R] same page

### DxWnd

- The minimal DxWnd settings RBXIT used for CyberStorm 1, changed from the defaults [R] https://github.com/juanitogan/rbxit/wiki/CyberStorm-1-(shim-patch-archive):
  - Main: "Run in Window" off.
  - Hook: "Inject suspended process".
  - Input: "Correct mouse position" off.
  - Libs > GDI: "Remap Client Rect" off, and "Syncronize GDI to ddraw palette" on.
  - Compat: "Limit available resources" and "Handle Exceptions" on.
- The RBXIT author on why the hook was needed: "we're using this to wrap GDI with DirectX to avoid having to set CSTORM.EXE to run in 8-bit color mode". [R] same page
  - On Windows 10, you "must hook CSTORM.EXE".
  - On Windows 10 as a standard user, dialogs "pop up in a bad way that can't be read", and only Esc gets you out.
  - Tested on DxWnd v2.03.82, about 2017. The current version is 2.06.16.
- In windowed mode, the window width must be a multiple of 4, and mouse autoscroll breaks. [R] same page
- DxWnd's WinG hook is Wine-derived (LGPL) [R] https://github.com/DxWnd/DxWnd.reloaded/blob/master/dll/wing32.cpp
  - It is active whenever a GDI emulation mode is set.
  - `WinGSetDIBColorTable` forces a repaint of the main window and then calls `SetDIBColorTable`.
  - `WinGStretchBlt` and `WinGBitBlt` go through DxWnd's scaled GDI blits.
- DxWnd also ships a `proxy/wing32.cpp` "Tiny WinG32 Proxy DLL". [Q] https://github.com/DxWnd/DxWnd.reloaded/blob/master/proxy/wing32.cpp
- The developer, gho, describes his WinG idea: "place a fake and void WinG32.dll in the game folder and redirect all calls to GDI through DxWnd". He also says "DxWnd can manage Win32 games only". [R] https://sourceforge.net/p/dxwnd/discussion/general/thread/2227213f/ (2016-12-20)
- GDI handling has four modes: none, scaled, emulated DC and shared DC. There are also palette flags: "Syncronize GDI and DDRAW palette", "Palette update don't blit", "Safe palette usage". [Q] release notes and forum, via search
- "Initial resolution" is "the initial virtual desktop resolution, that is what the game should BELIEVE". "Max resolution" caps it. Both need an early hook ("Inject suspended process" or debugger mode). [Q] forum threads 18b912fd68 and 4ea8556dcd, via search
- The licence is GPL v3, per gho's own words in a GitHub issue. [Q] https://github.com/RibShark/SafeDiscShim/issues/9
- The latest build is v2_06_16, updated 2026-10-16. The SourceForge page states no licence. [R] https://sourceforge.net/projects/dxwnd/
- In the CyberStorm 2 thread (2023-05-18), gho found:
  - The AVI path must contain no spaces.
  - The game is stable on Windows 10, but on his Windows 11 laptop it "crashes silently after one or two seconds in the mission".
  - No flag settings were given in the thread.
  - [R] https://sourceforge.net/p/dxwnd/discussion/general/thread/c8ec318af8/
- In 2017, gho said both CyberStorms "will require a separated (and long) new thread". He also confirmed a fake-fullscreen mouse bug that stops you reaching screen edges, "the savegame button is there!". [Q] thread d149fdba, via search
- DxWnd's EmulateHeap shim has been broken since Windows 11 23H2. [Q] thread 911dc12203, via search

### DDrawCompat

- Licence 0BSD. v0.7.2 released 2026-10-14. Hooks DirectX 1–7 and "Partially supports GDI as well". Pull requests are not accepted. [R] https://github.com/narzoul/DDrawCompat, [R] GitHub API
- Configuration settings [R] https://github.com/narzoul/DDrawCompat/wiki/Configuration:
  - `DesktopResolution` (desktop | initial | WxH): with `DisplayResolution` not `app`, the size is emulated.
  - `DesktopColorDepth` (initial | 8 | 16 | 32): the emulated depth in windowed mode.
  - `GdiInterops` (all | colors | desktop | dialogs | windows | themes).
  - `DisplayFilter=integer`, `DisplayAspectRatio`, `FullscreenMode=borderless|exclusive`.
  - Per-game file `DDrawCompat-<exename>.ini` next to the game.
- From the source, `Dll/DllMain.cpp` [R]:
  - It works under either file name, ddraw.dll or dciman32.dll.
  - When `DesktopResolution` is not `desktop`, it installs its display-mode hooks and starts its full hook installation at load. That includes `Gdi::installHooks()` and the palette hooks in `Gdi/Palette.cpp`: RealizePalette, SelectPalette, GetSystemPaletteEntries, SetSystemPaletteUse.
  - So a game that never calls DirectDraw would still get the GDI hooks, **if** the DLL gets loaded.
- The dciman32.dll name is documented for games that load the system ddraw.dll by absolute path. The guide says nothing about GDI-only games. [R] https://github.com/narzoul/DDrawCompat/wiki/Installation-guide
- 24H2 broke older releases. Patched "win11-24h2" builds were added on 2024-10-06. [Q] releases page, via search
- v0.7.2 adds a workaround for a Windows update bug with display mode changes and colour profiles. [R] https://github.com/narzoul/DDrawCompat/releases
- DxWrapper (zlib-style licence) can load DDrawCompat through 21 proxy names, including winmm.dll, msvfw32.dll and dciman32.dll. But it bundles only old DDrawCompat code (v0.2.0b, v0.2.1, v0.3.2). [R] https://github.com/elishacloud/dxwrapper

### cnc-ddraw

- MIT licence. Latest stable v7.1.0.0, 2024-12-28. An unnumbered "experimental" build is dated 2025-01-14, and master was last pushed 2026-08-30. [R] GitHub API
- "cnc-ddraw does not support Direct3D games, the game must have a DirectDraw (Software) renderer". [R] https://github.com/FunkyFr3sh/cnc-ddraw
- From the ini template in `src/config.c` [R]: `width`/`height` ("Stretch to custom resolution"), `fullscreen`, `windowed`, `maintas`, `aspect_ratio`, `boxing` ("Windowboxing / Integer Scaling"), `renderer`, `fixchilds`, undocumented `fake_mode`, and `hook=4`. It also has game sections named after the executable.
- `fake_GetDeviceCaps` with `fake_mode=WxHx8` returns these to the game [R] `src/winapi_hooks.c`:
  - BITSPIXEL=8, RC_PALETTE, SIZEPALETTE=256,
  - and a fake HORZRES/VERTRES for the desktop or game window.
  - It is used for GDI-style games such as American Girls Dress Designer (`fake_mode=640x480x32`).
- There is no WinG file in the source tree. [R]

### dgVoodoo2

- The redistribution terms [R] http://dege.freeweb.hu/dgVoodoo2/ReadmeGeneral/:
  - "You can freely ship your game or game mod with unmodified individual dgVoodoo components".
  - "You cannot bundle dgVoodoo inside launchers or frameworks, for general use across multiple applications".
  - The GDI hook is "x86-DX only".
  - `DesktopBitDepth` can report 8.
  - Version 2.87.6, 2026-10-26.

### Windows itself

- Microsoft documents the `DWM8And16BitMitigation`, `8And16BitGDIRedraw` ("forced to repaint its window on RealizePalette") and `Wing32SystoSys32` compatibility fixes. [R] https://learn.microsoft.com/en-us/previous-versions/windows/it-pro/windows-10/deployment/compatibility/compatibility-fixes-for-windows-8-windows-7-and-windows-vista
- A Microsoft Q&A poster reports that "Reduced color mode" does nothing for AnimatePalette apps on Windows 10. [Q] via search
- Hex-patching WING32.DLL at 0xA55 (75 11 to 90 90) lets it run from the game folder. [Q] PCGamingWiki community file 1855, via search
- PCGamingWiki's CyberStorm page is a stub with no graphics fixes. [R] https://www.pcgamingwiki.com/wiki/MissionForce:_CyberStorm

### Deductions

- [D] CyberStorm changes colours through WinG DIB colour tables (SetDIBColorTable; a DIB is an in-memory picture that carries its own 256-colour table). On a 32-bit desktop those are converted at every blit (copy to the screen), so palette *changes* survive without 8-bit mode. Only AnimatePalette on a realized logical palette needs a real or emulated palette device.
- [D] So the "Failed to create a surface" error is most likely a capability check, such as GetDeviceCaps BITSPIXEL or RC_PALETTE (Windows' answers to "how many bits per pixel?" and "is this a palette screen?"), not a real drawing limit. Faking those answers (DxWnd, DDrawCompat `colors`, or cnc-ddraw `fake_mode`) may be enough.
- [D] The game sizes its terrain from the desktop, probably by reading GetSystemMetrics(SM_CXSCREEN) or GetDeviceCaps(HORZRES). To fake a bigger desktop, a layer must hook whichever one it reads and also scale the bigger picture down onto the real screen. DxWnd does both. DDrawCompat emulates the desktop size; whether its GDI scaling covers a WinG StretchBlt to the screen is untested.

## (c) Recommendation: the two to test first

1. **DxWnd.** It is the only candidate with proof on this exact game (RBXIT), and the only one with a purpose-built WinG hook. It has a documented fake-desktop setting ("Initial resolution") and a per-game INI a launcher can write and start with `/R:n`.
   - Test with the current v2.06.16, starting from RBXIT's minimal settings.
   - Then set the window size W x H to the real monitor, and "Initial resolution" to 2560x1440 or 3840x2160, both widths multiples of 4.
   - Risks: GPL v3 (fine to ship unmodified alongside an open-source launcher, but its terms bind if we modify it), injection-based start-up, a 2017-era report of unreadable dialogs, and a Windows 11 crash seen on CyberStorm 2.
2. **DDrawCompat v0.7.2 loaded as dciman32.dll, or injected by the launcher.**
   - It has the cleanest licence for bundling (0BSD) and is actively maintained.
   - Its `DesktopResolution=WxH`, `DesktopColorDepth=8`, `GdiInterops=all` and `DisplayFilter=integer` map exactly onto what we need.
   - From its source, it installs its GDI and palette hooks at load whenever `DesktopResolution` is set.
   - The open risk is whether it loads at all. That happens only if WING32.DLL or the game loads dciman32.dll, or if the launcher injects it. It has never been reported on a GDI-only game.
   - If it fails, **cnc-ddraw with `fake_mode=WxHx8`** is the fallback in the same slot. It has the same loading problem.

Rejected: dgVoodoo2 (closed source, the launcher-bundling clause, and its GDI hook only works alongside DirectX emulation) and the plain Wine-style wing32.dll (no colour or size faking). A Wine-derived WinG32 of our own, LGPL and scaling and faking caps the way DxWnd's does, is the build-it-ourselves option if both tests fail.

## (d) Sites that failed

- https://www.vogons.org/viewtopic.php?t=98527 (WinG emulation thread) and https://www.vogons.org/viewtopic.php?t=96024 (DWM8And16BitMitigation layer).
  - A plain fetch returned 403.
  - A headless browser and `curl` could not connect either.
  - VOGONS was unreachable from my research network at the network level, so everything from VOGONS above is a search-engine summary only.
- https://raw.githubusercontent.com/FunkyFr3sh/cnc-ddraw/master/config/ddraw.ini returned 404 (no such file). I read `src/config.c` instead.
- The cnc-ddraw wiki pages "cnc-ddraw API" and the Red Alert 2 page showed "error while loading" in the sidebar and were not read.
- I did not open the DxWnd forum threads on "Initial resolution", "Limit resolution", EmulateHeap and Earthsiege 2; they are search summaries only. I read the CyberStorm 2 thread and page 1 of thread 2227213f.
- The GitHub search API needs a sign-in, so I used the anonymous REST API for release dates instead.
- I did not read the second half of dgVoodoo's readme (it was cut off at 100,000 characters).

## (e) Open questions

1. Does the game's own WING32.DLL, or CSTORM.EXE, import or load DCIMAN32.DLL? A check on the binaries answers it. If yes, DDrawCompat renamed to dciman32.dll loads with no injection.
2. Which call does the game use to size its terrain: GetSystemMetrics, GetDeviceCaps HORZRES, or GetClientRect of a maximised window? The answer decides which layer's fake-desktop setting works.
3. What exactly triggers "Failed to create a surface": a BITSPIXEL or RC_PALETTE check, or a CreateDIBSection failure? Tracing it would tell us whether a tiny faking layer alone is enough.
4. Does the game call AnimatePalette in battle, as opposed to only SetDIBColorTable? If not, palette emulation hardly matters on a 32-bit desktop.
5. Are DxWnd's dialog-corruption problem (Windows 10, standard user) and the CyberStorm 2 Windows 11 crash still present in v2.06.16?
6. Does the GOG release ship a wrapper? RBXIT issue 16 says GOG modified CSTORM.EXE with wrapper code, but none of the sources name it.
