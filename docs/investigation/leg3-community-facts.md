# MissionForce: CyberStorm: community facts on resolution, display and modern Windows

**Objective.** I collected every measured or observed fact the player communities hold on how CyberStorm 1 behaves with resolution, full-screen and windowed modes, the interface at high resolution, where it stores its settings, and what breaks on Windows 10 and 11. Whoever designs the launcher should be able to tell settled fact from guesswork.

**Tiers:** **R1** = I read it first-hand (opened the page or file myself). **R2** = quoted second-hand (someone quoting a deleted post, or a search-engine summary). **D** = I deduced it from related facts. Dates are post dates. "jg" = juanitogan (mj.Jernigan, the author of RBXIT, the community fix patch). Source keys are listed at the end. Gathered 2026-11-17.

## (a) Fact table

### Resolution: what works and what fails

| # | Fact | Source | Who, date | Tier |
|---|---|---|---|---|
| 1 | With **Game >> Prefs >> Windows** set to *Game always fills entire screen* plus *Use extra screen real-estate for battle terrain*, the game draws a larger battle area at the desktop resolution, "even full 1080p at 1920 x 1080". Both settings need a game restart. | W1 | jg, wiki | R1 |
| 2 | **The width must be a multiple of 4.** 1366x768 fails when the game fills the screen. 1360x768 works. | W1, W2 | jg | R1 |
| 3 | The patch's own batch file describes 1366 as "a glitch" that happens only with *Use extra screen real-estate*. The batch switches the desktop to 1360x768, runs the game, and then restores 1366x768 by hard-coded values. | X1 (CSTORM-1360x768.bat inside the r7 patch) | jg, 2016-01-22 | R1 |
| 4 | jg's recommended balance of map space against readability on 16:9 screens is 1360x768. He says the intended maximum in 1996 was 1024x768, and the box art shows 1024x768. | W1; G1 #24 | jg, 2019-07-28 | R1 |
| 5 | "The UI does get way too small beyond 1920x1080." jg would add 2x and 3x UI multipliers if he had the source code. | I14 | jg, 2018-11-15 | R1 |
| 6 | The RBXIT patch plus a CD copy runs at **1920x1200** on Windows (version not stated). | G1 #29 | Stah2593, 2019-07-29 | R1 |
| 8 | **The GOG build** forces the desktop to **800x600** at every launch, with the game at 640x480 inside it. Maximising the window does not change this. | G1 #4, #12, #13 | Dexee, NightCabbage, 2019-07-24/25 | R1 |
| 9 | **GOG EXE hex edit:** "In CSTORM.EXE, at offset 7F807 is 20 03 00 00 (800) and at 7F811 is 58 02 00 00 (600). Change to your preferred resolution." This must be used with *fills entire screen* turned on. darktjm later deleted all his posts, so his words survive only as cibotx's quote. | G1 #18 quoting darktjm | darktjm (deleted), 2019-07-26 | R2 |
| 10 | The hex edit was confirmed at **2560x1440**. The screenshot shows HxD on `D:\GOG\Missionforce Cyberstorm\CSTORM.EXE`. Bytes from 0x7F800 read `C7 05 71 4F 51 00 [00 0A 00 00] C7 05 75 4F 51 00 [A0 05 00 00]`, which are two instructions storing a 32-bit number at 0x514F71 and at 0x514F75: width 2560 and height 1440. A search for 1440 found 8 hits. | G1 #18 attachment (I viewed it) | cibotx, 2019-07-26 | R1 |
| 11 | The offsets apply to **GOG's** CSTORM.EXE. Nobody cites an 800x600 switch for the CD EXE, and CD users report the game filling the screen at desktop resolution (rows 1, 6). | rows 8 to 10 | — | D |
| 12 | GOG workaround without editing the EXE: turn off *fills entire screen*, restart, let the game switch the desktop to 800x600, set the desktop back, then maximise the window. One user got 3440x1440 with black bars top and bottom. | G1 #13 | NightCabbage, 2019-07-25 | R1 |
| 13 | That same workaround gave another user "super tiny" menus and **corrupted combat maps**. I viewed the screenshot: the terrain and UI are sheared diagonally, as if the row width did not match the window width. | G1 #14 attachment | cibotx, 2019-07-25 | R1 (picture) / D (cause) |
| 14 | The same workaround under Wine on Linux: the map fills the screen, but "the mouse cursor's position has no idea where it's supposed to be clicking". | G4 #3 | MackieStingray, 2020-12-27 | R1 |
| 15 | GOG build: editing **SIERRA.INF** `ScreenWidth=1360` / `ScreenHeight=768` (about 100 lines down) sets the resolution. | G1 #36 | jason.r.avery, 2021-06-09 | R1 |
| 16 | The SIERRA.INF edit "worked great", together with changing the Windows desktop resolution by hand "to dodge high-dpi issues". | G1 #37 | Burstaholic, 2023-09-03 | R1 |
| 17 | The SIERRA.INF edit did **not** work for three users: neuhnee01 (1920x1080 native), ergotoxin, and Pode, who was "still locked to 800x600 even after editing sierra.ini". | G2 #1; G1 #38; G3 #2 | 2022-11-05; 2025-09-10; 2026-09-21 | R1 |
| 18 | "The game displays proper resolution now on Windows 10 and Windows 11... still broken on Wine and Windows 7", with installer `setup_missionforce_cyberstorm_1.1_(31064).exe`. Another user reinstalled from that installer and saw no change. | G3 | LeadProphet / Pode, 2026-09-20/21 | R1 |
| 19 | gogdb shows GOG's offline installer was removed and re-added on 2026-06-22/23, with the same version 1.1 and the same 248.5 MB. The Galaxy build is still dated 2019-07-18. | S2 | gogdb | R1 |
| 20 | maximilien-noal tried forcing 800x600 with the Microsoft **ForceDisplayMode** shim (a Windows compatibility fix), and the game "crashed as if 8bpp mode wasn't used". | I14 | maximilien-noal, 2018-11-13 | R1 |
| 21 | At 640x480 "the menus are not displayed (unless Alt is pressed)". | I14 | maximilien-noal, 2018-11-13 | R1 |
| 24 | The original help text says *Game always fills entire screen* applies "if you are using a screen resolution greater than 640x480", and that the battle-terrain option "will slow down the game and should not be selected on 486 systems". | M2 (museum rebuild of the original help) | Dynamix text | R1 |
| 25 | *Automatic terrain scroll* works "only in full-screen mode". Under DxWnd's forced window, edge-scrolling misbehaves because "CS seems to detect the forced window and thinks it is 640x480". | M2; W2 | Dynamix; jg | R1 |

