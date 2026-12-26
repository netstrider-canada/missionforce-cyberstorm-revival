# MissionForce: CyberStorm Revival

**MissionForce: CyberStorm Revival** is a single launcher that:

1. Installs MissionForce: CyberStorm (Dynamix and Sierra, 1996) from your original CD or from your purchased GOG copy
2. Fixes all known bugs
3. Makes it work in Windows 10 and 11
4. Makes the picture as large as your screen or window allows, in full screen or in a window you can resize
5. Launches the game. 

It is one file you run from any folder, with nothing else to install.

![A battle on a 3440x1440 ultrawide screen with Show a bigger battlefield on](docs/images/battle-ultrawide-3440x1440.png)
*A battle on a 3440x1440 ultrawide screen with Show a bigger battlefield on*

![The main menu on a 4K screen with the smoothing filter on](docs/images/main-menu-4k-smooth.png)
*The main menu on a 4K screen with the smoothing filter on*

![The Revival launcher](docs/images/launcher.png)
*The Revival launcher*

## Getting started

You must meet these requirements: 
- You have a Windows 10 or 11 PC.
- You own the original CD (the North American English release) and you can read from it, OR you own a copy from GOG and it's already installed on your PC.

If you meet these requirements, you are ready to go! Follow these instructions to get started:
1. **Download** `CyberStormRevival-<version>.zip` from the [latest release](https://github.com/netstrider-canada/missionforce-cyberstorm-revival/releases/latest).
2. **Unzip it** wherever you like, for example in your Documents or Desktop folder: right-click the zip, then **Extract All**.
3. **Start Revival** by double-clicking `CyberStormRevival.exe`. The first time, Windows warns you because Revival isn't code-signed: click **More info**, then **Run anyway**.
4. **Put your CD in the drive**, or make sure your GOG copy is installed.
5. Click **Install...** and answer its questions:
   - **Where is your game?** Pick your CD drive or your GOG copy. Not listed? Press **Look again**, or **Pick a folder...**.
   - **Where should it go?** Most people can leave this as it is.
   - **Add Sierra's official 1.1 update?** (CD only) **Yes** adds hot-seat and play-by-email games and opportunity fire (Revival downloads and applies it for you, you don't need to source it yourself).
   - Wait while it installs, tick **Put a shortcut to the launcher on my Desktop** if you want one, then click **Finish**.
6. Click **Play**.

Use Revival and click **Play** any time you want to play.

Click **Settings...** to change how the game looks and sounds. It has six tabs: **Your game** (your game version and screen size), **Picture**, **Sound**, **Cybrids**, **Manual** and **Updates**. **Manual** chooses which manual the game's Help menu and the **Game manual** button open: Revival's own manual window (the default; it shows the RBXIT manual at the screen you are on, offline, on Windows 10 and 11) or the CyberStorm Museum's copy online. If the chosen one cannot open, Revival tries the other, and Windows' older help viewer as a last resort. **Use recommended settings** puts back the recommended choices, and **Save** applies your choices to your copy of CyberStorm.

### Playing as the Cybrids

Cybrids can be reverse engineered and deployed alongside your usual Hercs. This is optional and off by default, on the **Cybrids** tab of **Settings**:

- **Enable buying and selling of Cybrids** adds Cybrids to the game's own list of Hercs for sale. You can buy Cybrid variants IF you have destroyed one of that variant in a campaign fight, AND if your rank allows it. Only fights played with Revival 0.3.0 or later count. When off, there are no player Cybrids.
- **Enable Cybrid customization** lets you refit any part of your Cybrids with equipment your rank allows, EXCEPT its battery. When off (default), a Cybrid's fitting cannot be changed. It needs the first box ticked.

![Buying an Arachnus in the Herc Bay, with five Cybrids listed below the human Hercs](docs/images/cybrid-shop-2560x1440.png)
*Buying an Arachnus in the Herc Bay, with five Cybrids listed below the human Hercs*

![A Genocite and an Arachnus fighting on your side, on a 2560x1440 screen](docs/images/cybrid-battle-2560x1440.png)
*A Genocite and an Arachnus fighting on your side, on a 2560x1440 screen*

Since 0.3.1 a Cybrid's small picture in the battle's bottom bar fits inside the shield ring. Revival makes the fitted pictures from your own game files when it builds the game.

