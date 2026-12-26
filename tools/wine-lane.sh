#!/usr/bin/env bash
# wine-lane.sh - run the launcher and the game under Wine on a Linux host, on a virtual screen,
# with a folder copy of the disc showing as CD drive D:. Used to test end to end without a
# Windows machine (the unpatched game fails under Wine exactly as on Windows 10/11, with
# "GFXCDSSurface::create: Failed to create a surface", so a pass here means something).
#
# Usage:
#   tools/wine-lane.sh setup [disc-copy-dir]   make the prefix, the disc image and drive D: (default
#                                              disc copy: $CYBERSTORM_GAME_DIR/cd-pristine)
#   tools/wine-lane.sh start                   start the virtual screen and the launcher
#   tools/wine-lane.sh game [exe]              start the installed game directly (no launcher); with
#                                              an exe (e.g. examples/patch_exe output), copy it over
#                                              the installed CSTORM.exe first (the launcher's own
#                                              copy is kept once as CSTORM.exe.lane-backup)
#   tools/wine-lane.sh shot <name>             screenshot the whole screen to $SHOTS/<name>.png
#   tools/wine-lane.sh desktop on|off          run every program inside Wine's own desktop (a
#                                              Windows-style taskbar, title bars and minimise) or
#                                              not; stops the prefix first, since Wine reads it
#                                              only when it starts
#   tools/wine-lane.sh stop                    stop every Wine process in the prefix
# Remove end to end (install, shortcut, report, save, Remove, nothing left): tools/remove-test.sh.
# With INSTALL_EXE=<an earlier build> it installs with that build and removes with this one.
# Sierra's 1.1 update and the GOG source end to end: tools/update-test.sh.
# The step-by-step Install screen's paths (every exit, Back, Enter and Esc while installing,
# nothing found, an unknown GOG copy): tools/install-flow-test.sh.
# The launcher music (no device, on/off remembered, the link, quiet while the game runs, removed
# by Uninstall): tools/music-test.sh. The Credits screen (Esc, Enter, music carries on):
# tools/credits-test.sh.
# Settings end to end (Save rebuilds the game folder, Cancel changes nothing, Play starts the real
# game): tools/settings-test.sh.
# The fit zoom on every kind of screen (full screen at five sizes, a window resized, smoothed, a
# movie during a resize; FIT_UPDATE=1 for Sierra's 1.1 update, FIT_GOG=<folder> for GOG):
# tools/fit-test.sh.
# Revival's own update (the check off by default, an update from a release folder swapped in and
# restarted, the game rebuilt, a wrong hash list and a read-only folder refused): tools/self-update-test.sh.
# Saving and loading through the game's own Save As and Open windows, with the Windows fault forced
# in a copy of CWARSDLL.DLL and a control that must crash without patch D2 (SAVE_UPDATE=1 for
# Sierra's 1.1 update, SAVE_GOG=<folder> for GOG): tools/save-test.sh.
# Every window the game's menu bar opens: About, Prefs (pages, OK, Cancel), the Save window's
# Cancel, replace, New Folder and change folder, Save and Load Herc Configuration, with the Windows
# fault forced and a control, and what Help > Contents and Get Help do (DIALOGS_UPDATE=1,
# DIALOGS_GOG=<folder>): tools/dialogs-test.sh. Shared steps for both: tools/lane-lib.sh.
# Screenshots for a UI review of Install's last page, Welcome with an offer and Settings at one
# display scale (run at 96 and 144): tools/review-shots.sh.
# Never edit a lane test while a full run is executing it: bash reads a script as it goes.
# Drive it with xdotool on $DISPLAY (default :99), with openbox running there: the lanes need a window manager.
#
# Environment (defaults): CYBERSTORM_GAME_DIR=$HOME/games/cyberstorm, WINEPREFIX=$CYBERSTORM_GAME_DIR/wineprefix,
# SHOTS=$CYBERSTORM_GAME_DIR/shots, REVIVAL_RUN_DIR=a new folder from mktemp (the Wine logs
# wine-lane.log and wine-lane-game.log go there; a lane passes its own, see tools/game-dir.sh),
# LAUNCHER=target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe, DISPLAY=:99,
# SCREEN=1920x1080x24 (the virtual screen's size when this script starts it; use another DISPLAY,
# e.g. DISPLAY=:98 SCREEN=3840x2160x24, for a second size), GAME=the launcher's default install.
# Needs: wine, wine32:i386, wine64, xvfb, openbox, xdotool, imagemagick, xorriso, python3.
#
# Traps found setting it up (2026-11-17, Wine 9.0):
# - Marking a drive "cdrom" in HKLM\Software\Wine\Drives is ignored; a drive is a CD only when it
#   has a device link (x::). So D: points at the folder and D:: at an ISO built from it.
# - Wine does not read the volume label from an ISO file, so the label is empty; the launcher
#   still finds the disc by its CSTORM\CSTORM.exe.
# - A disc image has no audio tracks, so the install logs that the music could not be read.
# - Changing drives needs `wineserver -k` before the next start.
# - Extra drive letters: E: (and others Wine's mount manager owns, e.g. e:: -> /dev/sr0) are
#   deleted at the next wineserver start; M: survives. Start a game on it with
#   `wine start /d 'M:\' 'M:\CSTORM.exe'` (`cmd /c "m: & ..."` does not see the new drive).
# - A disk-space control without a real small disk (2026-11-17, for patch P6): mount a tmpfs
#   (sudo mount -t tmpfs -o size=<bytes>,uid=$(id -u) x <dir>; tmpfs uses memory only for what is
#   written), copy the game onto it, link it as M:. Size it so the free space is under 30 MB (the
#   game must warn) or exactly 4 GiB + 10 MiB (the unfixed 32-bit sum wraps to 10 MiB and warns
#   falsely; the fixed game must not). Unmount and delete the M: link afterwards.
# - Minimise and restore must be tested with `desktop on` (2026-11-18). Under a Linux window
#   manager (openbox) the game ignores every click after a restore, with or without our patches,
#   while Wine's own desktop (title-bar minimise, restore from its taskbar) behaves like Windows
#   and clicks work. Its title bar is about 22 px tall, so screen positions shift by that much.
# - Screenshots of Revival's screens for a person to judge: use `desktop on` too (Windows-style
#   frames, and keys reach each new dialog). Under openbox a dialog that opens after another one
#   closes may not get the keyboard, so Enter or Alt+letter goes nowhere (2026-11-18).
# - Music needs a sound device or WINMX.DLL refuses to play (waveOutOpen fails). Give Wine a silent
#   one for a single run: a folder holding .asoundrc with "pcm.!default { type null }", and start
#   the game with HOME pointed at it. Tracks then "play" in about a second, so the game's choice
#   of the next track shows quickly; watch which game\Music\TrackNN.ogg the process has open in
#   /proc/<pid>/fd. In battle the game picks a random track from 2 to 4 every 15 s once the last
#   one has ended; the main menu plays none (2026-11-18).
# - A game started by this script runs as plain "CSTORM.exe" (no drive letter in its command
#   line), while Revival starts it with its full path: match both, pgrep -f -i
#   '^([a-z]:\\.*)?cstorm\.exe'. Never pkill a pattern your own shell's command line contains.
# - The game's popup menu opens on the M key in a battle (scan code 0x32), at the cursor; the
#   right mouse button does not open it.
# - GOG's registry value must be written as GOG's 32-bit installer writes it: `wine reg add
#   'HKLM\SOFTWARE\GOG.com\Games\2099484877' ... /reg:32`. A plain `wine reg add` of the
#   WOW6432Node path lands one level too deep (Wow6432Node\WOW6432Node) and Revival, a 64-bit
#   program, never sees it (2026-11-18).
# - In Wine's own desktop, keys sometimes stop reaching a message box or dialog after a mouse
#   click elsewhere; click its button instead (find the box with `import -window root png:- |
#   convert - -crop 1920x1056+0+0 +repage -fuzz 3% -trim info:`, which prints its offset). Under
#   openbox, windowactivate then keys is reliable, which is why the scripted tests use it.
# - In Wine's own desktop a mouse click on a dialog button often does nothing either (2026-11-19,
#   the step-by-step Install): drive screens with `desktop off` under openbox and shoot them with
#   a window crop (`import -window root -crop` from `xdotool getwindowgeometry`); keep `desktop
#   on` for the few Windows-look shots where a click or two is enough.
# - Wine reads its drive links (dosdevices/d:) only when the prefix starts: moving them while
#   Revival runs changes nothing until `wineserver -k`. GOG's registry value, by contrast, is read
#   afresh on every Look again, which install-flow-test.sh uses.
# - The Xvfb this script starts can vanish between sessions; `start` brings it back, but openbox
#   must be started again by hand (`setsid openbox &`), or keys stop reaching dialogs.
# - The game's file dialogs remember the last folder used and the game writes CSTORM.SET into its
#   current folder, so after a load from QSTART a save and a CSTORM.SET can land in QSTART.
# - To see what Revival actually plays, use ALSA's file device instead of the null one:
#   `pcm.!default { type file slave.pcm "null" file "/some/out.raw" format "raw" }` writes every
#   sample played to that file (16-bit stereo). It is written in chunks, so wait for it to grow
#   rather than timing one short window (tools/music-test.sh, 2026-11-19).
# - No browser opens on the lane, so Project page and links look dead. To check which address a
#   click opens, point Wine's browser at a recording script:
#   `wine reg add 'HKCU\Software\Wine\WineBrowser' /v Browsers /d /path/record.sh /f`, where the
#   script appends "$@" to a file; delete the value afterwards (2026-11-19).
# - Starting the lane with another HOME (for an .asoundrc) without exporting WINEPREFIX (or
#   CYBERSTORM_GAME_DIR, which tools/game-dir.sh exports for every lane that sources it) first makes
#   this script default to $HOME/games/cyberstorm/wineprefix under THAT home: a second, fresh Wine
#   setup (1.3 GB) whose Revival `wineserver -k` never stops, and which the lane tests' "Revival
#   still running" checks then see. Always `export WINEPREFIX=...` before `HOME=... start`
#   (2026-11-19).
# - In a `set -o pipefail` script, `... | grep -q` fails the whole pipe when grep stops reading
#   early (the writer gets SIGPIPE): count with python or `grep -c` instead.
# The game copy: set CYBERSTORM_GAME_DIR (default $HOME/games/cyberstorm) once to the folder
# holding it; every default path here comes from it (tools/game-dir.sh lists the layout and the
# variables that still override it).
set -euo pipefail
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=game-dir.sh
source "$(dirname "${BASH_SOURCE[0]}")/game-dir.sh"
export WINEDEBUG=${WINEDEBUG:--all} DISPLAY=${DISPLAY:-:99}
SHOTS=${SHOTS:-$GAME_SHOTS}
SCREEN=${SCREEN:-1920x1080x24}
GAME=${GAME:-$WINEPREFIX/drive_c/users/$USER/AppData/Local/CyberStorm/game}
# Start the virtual screen on $DISPLAY unless one is already serving it.
xvfb() {
  [ -e "/tmp/.X11-unix/X${DISPLAY#:}" ] || (Xvfb "$DISPLAY" -screen 0 "$SCREEN" -nolisten tcp >/dev/null 2>&1 &)
  python3 -c "import time; time.sleep(1)"   # bash sleep can return at once on some hosts
}
LAUNCHER=${LAUNCHER:-$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe}
RUN="$WINEPREFIX/../launcher"