### What the UI does at high resolution

| # | Fact | Source | Who, date | Tier |
|---|---|---|---|---|
| 26 | jg's wiki screenshot is **1924x1084** pixels: a Windows 10 window with its caption and the game's own menu bar (Game, Battle, Base, Units, Help). The left control panel is about 145 px wide and keeps its fixed pixel size. The bottom status strip is about 85 px tall and ends near x=1610, leaving a black gap to the right. Only the terrain area grows. The map edge is visible inside the view. | W1 image (I viewed it) | jg | R1 (picture) / D (measurements) |
| 27 | The image size 1924x1084 is 1920x1080 plus a 2 px border on each side, so "fills entire screen" still showed a caption bar. | row 26 | — | D |
| 28 | The menu bar cannot be hidden; it is "integral part of interface". | G5 #2 | MartiusR, 2021-05-24 | R1 |
| 29 | The original help mentions "If you've disabled this menu bar below…", which implies there may be an option to hide it. This contradicts row 28. | M2 | Dynamix text | R1 |
| 30 | GOG at 800x600: the Prefs dialog "does not fit" the screen. | G6 | megapat, 2019-07-31 | R1 |
| 31 | "Hint text below game window" places the rollover help in the space below the game window. In battle it "may be difficult to read as it will overwrite game screen elements". | M2 | Dynamix text | R1 |
| 33 | jg's RBXIT DLL fix jumps around code he believes centres the common dialogs, which fails "due to higher res displays changing the API". He says this was never established with certainty. | I14 | jg, 2018-11-13 | R1 |

