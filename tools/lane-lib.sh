# lane-lib.sh - shared steps for the lane tests that drive the installed game through its own
# menus under Wine: install one edition with Revival, start a career to reach the
# Herc Base, open a menu-bar item, wait for a window, take a screenshot, see a crash, swap a forced
# copy of CWARSDLL.DLL in and put the real one back, and clean up.
#
# Source it from a test script after setting:
#   LANE_NAME   short name, used in screenshot file names ("$SHOTS/$LANE_NAME-<name>.png")
#   SOURCE      disc | update | gog
#   GOG_SRC     the GOG folder when SOURCE=gog
#   SHOTS       the screenshot folder (default $REVIVAL_RUN_DIR/$LANE_NAME-shots: this run's own
#               folder, see tools/game-dir.sh, so two lanes side by side never share one)
# then call lane_preflight, lane_install, and the steps below. Used by tools/save-test.sh and
# tools/dialogs-test.sh. The caller keeps `set -euo pipefail`.
#
# Needs: the lane prefix from `tools/wine-lane.sh setup` (disc on D:), Wine's own desktop OFF
# (`tools/wine-lane.sh desktop off`), a 1920 x 1080 virtual screen with a window manager on
# $DISPLAY (Xvfb plus openbox), xdotool, xwininfo, ImageMagick's import, Python with Pillow, and a
# built launcher (LAUNCHER picks another build).
#
# The game copy: set CYBERSTORM_GAME_DIR (default $HOME/games/cyberstorm) once to the folder
# holding it; every default path here comes from it (tools/game-dir.sh lists the layout and the
# variables that still override it).
#
# Screen positions (measured at 1920 x 1080 under openbox, 2026-11-27, every edition): the game's
# menu bar items sit at these x offsets from the window's left edge, y 9 from its top; a menu's
# items are 17 px apart starting 30 px below the window's top.

CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=game-dir.sh
source "$(dirname "${BASH_SOURCE[0]}")/game-dir.sh"
export WINEDEBUG=${WINEDEBUG:--all}
: "${DISPLAY:?set DISPLAY to a virtual screen with a window manager, e.g. DISPLAY=:96}"
: "${LANE_NAME:?set LANE_NAME before sourcing lane-lib.sh}"
EXE=${LAUNCHER:-$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe}
C="$WINEPREFIX/drive_c"; U="$C/users/$USER"; DATA="$U/AppData/Local/CyberStormRevival"
G="$C/Games/CyberStorm"; TOML="$G/launcher.toml"; GOGDIR="$C/GOG Games/MissionForce CyberStorm"
DLL="$G/game/CWARSDLL.DLL"
WELCOME="MissionForce: CyberStorm Revival [0-9]+\\.[0-9]+\\.[0-9]+"; INSTALL="Install CyberStorm"
revival_run_dir
SHOTS=${SHOTS:-$REVIVAL_RUN_DIR/$LANE_NAME-shots}
M="python3 -I $CRATE/tools/fit-measure.py"
SOURCE=${SOURCE:-disc}
# The patched DLL each edition must install (tests/install_pure.rs, recorded 2026-11-27).
DLL_100="5fbb78fd5a1218ead84e70d59be530151e2a617bc92c421d6616e2acffd40a25"
DLL_110="9333789746a9216bdc4a9c9eddc8027f0b762268b94b3069ebb581b374d7390f"
# Menu-bar x offsets from the game window's left edge (see the header).
MENU_GAME=24
work=$(mktemp -d)
# lane_cleanup: put the real DLL back if a forced copy is in place, and delete the work folder.
lane_cleanup() { [ -f "$work/real.dll" ] && [ -d "$G/game" ] && cp "$work/real.dll" "$DLL"; rm -rf "$work"; }
trap lane_cleanup EXIT
fail=0
ok()  { echo "   ok   $1"; }
bad() { echo "   FAIL $1"; fail=1; }
note() { echo "   note $1"; }
# pause N: wait N seconds (bash's sleep can return at once on some Linux hosts).
pause() { python3 -c "import time; time.sleep($1)"; }
# wait_for SECS CMD...: wait up to SECS seconds for CMD to succeed.
wait_for() {
  local secs=$1; shift
  for _ in $(seq "$secs"); do "$@" >/dev/null 2>&1 && return 0; pause 1; done
  return 1
}
# has TITLE: a window titled exactly TITLE (an extended regex) exists.
has() { xdotool search --name "^$1\$" >/dev/null 2>&1; }
# winid TITLE: the newest window titled exactly TITLE.
winid() { xdotool search --name "^$1\$" 2>/dev/null | tail -1; }
# keys TITLE [KEY...]: focus the window titled exactly TITLE (waiting up to 60 s), then press keys.
keys() {
  local title=$1; shift
  wait_for 60 has "$title" || { echo "no window titled $title"; return 1; }
  winid "$title" | xargs -I{} xdotool windowactivate --sync {} 2>/dev/null || true
  pause 0.5
  [ $# -eq 0 ] || xdotool key --delay 250 "$@"
  pause 1
}
stop() { wineserver -k 2>/dev/null || true; pause 1; }
S() { echo "$SHOTS/$LANE_NAME-$1.png"; }
shot() { import -window root "$(S "$1")" 2>/dev/null || true; }
# wshot NAME TITLE: shoot only the window titled TITLE (falls back to the whole screen).
wshot() {
  local id g; id=$(winid "$2")
  if [ -n "$id" ] && g=$(xdotool getwindowgeometry --shell "$id" 2>/dev/null); then
    eval "$g"; import -window root -crop "${WIDTH}x${HEIGHT}+${X}+${Y}" +repage "$(S "$1")" 2>/dev/null || shot "$1"
  else shot "$1"; fi
}
sha() { sha256sum "$1" | cut -d' ' -f1; }
running() { [ -n "${GPID:-}" ] && kill -0 "$GPID" 2>/dev/null; }
# crashwin: Wine's crash window is up ("Application Error - <path>\CSTORM.exe", reading "The
#   instruction at <address> referenced memory at 00000000"; older Wine titles it Program Error).
crashwin() { xdotool search --name '^(Application|Program) Error' >/dev/null 2>&1; }
# alive: the game is running and no crash window is up.
alive() { running && ! crashwin; }
restart() { stop; bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1; wait_for 60 has "$WELCOME"; pause 3; }
# game_pid: the game's process in THIS prefix (its environment names our WINEPREFIX), so two
#   lanes on two prefixes and two screens can run side by side.
game_pid() {
  local p
  for p in $(pgrep -f -i '^([a-z]:\\.*)?cstorm\.exe' || true); do
    tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qxF "WINEPREFIX=$WINEPREFIX" && { echo "$p"; return; }
  done
}
# play: press Play and wait for the game's window; sets GPID and GWIN.
play() {
  keys "$WELCOME" alt+p
  GPID=""; for _ in $(seq 30); do GPID=$(game_pid); [ -n "$GPID" ] && break; pause 1; done
  wait_for 30 bash -c "xdotool search --onlyvisible --pid '${GPID:-0}' >/dev/null 2>&1"
  GWIN=$(xdotool search --onlyvisible --pid "${GPID:-0}" 2>/dev/null | head -1 || true)
}
focus_game() { [ -n "${GWIN:-}" ] && xdotool windowactivate --sync "$GWIN" 2>/dev/null || true; pause 0.3; }
click() { focus_game; xdotool mousemove "$1" "$2" click 1; pause 0.3; xdotool mousemove 0 0; }
# geom NAME: shoot NAME and read the game's window WX WY and its client below the menu bar.
geom() {
  local info; info=$(xwininfo -id "$GWIN")
  WX=$(echo "$info" | awk '/Absolute upper-left X/ {print $4}'); WY=$(echo "$info" | awk '/Absolute upper-left Y/ {print $4}')
  XW=$(echo "$info" | awk '/Width:/ {print $2}'); XH=$(echo "$info" | awk '/Height:/ {print $2}')
  shot "$1"; local mh; mh=$($M menubar "$(S "$1")" "$WX" "$WY" "$XW")
  CX=$WX; CY=$((WY + mh)); CW=$XW; CH=$((XH - mh))
  read -r DX DY DW DH _ < <($M place "$CW" "$CH" 640 480)
}
# clickb BX BY: click the screen point showing pixel (BX, BY) of the game's 640 x 480 picture.
clickb() { click $((CX + DX + (2 * $1 + 1) * DW / 1280)) $((CY + DY + (2 * $2 + 1) * DH / 960)); }
# menubar MENU_X: open the menu-bar menu at x offset MENU_X (MENU_GAME, ...).
menubar() { click $((WX + $1)) $((WY + 9)); pause 1.5; }
# menuitem MENU_X ITEM_Y: open the menu at MENU_X and click the item ITEM_Y pixels below the
#   window's top (Game menu: Save Game 30, Load Game 47).
menuitem() { menubar "$1"; click $((WX + $1 + 34)) $((WY + $2)); pause 2; }
# menu ITEM_Y: the Game menu's item at ITEM_Y (kept for save-test).
menu() { menuitem "$MENU_GAME" "$1"; }
# teal NAME: the number of the game's teal (0, 128, 128) pixels near the centre of shot NAME; its
#   message boxes ("Game loaded successfully", ...) are teal.
teal() {
  python3 -I -c "
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert('RGB'); w, h = im.size
box = im.crop((w // 2 - 300, h // 2 - 150, w // 2 + 300, h // 2 + 150))
print(sum(1 for p in box.getdata() if p == (0, 128, 128)))" "$(S "$1")"
}
loaded() { teal "$@"; }
# vabytes FILE VA ORIGINAL NEW: check the bytes at virtual address VA (base 0x10000000) are
#   ORIGINAL, then write NEW there. Refuses (exit 1) on any difference.
vabytes() {
  python3 -I - "$@" <<'PY'
import struct, sys
path, va, orig, new = sys.argv[1], int(sys.argv[2], 16), bytes.fromhex(sys.argv[3]), bytes.fromhex(sys.argv[4])
d = bytearray(open(path, 'rb').read())
pe = struct.unpack_from('<I', d, 0x3c)[0]
n, opt = struct.unpack_from('<H', d, pe + 6)[0], struct.unpack_from('<H', d, pe + 20)[0]
for i in range(n):
    _, vs, rva, _, raw = struct.unpack_from('<8sIIII', d, pe + 24 + opt + 40 * i)
    r = va - 0x10000000
    if rva <= r < rva + vs:
        off = r - rva + raw
        break
else:
    sys.exit('no section holds %x' % va)
if d[off:off + len(orig)] != orig:
    sys.exit('%x: found %s, expected %s' % (va, d[off:off + len(orig)].hex(' '), orig.hex(' ')))
d[off:off + len(new)] = new
open(path, 'wb').write(d)
PY
}
# at VA: the address for this edition (1.10 and GOG addresses; the 1.00 DLL is 0x40 lower in the
#   common-dialog hook; other functions may shift differently, so check before reusing).
at() { printf '%x' $(( $1 - SHIFT )); }
# to_base NAME: from the main menu, start a career and press Enter past the briefings to the Herc
#   Base (shots NAME-menu, NAME-base). Before the Enter presses, NAME-name shows the screen that
#   follows the difficulty choice.
to_base() {
  geom "$1-menu"
  clickb 75 341; pause 4      # Single Player
  clickb 75 381; pause 4      # Start Career
  clickb 60 381; pause 20     # Normal
  shot "$1-name"
  for _ in 1 2 3 4 5; do focus_game; xdotool key Return; pause 8; done
  geom "$1-base"
}
# start_game: restart Revival, press Play and wait for the main menu (about a minute with the movie).
start_game() { restart; play; pause 55; }

# --- the forced fault in a copy of CWARSDLL.DLL ----------------------------------------------
# dll_forced_d2 OUT: a copy of the real DLL with the common-dialog hook's lookup forced to fail
#   (10016f25 `mov esi,eax` -> `xor esi,esi`), D2 left in place: the fixed path on modern Windows.
dll_forced_d2() { cp "$work/real.dll" "$1"; vabytes "$1" "$(at 0x10016f25)" "8b f0" "33 f6"; }
# dll_forced_d1 OUT: the negative control: D2's bytes put back to the originals and both lookups
#   forced, so pressing Save or Open must crash as in public issue #1.
dll_forced_d1() {
  cp "$work/real.dll" "$1"
  vabytes "$1" "$(at 0x10016f39)" "74 5f" "74 0f" \
    && vabytes "$1" "$(at 0x10016f42)" "8b e8 eb d9 90 90 90 90" "50 e8 c9 30 00 00 8b f0" \
    && vabytes "$1" "$(at 0x10016f25)" "8b f0" "33 f6" \
    && vabytes "$1" "$(at 0x10016f48)" "8b f0" "33 f6"
}
# dll_use FILE: put FILE in the game folder as CWARSDLL.DLL (stop the game first).
dll_use() { cp "$1" "$DLL"; }
# dll_restore: put the real DLL back and check its hash.
dll_restore() { cp "$work/real.dll" "$DLL"; [ "$(sha "$DLL")" = "$PIN" ]; }

# --- set-up and clean-up ---------------------------------------------------------------------
# lane_preflight: refuse (exit 2) on a bad set-up or an existing install in the prefix.
lane_preflight() {
  [ -f "$EXE" ] || { echo "no launcher at $EXE; build it first"; exit 2; }
  python3 -c 'import PIL' 2>/dev/null || { echo "Python's Pillow is needed to read the screenshots"; exit 2; }
  for t in xdotool xwininfo import; do command -v $t >/dev/null || { echo "$t is needed"; exit 2; }; done
  local geo; geo=$(xdotool getdisplaygeometry); [ "$geo" = "1920 1080" ] || { echo "the screen is $geo; this test needs 1920 x 1080"; exit 2; }
  [ ! -e "$DATA" ] || { echo "Revival's data folder is already in the prefix; run Uninstall or move it aside first"; exit 2; }
  [ ! -e "$C/Games" ] && [ ! -e "$C/GOG Games" ] || { echo "C:\\Games or C:\\GOG Games already exists in the prefix; remove it first"; exit 2; }
  if [ "$SOURCE" = gog ]; then [ -f "$GOG_SRC/CSTORM.EXE" ] || { echo "no CSTORM.EXE in $GOG_SRC"; exit 2; }; fi
  mkdir -p "$SHOTS"
}
# lane_install: install SOURCE with Revival into C:\Games\CyberStorm (GOG copied to its usual
#   folder and registered first); checks the edition and that CWARSDLL.DLL is the pinned build
#   (T15a), sets SHIFT and PIN, and keeps the real DLL as $work/real.dll. Exits 1 on failure.
lane_install() {
  if [ "$SOURCE" = gog ]; then
    stop; mkdir -p "$GOGDIR"; cp -a "$GOG_SRC/." "$GOGDIR/"
    wine reg add 'HKLM\SOFTWARE\GOG.com\Games\2099484877' /v path /d 'C:\GOG Games\MissionForce CyberStorm' /f /reg:32 >/dev/null 2>&1
  fi
  export LAUNCHER="$EXE"
  restart
  keys "$WELCOME" alt+i; keys "$INSTALL" Return
  pause 1; xdotool key ctrl+a; xdotool type --delay 30 'C:\Games\CyberStorm'
  case $SOURCE in
    update|gog) pause 1; xdotool key Return; pause 1.5; xdotool key alt+i ;;          # Yes is the default; GOG asks nothing
    *)          pause 1; xdotool key Return; pause 1.5; xdotool key Up; pause 0.5; xdotool key alt+i ;;  # No
  esac
  wait_for 300 test -f "$TOML" && ok "installed" || { bad "the install did not finish"; stop; exit 1; }
  EDITION=$(case $SOURCE in update) echo 1.10a-en ;; gog) echo gog-1.1-en ;; *) echo 1.00a-en ;; esac)
  grep -q "^edition = \"$EDITION\"" "$TOML" && ok "edition $EDITION" || { bad "edition is not $EDITION"; stop; exit 1; }
  pause 3; keys "$INSTALL" Escape
  if [ "$SOURCE" = disc ]; then SHIFT=$((0x40)); PIN=$DLL_100; else SHIFT=0; PIN=$DLL_110; fi
  [ "$(sha "$DLL")" = "$PIN" ] && ok "T15a: CWARSDLL.DLL is the pinned build with D1 and D2 (${PIN:0:12}...)" || bad "T15a: CWARSDLL.DLL is $(sha "$DLL"), expected $PIN"
  cp "$DLL" "$work/real.dll"
}
# lane_finish SUITE: stop Wine; on a pass remove the install, Revival's data, the shortcut, the GOG
#   copy and its registry value, so the prefix is clean; print the suite's verdict; exit with it.
lane_finish() {
  stop
  if [ $fail -eq 0 ]; then
    rm -rf "$C/Games" "$DATA" "$U/Desktop/MissionForce CyberStorm Revival.lnk" "$C/GOG Games"
    [ "$SOURCE" = gog ] && { wine reg delete 'HKLM\SOFTWARE\GOG.com' /f /reg:32 >/dev/null 2>&1 || true; wineserver -k 2>/dev/null || true; }
  fi
  [ $fail -eq 0 ] && echo "$1: pass" || echo "$1: FAILED"
  exit $fail
}