case "${1:-}" in
  setup)
    [ -n "${2:-}" ] || game_copy_ready disc || exit 2
    # pwd -P: the real folder, so a disc copy reached through a symlink still goes into the image
    # (xorriso would store the link itself) and D: points at the files.
    disc=$(cd "${2:-$GAME_DISC}" && pwd -P)
    [ -f "$disc/CSTORM/CSTORM.exe" ] || { echo "no CSTORM/CSTORM.exe in $disc"; exit 2; }
    xvfb
    WINEARCH=win64 timeout 300 wineboot -i >/dev/null 2>&1
    timeout 60 wine reg add 'HKCU\Software\Wine' /v Version /d win10 /f >/dev/null 2>&1
    iso="$WINEPREFIX/../cyberstorm1.iso"
    [ -f "$iso" ] || xorriso -as mkisofs -quiet -V CYBERSTORM1 -J -r -o "$iso" "$disc"
    ln -sfn "$disc" "$WINEPREFIX/dosdevices/d:"
    ln -sfn "$(cd "$(dirname "$iso")" && pwd)/$(basename "$iso")" "$WINEPREFIX/dosdevices/d::"
    wineserver -k || true
    echo "prefix ready: D: is the disc copy"
    ;;
  start)
    xvfb; mkdir -p "$RUN" "$SHOTS"; cp "$LAUNCHER" "$RUN/CyberStormRevival.exe"
    revival_run_dir
    (cd "$RUN" && setsid nohup wine CyberStormRevival.exe >"$REVIVAL_RUN_DIR/wine-lane.log" 2>&1 &)
    echo "launcher started on $DISPLAY (log: $REVIVAL_RUN_DIR/wine-lane.log)"
    ;;
  game)
    [ -f "$GAME/CSTORM.exe" ] || { echo "no installed game in $GAME (run the launcher's install first)"; exit 2; }
    if [ -n "${2:-}" ]; then
      [ -f "$GAME/CSTORM.exe.lane-backup" ] || cp "$GAME/CSTORM.exe" "$GAME/CSTORM.exe.lane-backup"
      cp "$2" "$GAME/CSTORM.exe"
    fi
    xvfb; mkdir -p "$SHOTS"
    revival_run_dir
    (cd "$GAME" && setsid nohup wine CSTORM.exe >"$REVIVAL_RUN_DIR/wine-lane-game.log" 2>&1 &)
    echo "game started on $DISPLAY ($(sha256sum "$GAME/CSTORM.exe" | cut -c1-12); log: $REVIVAL_RUN_DIR/wine-lane-game.log)"
    ;;
  shot)
    mkdir -p "$SHOTS"; import -window root "$SHOTS/${2:?name}.png"; echo "$SHOTS/$2.png"
    ;;
  desktop)
    wineserver -k || true; python3 -c "import time; time.sleep(2)"
    case "${2:-}" in
      on)  wine reg add 'HKCU\Software\Wine\Explorer' /v Desktop /d Default /f >/dev/null
           wine reg add 'HKCU\Software\Wine\Explorer\Desktops' /v Default /d "${SCREEN%x*}" /f >/dev/null ;;
      off) wine reg delete 'HKCU\Software\Wine\Explorer' /v Desktop /f >/dev/null 2>&1 || true ;;
      *)   echo "usage: desktop on|off"; exit 2 ;;
    esac
    wineserver -k || true
    echo "Wine desktop $2 (takes effect at the next start)"
    ;;
  stop)
    wineserver -k || true
    ;;
  *)
    sed -n '2,/^# Needs:/p' "$0"; exit 2
    ;;
esac