### Where settings live

| # | Fact | Source | Who, date | Tier |
|---|---|---|---|---|
| 34 | **CSTORM.INI** sits in the game folder. Its `[SometimesHandyOptions]` section turns on the cheat menu entries. | W3 | jg wiki | R1 |
| 35 | Preferences that will not stick are probably a folder-path problem. jg wrote: "Look for changes to CSTORM.SET (don't recall for sure… pretty sure this is where prefs are saved)." | B (comment 555) | jg, 2020-01-02 | R1 (his uncertainty is stated) |
| 36 | The GOG build's files (manifest of the 2019-07-18 build) include CSTORM.EXE (736 KB), **CSTORM.INI (635 B)**, **CSTORM.SET (211 B)**, **SIERRA.INF (15 KB)**, LANGUAGE.INF, CWARSDLL.DLL (328 KB), **_inmm.dll**, libogg/libvorbis/libvorbisfile, MUSIC\Track02-04.ogg and Manual.pdf. MVIEWER2.EXE and the .MVB help file are absent. | S1 | gogdb | R1 |
| 37 | GOG: the in-game settings "keep resetting", for example music off. | G1 #38 | ergotoxin, 2025-09-10 | R1 |
| 39 | Compatibility-tab settings live under `HKCU\…\AppCompatFlags\Layers` (and HKLM). Settings someone set before patching can survive in a way that "makes no sense", and jg has seen this. | W2; I14; B | jg, maximilien-noal | R1 |
| 40 | The original CD expects to be copied, not installed, to a short path with no spaces (for example `C:\Games\CSTORM`). The installer is 16-bit and fails on 64-bit Windows. | W1; I7; I2 | jg | R1 |

### 256 colours, GDI or DirectDraw, palette