Some screens have no picture for a Cybrid yet: the turning picture on the upgrade screen, and the pictures in the Herc Bay lists. I'm working on this now. It works on the CD 1.00, Sierra 1.1 and GOG editions, in single player only. Not tested in multiplayer yet.

## What this tool doesn't do

- It doesn't include the game. You need the original CD, version 1.00 (the North American English release), or the GOG release. The French and German discs are not supported yet but I'm happy to add support for them if someone provides one.
- It doesn't change the game's layout. The menus, the base screens, the briefings and the movies are made larger as they are, with black bars at the sides on a wide screen. Only the battle can use the extra width, when `Show a bigger battlefield` is on.
- It doesn't do multiplayer. The modem and network play of 1996 is not restored.
- Deploying Cybrids is for single-player campaigns. I haven't tested it in hot-seat or play-by-email games.
- Cybrid turning picture and Herc Bay list pictures are currently blank, I'm working on this next.
- It isn't code-signed, so Windows SmartScreen shows a warning the first time you run it. Click More info, then Run anyway.

## Privacy

Revival collects nothing about you and sends nothing about you anywhere. It has no accounts, no analytics, no crash reporting and no advertising, and there is nothing to sell: I do not want your data. Revival itself only goes on the internet when you ask it to: to download Sierra's 1.1 update from the Internet Archive when you tick that box during an install, and, when you have turned on "Automatically check for new versions of Revival", to ask GitHub for the newest Revival version number and to download that version when you press Update now. These are plain web requests that carry no more than any web page visit does. The project page and 'report a problem' buttons open in your browser. The game manual button and the game's help menu open the manual stored on your computer, in Revival's own window or Windows' help viewer, unless you choose the online manual in Settings. Problem reports are only transmitted if you approve. Everything Revival writes stays on your computer, in the game folder you chose and in your own app-data folder, and Uninstall removes it.

## Accessibility

- Everything works from the keyboard. Every button and box has its own unique Alt + underlined letter. Tab moves through a window in reading order, Ctrl+Tab changes Settings tabs, Enter presses the highlighted button and Esc cancels.
- Every window fits a small screen. Settings fits a 1366 x 768 laptop screen at 100%, 125% and 150% Windows scaling.
- Revival uses standard Windows buttons, boxes and fonts.
- In Windows high-contrast mode, Revival's coloured text switches to your high-contrast colours.
- A problem is always written out in words and never shown by colour alone.
- Every setting says in plain words what it does when ON and when OFF.
- In the game, the picture is made as large as your screen allows.

Not tested yet: Narrator and other screen readers. High-contrast mode was tested on Windows 11 for 0.4.0. The game's original 1996 screens are unchanged.

## How it works

Revival is a single native Windows executable written in Rust, with no runtime to install. Everything it changes in the game is a byte patch recorded in a table ([`patches/`](patches/)) that names the original bytes, the new bytes and the effect, with one exception: to draw the picture at any size, the game is given a small helper file of Revival's own, `CSFIT.DLL`, built from the C source in [`csfit/`](csfit/). The patcher refuses to touch a file whose bytes don't match, and hashes the result. The game folder is always rebuilt from the untouched copy, so a settings change never patches an already patched file.