| # | Fact | Source | Who, date | Tier |
|---|---|---|---|---|
| 41 | Without 256-colour mode the game fails with **"GFXCDSSurface::create: Failed to create a surface"** or an access violation at 0047571e. | W1 | jg | R1 |
| 42 | RBXIT's SDB (its Windows compatibility database) applies exactly two fixes to CSTORM.EXE: **256Color** and **GetDiskFreeSpace2GB**. RBXIT does **not** patch CSTORM.EXE at all, so it changes nothing about resolution. | X1 (SDB strings and setup.bat, extracted without running) | jg, 2017-12-06 | R1 |
| 43 | Earlier shims were DisableUserCallbackException (removed in r5) and RunAsHighest_GW (r3, removed in r5). The r5 fix added tests and conditional jumps in 3 places, skipping 6 instructions, inside **CWARSDLL.DLL**. | B (post body) | jg | R1 |
| 44 | Matt's search also came across the **DWM8And16BitMitigation** flag, but he did not adopt it. | B (post body) | jg | R1 |
| 45 | **The game draws through GDI (Windows' built-in drawing calls), not DirectDraw (the old DirectX drawing library).** The DxWnd author lists "Pure GDI: 1) MissionForce: CyberStorm" in his palette testbed. | D1 | ghotik (gho), 2025-05-21 | R1 |
| 46 | "Cyberstorm runs in a window and uses GDI. It even runs inside Windows 3.11 with Win32s, but without sound (DirectSound)." Elsewhere: "doesn't even use fullscreen not even directdraw, only GDI and WINMM… uses WINMM to play the introduction video". | V1; V2 | xcomcmdr, 2020-12-03 / 2019-03-07 | R1 (Wayback copies) |
| 47 | In jg's DxWnd notes the *DirectX version hook* "doesn't apply to CS", and he hooks mainly "to wrap GDI with DirectX". | W2 | jg, 2016 | R1 |
| 48 | MobyGames (2010 copy): video mode "Window", minimum DirectX 3, 486DX2, 8 MB RAM, Windows 95. | S3 | MobyGames | R1 (archived copy) |
| 49 | On Windows 7 the FMVs (the full-motion video cut-scenes) show split frames and roughly 4-bit colour, but on Windows 10 they play in 24-bit colour. DxWnd's *Synchronize GDI to ddraw palette* fixes Windows 7 and also removes the need for the 256-colour shim. | W1; W2 | jg | R1 |
| 50 | On Windows XP, ACT's **ForceDefaultSystemPaletteEntries** fixed GFXCDSSurface. | V3 via search summary | DosFreak | R2 |

### DxWnd settings posted

| # | Fact | Source | Who, date | Tier |
|---|---|---|---|---|
| 51 | jg's minimum settings (DxWnd v2.03.82): untick *Run in Window*; Hook: *Inject suspended process*; Input: untick *Correct mouse position*; GDI: untick *Remap Client Rect*, tick *Synchronize GDI to ddraw palette*; Compat: tick *Limit available resources* and *Handle Exceptions*; DirectX hook: None; Emulation: GDI mode. For windowed play, tick *Run in Window* and keep the window width a multiple of 4 (about 1364 for a 1366 screen). | W2 | jg, 2016-09 | R1 |
| 52 | On Windows 10, DxWnd made the dialogs unreadable after a save or load, so only Esc works. DxWnd was dropped from the fix after r5. | W2; I9 | jg | R1 |
| 53 | Hybrid's settings: default, plus *Forces 16BPP desktop*, "or it goes into 16-colour mode". Some Guy could not find that option and instead unticked *Correct Mouse Position*. | B (122, 128) | 2016-09 | R1 |

### Windows 11

| # | Fact | Source | Who, date | Tier |
|---|---|---|---|---|
| 55 | The only Windows 11 claim is row 18 (GOG "proper resolution now on Windows 10 and 11"), and a second user disputes it. I found no tested report of RBXIT on Windows 11. | G3 | 2026-09 | R1 (no report exists in what I read) |

### Crashes and freezes

| # | Fact | Source | Who, date | Tier |
|---|---|---|---|---|
| 56 | Save/load crashes at instruction 10019546 (v1.00A), 10019586 (v1.10A) or 100193d6 (FR/DE), all reading address 0. The cause is in CWARSDLL.DLL, and RBXIT r5+ fixes it. | W1 | jg | R1 |
| 57 | GOG on Windows 10 21H2: the game crashes when the load/save dialog opens. Setting the Windows 95 compatibility mode fixed it, but creating a folder inside the dialog still crashes. | G9 | mirdza, 2023-02 | R1 |
| 58 | Random crash at 00467e46 comes from the ADPCM audio decoder. RBXIT re-encodes the sound effects to PCM in CYBDATA2-4.RBX. Some machines are much more prone to it than others. | W1; B | jg | R1 |
| 60 | "Occasionally freezes for a few seconds… depending on system". The cause is uninvestigated. | W1 | jg | R1 |
| 61 | GOG: the whole PC freezes at launch. Reinstalling outside Galaxy fixed it. | G10 | Etarcos, 2019-11/12 | R1 |
| 62 | GOG: audio plays but the screen stays black, even after trying a Cinepak codec. Unresolved. | G11 | Ceacelion, 2020-02-13 | R1 |
| 64 | Launching the game from Explorer++ breaks the save/load fix after the first launch, and the game also inherits Explorer++'s high-DPI setting. | W2 | jg | R1 |

### How the GOG build differs

| # | Fact | Source | Who, date | Tier |
|---|---|---|---|---|
| 65 | RBXIT cannot patch GOG's files. jg guesses that GOG modified CSTORM.EXE. | W1; I16 | jg, 2019 | R1 (his guess is labelled as a guess) |
| 66 | A recipe to get full-screen terrain on the GOG build: use the demo's CWARSDLL.DLL plus the homebrew v1.2 CSTORM.EXE, then run RBXIT. For music, hex-edit the import `WINMM.DLL` to `_INMM.DLL`. | I16 | Watsong1, 2022-11-06 | R1 |
| 67 | The CD music skips after one track on Windows 10. GOG ships OGG tracks through _inmm.dll. | W1; S1 | jg | R1 |
| 68 | GOG's FMVs: no intro on Windows 7. | G1 #6 | Stilletto | R1 |


**Multiplayer:** the CD's old DPLAY, DPSERIAL and DPWSOCK DLLs go into SysWOW64 (W1). One user also used a Hamachi VPN (G8).

## (b) Contradictions

1. **GDI or DirectDraw.** An early assumption was that the game is "8-bit DirectDraw". Four sources say it draws through GDI only: the DxWnd author (row 45), xcomcmdr (row 46), jg's DxWnd notes (row 47), and MobyGames' "Window" mode (row 48). DirectX appears only for sound. Check any launcher design that counts on a DirectDraw wrapper (cnc-ddraw, dgVoodoo) helping.
2. **The highest usable resolution.** jg wrote "even 1080p", but users ran 1920x1200 (RBXIT), 2560x1440 and 3440x1440 (GOG). No source gives a hard cap. Only the multiple-of-4 rule is stated, and the 1080p limit is jg's readability judgement (row 5), not a measured failure.
3. **Windowed mode.** jg says only some window sizes render correctly. GOG users saw it work at 3440x1440, a sheared picture (row 13), and a misaligned mouse (row 14).
4. **Hiding the menu bar.** One user says it cannot be hidden (row 28), but the original help implies a setting exists (row 29).
5. **The SIERRA.INF edit on GOG.** Two users say it works (rows 15 and 16) and three say it does not (row 17).
6. **The 2026 GOG installer.** One user says the resolution is fixed, another says it is not (row 18).
7. **Save/load on GOG.** GOG is assumed to be fixed, yet it crashed on Windows 10 21H2 until the Windows 95 compatibility mode was set (row 57). jg warns that compatibility-tab settings break RBXIT.
8. **Where preferences are saved.** jg is unsure it is CSTORM.SET (row 35), and no other source checked.
9. **FMV colour.** Windows 10 plays the videos in 24-bit colour (jg), but GOG users report black screens or no intro (rows 62 and 68).

## (c) Sites that failed or were only partly read

- **VOGONS (vogons.org), live site.** curl got "Connection refused" on port 443 from my research machine. A headless browser and a plain fetch returned nothing either. Workaround: I read the Wayback copies of topics t=77974 and t=65308. The Wayback copy of p=1358870 parsed to nothing. Thread p=4652 (the XP fix with 256 colours and ForceDefaultSystemPaletteEntries) has no snapshot, so it is known only through a search-engine summary (R2). **VOGONS search results themselves went unread**, so other CyberStorm threads may exist there.
- **MobyGames current specs page.** A plain fetch got HTTP 403, and a headless browser got the Cloudflare "Just a moment" page. I read the Wayback 2010 techinfo copy instead.
- **Reddit r/gog.** The Atom feed returned 403 and 429, and the Arctic Shift search (a Reddit archive) timed out. It failed twice, minutes apart (queries "cyberstorm" and "missionforce"). **r/gog is unread.**
- **Reddit r/oldgames.** The Atom feed returned 403. The Arctic Shift *title* search found zero matches, but post bodies and comments were not searched.
- **DxWnd forum.** I read the search results (7 hits) and the "GDI palette revision" thread. The "Warlords 3 DLR" mentions were seen only as search snippets. "Cyberstorm 2 troubles" is about CS2 and was not read.
- **namethattech blog.** I read the post body and all five comment pages (pages 1 to 5; the default page equals page 5). I read only the 50 of 111 comments that mention CyberStorm, and cut long comments off at 2,200 characters.
- **GOG forum.** I read every page of all 18 threads I chose. darktjm's posts in "Screen resolution options" were deleted by their author and survive only as quotes. I skipped the gameplay-only threads (armor, cheats, lasers, promotions).
- **RBXIT wiki.** I cloned all 14 pages. There is no separate DxWnd, CS 1.2 or networking page; those are sections inside the CyberStorm 1 pages.

## (d) Open questions the real game must answer

1. Does the **CD (or v1.2) CSTORM.EXE** contain the same hard-coded resolution instructions as GOG's at 0x7F807/0x7F811, or does it take the desktop size as it is? Diff the two EXEs.
2. Is the multiple-of-4 rule about the **width** only, or the window client width? Does the height matter?
3. What is the true maximum? Test 2560x1440, 3440x1440 and 3840x2160 for clean drawing, speed and the "freezes for a few seconds".
4. Can any UI element besides the terrain grow? Is there an INI or SET key for UI scale, or for hiding the menu bar (row 29)?
5. What exactly do CSTORM.SET (211 B) and CSTORM.INI hold? Which bytes change when the Prefs > Windows options change?
6. Which SIERRA.INF keys does the GOG EXE read, and why does the edit work for some users and not others (row 17)? Is it an INF in a per-user Galaxy path?
7. If the game is pure GDI, which wrapper actually gives a crisp scaled image at Windows 11 desktop resolution while keeping the 256-colour palette right? Options include DxWnd's GDI mode and Windows' own DWM8And16BitMitigation.
8. Does the RBXIT DLL fix behave the same on Windows 11 24H2, and does Windows 11 still honour the 256Color shim?
9. What does the 2026 GOG installer (build 31064) change, if anything?

## Sources

- W1: <https://github.com/juanitogan/rbxit/wiki/CyberStorm-1> (wiki git clone, last commit 2025-10-15)
- W2: <https://github.com/juanitogan/rbxit/wiki/CyberStorm-1-(shim-patch-archive)>
- W3: <https://github.com/juanitogan/rbxit/wiki/CyberStorm-1---Easter-eggs-and-cheat-codes>
- I2, I7, I9, I14, I15, I16: <https://github.com/juanitogan/rbxit/issues/N> (N = the number; issues 1, 5, 8, 10, 11, 17, 20 and 23 were also read)
- X1: <https://github.com/juanitogan/rbxit/releases/download/cs1.patch.r7/CyberStorm-10-11-Win7fix.r7.exe> (7z listing and extraction only, never run)
- B: <https://namethattech.wordpress.com/2016/01/18/fixing-up-old-computer-games/> and `/comment-page-1/` to `/comment-page-5/`
- G1: <https://www.gog.com/forum/missionforce_cyberstorm/screen_resolution_options> (pages 1 to 3); G2 `/help_finding_full_screen`; G3 `/resolution_fix_from_gog`; G4 `/i_have_the_old_disk_if_anyone_knows_how_to_fix_this_graphic_problem`; G5 `/any_way_to_hide_the_menu_bar`; G6 `/omg_settings`; G7 `/superb_classic`; G8 `/info_regarding_multiplayer_etc_if_it_helps_anyone`; G9 `/crash_on_loadsave_dialog`; G10 `/game_crashes_computer_on_startup`; G11 `/game_wont_load_visuals`
- D1: <https://sourceforge.net/p/dxwnd/discussion/general/thread/47cbd185c9/>
- V1: <http://web.archive.org/web/20210726035240/http://www.vogons.org/viewtopic.php?f=8&t=77974>; V2: <http://web.archive.org/web/20230430082013/https://www.vogons.org/viewtopic.php?t=65308>; V3: <https://www.vogons.org/viewtopic.php?p=4652> (search summary only)
- M2: <https://github.com/TeamCorgo/The-CyberStorm-Museum/blob/HEAD/modern/help/info_preferences.html>
- S1: <https://www.gogdb.org/manifest/2298e96418e02420298845884f1dec2c>; S2: <https://www.gogdb.org/product/2099484877>; S3: <http://web.archive.org/web/20100309191225/http://www.mobygames.com/game/windows/missionforce-cyberstorm/techinfo>