- **The 256-colour check.** When the game creates its drawing surface it asks Windows for the system palette and gives up if it gets nothing back. That check is turned into two no-ops. Nothing else in the engine needs a palette: it draws 8-bit bitmaps through ordinary GDI calls, which Windows still supports.
- **Fitting the picture.** The game draws a fixed 640 x 480 picture for everything except the battle, and it has a stretch mode left over from its 4:3 days that nothing ever switches on. Revival points the game's drawing at `CSFIT.DLL`, which works out the largest picture that fits the screen or window with its shape kept, and draws each frame at that size: only the part that changed, with sharp pixels or with a smooth filter. The battle is made as wide as the screen at the same enlargement as the menus, so it fills the screen. The mouse lands exactly at any size, the map menu and the movies are placed to match, and in Window mode the picture follows the window as you resize it.
- **Free disk space.** The game multiplies free clusters by cluster size in 32 bits, which wraps on any large disk. The patch does the same sum in 64 bits and treats anything over 2 GB as plenty.
- **Terrain colour cycling.** The animated water and lights update the palette through a call that does nothing on a modern desktop; an optional patch routes them through the surface's own colour table instead.
- **Saving and loading.** The game code, during saving and loading, calls window objects that don't exist on current Windows and causes an error message to pop. The patch bypasses those calls to resolve the error messages.
- **The game's help.** Help > `Contents` and `Get Help` started a 1996 manual viewer that doesn't work in Win 10/11. Revival puts a small opener of its own at that viewer's name, which shows mj.Jernigan's rebuilt manual at the page for the screen you are on: in Revival's own window, drawn by the Edge engine (WebView2) that Windows already has, or in Windows' help viewer, or online, as you choose in Settings.
- **Sound.** The disc's sound archives hold most effects as 4-bit ADPCM with the nibble order reversed from the usual, which no current codec plays. Revival unpacks the three archives, decodes every compressed sound to 16-bit PCM, rewrites the headers and repacks the archives in their original order.
- **Music.** The tracks are read raw from the disc and stored as Ogg Vorbis. The game's CD-audio calls go to a renamed build of ogg-winmm (`WINMX.DLL`) placed beside the game; the executable's import of `WINMM.dll` is pointed at it, because Windows ignores a `winmm.dll` placed beside a program.
- **Sierra's 1.1 update.** Sierra shipped the update as a self-applying patch program. Revival never runs it: it reads Sierra's patch data with a small open-source RTPatch reader, builds the updated files in memory from your disc's, checks every one against a fingerprint taken from Sierra's own patcher, and keeps them as a second untouched copy beside the disc's. The one file in the update that installed a long-closed online service is never unpacked. If anything does not match, the game is installed as version 1.00 and Revival says so.
- **GOG copies.** GOG's release is Sierra's 1.1 with a few changes of GOG's own: its own fix for the 256-colour check, a switch of your desktop to 800 x 600, its own music player, and a workaround for the save and load crash. Revival copies the GOG folder the way it copies a disc (leaving out GOG's uninstaller and bookkeeping files), undoes the desktop switch so the game uses your real screen, plays GOG's own music tracks through the same library as the disc's, and fixes saving and loading the same way as on the disc.
- **Settings.** Revival writes the game's own 211-byte settings file in full, plus its own small settings file, and starts the game with your desktop untouched.

The engine facts behind each patch (addresses, call sites, the settings record layout, the archive and sound formats) are written up in the three engine write-ups in [`docs/investigation/`](docs/investigation/) and in [`docs/contracts.md`](docs/contracts.md).

## How it was tested

- **Unit tests** run on every build without any game data: the archive and sound code round-trips synthetic archives and decodes a known ADPCM vector; the patcher refuses wrong original bytes; the code cave assembles to the bytes checked against a disassembly; the settings record is exactly 211 bytes; the disc table of contents is parsed from a captured byte dump.
- **Byte-for-byte checks against a reference.** The sound fix was run on the three real archives and compared with the output of the community's existing patch: all three archives matched, byte for byte.
- **Under Wine on Linux**, from an image of the original disc: the unpatched game is run first to prove it fails exactly as it does on Windows 10 and 11, then Revival installs and runs the patched game at full screen with a saved game loaded, on five screen sizes from 1366 x 768 to 5120 x 1440 and in a window dragged wide, tall and down to its smallest size, with the smoothing filter off and on, and with clicks, the map menu and the movies checked at each size. The low-disk warning was checked on a disk that is really full (it still warns) and on one whose free space made the original overflow (it no longer warns). Uninstall was checked end to end: after an install, a desktop shortcut, a problem report and a saved game, Uninstall left only the saved game (moved to Documents) and a file the test had put in the game folder itself, and the registry exactly as it was.
- **Every release is security and privacy scanned**: two antivirus engines and a check for personal details on the files that ship, and CodeQL on this source. Some antivirus programs may flag Revival by mistake, because it changes the game's EXE file (which malware also does). Revival lists its scan results and fingerprints on the [GitHub project page](https://github.com/netstrider-canada/missionforce-cyberstorm-revival/releases), so you can check your copy. Every false alarm is reported to the antivirus company.

## Building

After this section you can build Revival from source on Linux, run every test your machine can run, and know what each test covers.

### What you need

Linux (or WSL, Windows' built-in Linux), with these on Debian or Ubuntu:

| For | Install |
| --- | --- |
| Rust, with the Windows target | Rust from [rustup.rs](https://rustup.rs), then `rustup target add x86_64-pc-windows-gnu` |
| The C compilers and MinGW-w64 | `sudo apt install build-essential mingw-w64 python3` |
| The wine tier | `sudo dpkg --add-architecture i386`, `sudo apt update`, then `sudo apt install wine wine64 wine32:i386` |
| The game tier's lanes | `sudo apt install xvfb openbox xdotool x11-utils wmctrl imagemagick python3-pil xorriso` |

On Windows, use WSL with the steps above: the scripts are bash. A plain Windows checkout may also run `cargo test` with Rust's windows-gnu toolchain and MSYS2's MinGW-w64 on PATH (the build then finds `windres` and `ar` under their plain names), but I have not tried that yet.

### Building

From the repo's folder, in this order:

```text
tools/build-csfit.sh                                   # CSFIT.DLL, the picture helper (32-bit), from csfit/
tools/build-ogg-winmm.sh                               # WINMX.DLL, the CD-audio DLL (32-bit), from vendor/ogg-winmm/
cp target/ogg-winmm/WINMX.DLL resources/               # so the launcher carries it, as a release does
tools/build-mviewer2.sh                                # MVIEWER2.EXE, the help opener
cargo build --release --target x86_64-pc-windows-gnu   # target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe
```

The launcher carries the two DLLs it finds in `resources/` (its script copies `CSFIT.DLL` there), and the help opener when the offline help is there too. A launcher built without `WINMX.DLL` cannot install with music on unless the DLL sits beside it, so most game-tier lanes fail with it.

`build.rs` compiles the Ogg Vorbis encoder into Revival from the copies of libogg and libvorbis in `vendor/`; nothing is downloaded during the build. The Windows dialogs are resource scripts in [`resources/`](resources/), compiled with `windres`.

The offline help is not in this repository. To build a launcher that carries it, put mj.Jernigan's rebuilt manual `METALSTO.chm` (release 7 of [his CyberStorm patch](https://juanitogan.itch.io/cyberstorm-patch), GPL-3; the build checks its SHA-256) in `resources/help/`, with the two text files a Revival install puts beside it in the game's `MANUAL` folder, `RBXIT-HELP-LICENSE.txt` and `RBXIT-HELP-README.txt`, and run `tools/build-mviewer2.sh` before the main build. Without them the launcher builds with no offline help.

Every change is listed in [CHANGELOG.md](CHANGELOG.md), and commit messages follow [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/).

### Running the tests

```text
tools/test-all.sh                     # every test this machine can run
tools/test-all.sh --list              # every step, its tier and what it needs, running nothing
tools/test-all.sh --tier host         # one tier: host, wine or game (repeat it, or host,wine)
tools/test-all.sh --only cargo-test   # one step, by the name --list shows
```

| Tier | What it runs | Needs |
| --- | --- | --- |
| host | `cargo test`, the vendored RTPatch reader's tests, the C helpers' tests, the Cybrid save tool's self-test, the two DLLs rebuilt to the release's bytes (the help opener is only compared, with a warning), the Windows build | Rust, MinGW-w64, gcc and Python 3 |
| wine | the launcher's unit tests built for Windows, the CD-audio DLL, each in a throwaway Wine prefix | Wine (the two 32-bit steps need `wine32`) |
| game | the tests that read your game copy, then the lanes, which play the real game under Wine one at a time | a game copy, and for the lanes a prepared Wine prefix (Wine's folder of Windows settings and files) and a virtual screen (below) |

Each step ends PASS, FAIL or SKIP. A skip says what is missing and how to get it; a failure prints the end of its log. The run ends with a table of every step and the totals, names the folder holding every step's full log, and exits non-zero only when a step failed. When a lane fails, its log and screenshots are kept and the lanes' prefix is put back as it was before the first lane, so one failure never fails the lanes after it. The lanes that download Sierra's update run only with `--network`, and the long Cybrid lanes only with `--long`. Every lane keeps its screenshots and Wine logs in a folder of its own (under the log folder, or a new folder in `/tmp` named when a lane is run by itself), so two runs on one machine never overwrite each other.

Measured on one Linux PC: the five build lines take about 2 minutes, the host tier about 3 minutes (the help opener built twice for its hash check is most of it) and the wine tier under 2 minutes, and `target/` grows to about 3.5 GB. The game tier takes well over 45 minutes (the save lane about 9 minutes, the dialogs lane over 25), and its prefix and disc image take about 2.2 GB.

### The game copy

The game tier reads a copy of the game from the folder `CYBERSTORM_GAME_DIR` names, by default `games/cyberstorm` in your home folder (`export CYBERSTORM_GAME_DIR=<folder>` to use another). **Nothing from the game ever goes into this repo.** Make only the parts the tests you want need:

| In that folder | What it is | Used by |
| --- | --- | --- |
| `cd-pristine/` | a copy of the CD, untouched (holds `CSTORM/CSTORM.exe`) | the whole game tier |
| `wineprefix/` | the lanes' Wine prefix, made by `tools/wine-lane.sh setup` | the lanes |
| `gog/` | a GOG copy (holds `CSTORM.EXE`) | the GOG tests |
| `CSTORM11.EXE` | Sierra's 1.1 update file | the update tests |
| `oracle/` | the community patch's sound archives and `oracle.sha256` | `tools/audio-oracle.sh` |

Before the lanes, start a virtual screen with a window manager, then prepare the prefix once (`setup` uses the screen named by `DISPLAY`, and starts one on `:99` when none is set):

```text
Xvfb :96 -screen 0 1920x1080x24 &
export DISPLAY=:96
openbox &
tools/wine-lane.sh setup
tools/wine-lane.sh desktop off
tools/test-all.sh --tier game
```

If `:96` is taken (`ls /tmp/.X11-unix` lists `X96`), use another number. When you are done, `tools/wine-lane.sh stop`, then `kill %1 %2` stops the screen and the window manager.

The header of `tools/game-dir.sh` lists the whole layout and the settings that move each part.

### What each test covers

| Lane | Covers | Needs besides the lane set-up |
| --- | --- | --- |
| `tools/credits-test.sh` | the Credits screen and its links | |
| `tools/settings-test.sh` | Settings saves, rebuilds the game and plays | |
| `tools/remove-test.sh` | Uninstall leaves only the player's files | |
| `tools/self-update-test.sh` | Revival's own update | |
| `tools/save-test.sh` | saving and loading in the game | |
| `tools/dialogs-test.sh` | every window of the game's menu bar | |
| `tools/fit-test.sh` | the picture at five screen sizes and in a window | |
| `tools/help-test.sh` | the offline help from the game | a launcher built with the offline help |
| `tools/help-upgrade-test.sh` | an older install's help is upgraded by Play | an earlier release's `CyberStormRevival.exe` |
| `tools/install-flow-test.sh` | every path through Install | a GOG copy |
| `tools/music-test.sh` | the launcher's music | a launcher built with a track |
| `tools/update-test.sh` | Sierra's 1.1 update and the GOG source | a GOG copy, `--network` |
| `tools/cybrid-test.sh`, `tools/cybrid-regress.sh` | playing as the Cybrids | `--long` |

Each script's header says exactly what it checks and needs, and `tools/test-all.sh --list` shows every lane's needs. What tests every other part, and what is not tested yet, is in [docs/test-coverage.md](docs/test-coverage.md).

## How to get support

Please raise an issue on [GitHub](https://github.com/netstrider-canada/missionforce-cyberstorm-revival/issues) if you have any problems and I'll take a look. Report a problem inside Revival prepares the issue for you, with a zip of the logs to attach.

Revival is also on Mod DB: https://www.moddb.com/mods/missionforce-cyberstorm-revival

## Credits and licensing

Revival is made by the CyberStorm Revival team: netstrider-canada, lordcorgo and Eschaton.

Revival's own code and text are under the MIT licence ([LICENSE](LICENSE)). The third-party code in vendor/ and the other works listed in vendor/VENDORED.md and on the Credits screen keep their own licences.

MissionForce: CyberStorm is by Dynamix and Sierra On-Line; the game is theirs and is not included here.

Revival builds on the work of others:

- Revival follows on from [RBXIT](https://github.com/juanitogan/rbxit) by mj.Jernigan (juanitogan), the patch that fixed CyberStorm first. There would be no Revival without it. His wiki documents the sound archive and sound file formats, the cause of the silent sound effects and the address of the save and load crash, and his patched archives were the reference my sound fix was checked against. He also [rebuilt the game's help files](https://juanitogan.itch.io/cyberstorm-patch/devlog/80329/patch-release-7-recompiled-help-files) for modern Windows. Revival ships his rebuilt English manual unchanged, under its GPL-3 licence, and displays it in Revival's own manual window. Thank you, Matt, for being so open to sharing.
- Microsoft's [WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/) loader (`WebView2Loader.dll`), shipped beside the manual opener under its own licence (`WebView2-LICENSE.txt`), and [libchm](https://github.com/accessware/libchm) (MIT licence), which Revival uses to unpack the manual's pages.
- [ogg-winmm](https://github.com/ayuanx/ogg-winmm) by Toni Spets and the ayuanx fork, the CD-audio emulation library Revival installs beside the game as `WINMX.DLL`. It is a separate program under the GPL-2.0; its source is in [`vendor/ogg-winmm/`](vendor/ogg-winmm/) with its licence, and [`tools/build-ogg-winmm.sh`](tools/build-ogg-winmm.sh) is the exact build.
- [libogg and libvorbis](https://xiph.org/) by the Xiph.Org Foundation (BSD licence), compiled into Revival to encode the music.
- [rtptool](https://github.com/kr4uzi/rtptool) by Sandy Carter and contributors (MIT licence), the RTPatch reader Revival uses to read Sierra's 1.1 update data. Its source is in [`vendor/rtptool/`](vendor/rtptool/) with its licence.
- [libxmp-lite](https://github.com/libxmp/libxmp) by Claudio Matsuoka and Hipolito Carraro Jr (MIT licence), compiled into Revival to play its own music. Its source is in [`vendor/libxmp-lite/`](vendor/libxmp-lite/) with its licence.
- The music, "Stranglehold" by Jeroen Tel (WAVE), [maniacsofnoise.com](https://www.maniacsofnoise.com/), is used with his written permission. It is his, not covered by Revival's MIT licence, and not in this repository: it is added when a release is built.
- The [Internet Archive](https://archive.org/details/CSTORM11_EXE), which keeps Sierra's 1.1 update file available. Revival downloads it from there only when you ask for the update.
- The icon is [Missile mech](https://game-icons.net/1x1/lorc/missile-mech.html) by Lorc from [game-icons.net](https://game-icons.net), under [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/), recoloured green on a dark tile. The banner on the main screen is [Space Backgrounds 3](https://opengameart.org/content/space-backgrounds-3) by Rawdanitsu, released under CC0, darkened and tinted green. [`tools/make-art.sh`](tools/make-art.sh) builds both from [`resources/art/`](resources/art/).
- The [GOG forum](https://www.gog.com/forum/missionforce_cyberstorm/screen_resolution_options) and [DxWnd](https://sourceforge.net/projects/dxwnd/) communities, and the [CyberStorm Museum](https://github.com/TeamCorgo/The-CyberStorm-Museum), for the resolution behaviour and the game's own help text. The CyberStorm Museum manual choice opens the Museum's [web copy of the manual](https://opencyberstorm.net/original/help/).
- Playing as the Cybrids started with other people's work:
  - [supeab](https://github.com/netstrider-canada/missionforce-cyberstorm-revival/issues/2) suggested it and pointed me to the fan notes. Thank you!
  - [The CyberStorm Museum](https://github.com/TeamCorgo/The-CyberStorm-Museum) keeps this game's history alive and hosts those notes. [LeadProphet](https://github.com/LeadProphet) is the one who preserved them.
  - Crow! wrote the notes in 2007, on hex editing a saved Herc into a Cybrid, building on Seraphim's study of the Cybrid models. With borg_down and siopaomanX of The Junkyard forums they also made the fan "v1.2" patch.
  - What I used: Crow!'s notes told me the number the game gives each Cybrid, how a saved Herc is laid out, and which screens crashed.
  - What Revival did on its own: the crash fixes, Cybrids in the game's own shop, the "destroy one first" rule, the parts lock and the Settings choices. None of the fans' files and no part of their v1.2 patch are in this project.

Revival is released under the MIT licence; see [LICENSE](LICENSE). The same credits and every licence in full are on Revival's Credits screen and in `CREDITS-AND-LICENCES.txt` in the download.

### Thanks to players

People who reported a real problem or helped make Revival better:

- [supeab](https://github.com/netstrider-canada/missionforce-cyberstorm-revival/issues/2) suggested playing as the Cybrids and pointed me to the fan notes.
- [Frazzer3494](https://github.com/netstrider-canada/missionforce-cyberstorm-revival/issues/4) reported that the European CD was refused, and sent its file list.

## AI disclosure

I am a 20+ year software engineer. Under my design and direction I used frontier AI coding models to analyze, write, and test code. AI was not used to generate any media (art, music, etc). If you would rather use a patch made without AI, I would highly suggest checking out [RBXIT](https://github.com/juanitogan/rbxit) by mj.Jernigan.
