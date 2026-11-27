#!/usr/bin/env bash
# save-test.sh - prove saving and loading through the game's own file windows end to end under
# Wine (design leg 15, tests T15a to T15d), with no person at the keyboard.
#
# Usage: DISPLAY=:96 tools/save-test.sh                         the disc (1.00)
#        DISPLAY=:96 SAVE_UPDATE=1 tools/save-test.sh           Sierra's 1.1 update (downloads it)
#        DISPLAY=:96 SAVE_GOG=<GOG folder> tools/save-test.sh   a GOG copy
#   Needs the lane prefix from `tools/wine-lane.sh setup` (disc on D:), Wine's own desktop OFF
#   (`tools/wine-lane.sh desktop off`), a 1920 x 1080 virtual screen with a window manager on
#   $DISPLAY (Xvfb plus openbox), xdotool, xwininfo, ImageMagick's import, Python with Pillow and a
#   built launcher (LAUNCHER, as for wine-lane.sh, picks another build). Refuses to run over an
#   existing Revival install, its data folder, C:\Games or C:\GOG Games.
# Why it forces the fault: on modern Windows MFC has no object for the file window, so the hook
#   behind Save and Open read address 0 (public issue #1); under Wine the lookup succeeds, so a
#   plain save passes with or without patch D2. The forced variants make the lookup fail the way
#   Windows does, by changing `mov esi,eax` after it to `xor esi,esi`, in a COPY of the installed
#   CWARSDLL.DLL swapped in for one run. The forcing bytes live only in this script; the real DLL
#   is put back after each variant and its hash checked at the end.
# Route (read from the running game on 2026-11-27): the main menu has Save Game greyed, so each run
#   starts a career (Single Player > Start Career > Normal, Enter past the briefings) to reach the
#   Herc Base, then Game > Save Game, a full path typed in Save As and Enter, then Game > Load
#   Game, the same path in Open and Enter, which shows the game's "Game loaded successfully" box.
# Checks (each prints ok or FAIL; screenshots in $SHOTS, default /tmp/revival-save-test):
#   0. T15a on the lane: the installed CWARSDLL.DLL is the pinned build for the edition (D1 + D2).
#   1. T15d: the real DLL. Save writes the .cbs file, the game keeps running, and Load opens it.
#   2. T15b: the lookup forced to fail, with D2. The same: Save writes the file, the game keeps
#      running, Load opens it.
#   3. T15c, the negative control: the lookup forced to fail on a DLL with D1 but not D2 (D2's
#      bytes put back to the originals, and the second lookup forced too). Pressing Save must
#      crash the game (the process ends, or Wine's crash window appears: on the 1.00 lane it reads
#      "The instruction at 10016f2a referenced memory at 00000000", the report's 10016f6a less 0x40). The test passes only
#      if it does: that proves check 2 exercised the real fault.
# Exit: 0 pass; 1 a check failed; 2 bad set-up. Leaves the prefix clean on a pass.
# Never edit this script while a run is executing it: bash reads a script as it goes.
set -euo pipefail
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export WINEPREFIX=${WINEPREFIX:-$HOME/games/cyberstorm/wineprefix} WINEDEBUG=${WINEDEBUG:--all}
: "${DISPLAY:?set DISPLAY to a virtual screen with a window manager, e.g. DISPLAY=:96}"
EXE=${LAUNCHER:-$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe}
C="$WINEPREFIX/drive_c"; U="$C/users/$USER"; DATA="$U/AppData/Local/CyberStormRevival"
G="$C/Games/CyberStorm"; TOML="$G/launcher.toml"; GOGDIR="$C/GOG Games/MissionForce CyberStorm"
DLL="$G/game/CWARSDLL.DLL"
WELCOME="MissionForce: CyberStorm Revival [0-9]+\\.[0-9]+\\.[0-9]+"; INSTALL="Install CyberStorm"
SHOTS=${SHOTS:-${TMPDIR:-/tmp}/revival-save-test}
M="python3 -I $CRATE/tools/fit-measure.py"
SOURCE=disc; [ "${SAVE_UPDATE:-0}" = 1 ] && SOURCE=update; [ -n "${SAVE_GOG:-}" ] && SOURCE=gog
# The patched DLL each edition must install (tests/install_pure.rs, recorded 2026-11-27).
DLL_100="5fbb78fd5a1218ead84e70d59be530151e2a617bc92c421d6616e2acffd40a25"
DLL_110="9333789746a9216bdc4a9c9eddc8027f0b762268b94b3069ebb581b374d7390f"
work=$(mktemp -d)
cleanup() { [ -f "$work/real.dll" ] && [ -d "$G/game" ] && cp "$work/real.dll" "$DLL"; rm -rf "$work"; }
trap cleanup EXIT
fail=0
ok()  { echo "   ok   $1"; }
bad() { echo "   FAIL $1"; fail=1; }
# pause N: wait N seconds (bash's sleep can return at once on some Linux hosts).
pause() { python3 -c "import time; time.sleep($1)"; }
# Wait up to $1 seconds for the command in $2.. to succeed.
wait_for() {
  local secs=$1; shift
  for _ in $(seq "$secs"); do "$@" >/dev/null 2>&1 && return 0; pause 1; done
  return 1
}
has() { xdotool search --name "^$1\$" >/dev/null 2>&1; }
# Focus the window titled exactly $1 (waiting up to 60 s for it), then press keys $2...
keys() {
  local title=$1; shift
  wait_for 60 has "$title" || { echo "no window titled $title"; return 1; }
  xdotool search --name "^$title\$" | tail -1 | xargs -I{} xdotool windowactivate --sync {} 2>/dev/null || true
  pause 0.5
  [ $# -eq 0 ] || xdotool key --delay 250 "$@"
  pause 1
}
stop() { wineserver -k 2>/dev/null || true; pause 1; }
shot() { import -window root "$SHOTS/save-$1.png" 2>/dev/null || true; }
S() { echo "$SHOTS/save-$1.png"; }
sha() { sha256sum "$1" | cut -d' ' -f1; }
running() { [ -n "${GPID:-}" ] && kill -0 "$GPID" 2>/dev/null; }
# crashwin: Wine's crash window is up ("Application Error - <path>\CSTORM.exe", reading "The
#   instruction at <address> referenced memory at 00000000"; older Wine titles it Program Error).
crashwin() { xdotool search --name '^(Application|Program) Error' >/dev/null 2>&1; }
restart() { stop; bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1; wait_for 60 has "$WELCOME"; pause 3; }
# play: press Play and wait for the game's window; sets GPID and GWIN.
play() {
  keys "$WELCOME" alt+p
  GPID=""; for _ in $(seq 30); do GPID=$(pgrep -f -i '^([a-z]:\\.*)?cstorm\.exe' | head -1 || true); [ -n "$GPID" ] && break; pause 1; done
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
# menu ITEM_Y: Game menu, then the item ITEM_Y pixels below the window's top (Save Game 30, Load
#   Game 47; measured at 1920 x 1080 with openbox, 2026-11-27).
menu() { click $((WX + 24)) $((WY + 9)); pause 1.5; click $((WX + 58)) $((WY + $1)); pause 2; }
# loaded NAME: shot NAME shows the game's teal "Game loaded successfully" box near the centre.
loaded() {
  python3 -I -c "
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert('RGB'); w, h = im.size
box = im.crop((w // 2 - 300, h // 2 - 150, w // 2 + 300, h // 2 + 150))
print(sum(1 for p in box.getdata() if p == (0, 128, 128)))" "$(S "$1")"
}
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
# at VA: the address for this edition (1.10 and GOG addresses; the 1.00 DLL is 0x40 lower).
at() { printf '%x' $(( $1 - SHIFT )); }
# to_base: from the main menu, start a career and press Enter past the briefings to the Herc Base.
to_base() {
  geom "$1-menu"
  clickb 75 341; pause 4      # Single Player
  clickb 75 381; pause 4      # Start Career
  clickb 60 381; pause 20     # Normal
  for _ in 1 2 3 4 5; do focus_game; xdotool key Return; pause 8; done
  geom "$1-base"
}
# variant NAME CBS EXPECT: play with the DLL now in place, reach the base and save to CBS (a name
#   in the game folder); EXPECT is "works" (the file is written, the game runs, Load opens it) or
#   "crash" (pressing Save ends the game or brings up Wine's crash window).
variant() {
  local name=$1 cbs=$2 expect=$3 win="C:\\Games\\CyberStorm\\game\\$2"
  restart; play; pause 55
  running || { bad "$name: the game did not start"; return; }
  to_base "$name"
  menu 30
  if ! wait_for 15 has "Save As"; then
    shot "$name-nosave"; bad "$name: no Save As window from Game > Save Game; $(S "$name-nosave")"; return
  fi
  keys "Save As"; xdotool type --delay 40 "$win"; pause 0.5; xdotool key Return
  if [ "$expect" = crash ]; then
    local gone=0 cw=0
    for _ in $(seq 20); do
      running || { gone=1; break; }
      crashwin && { cw=1; break; }
      pause 1
    done
    pause 2; shot "$name-after-save"
    if [ $gone = 1 ] || [ $cw = 1 ]; then
      ok "$name: pressing Save crashed the game ($([ $gone = 1 ] && echo "the process ended" || echo "Wine's crash window, Application Error")); $(S "$name-after-save")"
    else
      bad "$name: pressing Save did not crash the game, so the forced lookup did not reach the fault; $(S "$name-after-save")"
    fi
    stop; return
  fi
  pause 6; shot "$name-saved"
  local f; f=$(find "$G/game" -maxdepth 1 -iname "$cbs" | head -1)
  [ -n "$f" ] && [ -s "$f" ] && ok "$name: Save wrote $(basename "$f") ($(stat -c %s "$f") bytes)" || bad "$name: no $cbs in the game folder after Save; $(S "$name-saved")"
  running && ! crashwin && ok "$name: the game is still running after Save" || bad "$name: the game ended after Save; $(S "$name-saved")"
  menu 47
  if wait_for 15 has "Open"; then
    keys "Open"; xdotool type --delay 40 "$win"; pause 0.5; xdotool key Return; pause 10; shot "$name-loaded"
    local n; n=$(loaded "$name-loaded")
    running && [ "$n" -ge 20000 ] && ok "$name: Load opened it (the game's loaded box, $n pixels)" \
      || bad "$name: no loaded box after Load ($n pixels; running: $(running && echo yes || echo no)); $(S "$name-loaded")"
  else
    shot "$name-noopen"; bad "$name: no Open window from Game > Load Game; $(S "$name-noopen")"
  fi
  stop
}

echo "== 0. set-up ($SOURCE)"
[ -f "$EXE" ] || { echo "no launcher at $EXE; build it first"; exit 2; }
python3 -c 'import PIL' 2>/dev/null || { echo "Python's Pillow is needed to read the screenshots"; exit 2; }
for t in xdotool xwininfo import; do command -v $t >/dev/null || { echo "$t is needed"; exit 2; }; done
geo=$(xdotool getdisplaygeometry); [ "$geo" = "1920 1080" ] || { echo "the screen is $geo; this test needs 1920 x 1080"; exit 2; }
[ ! -e "$DATA" ] || { echo "Revival's data folder is already in the prefix; run Uninstall or move it aside first"; exit 2; }
[ ! -e "$C/Games" ] && [ ! -e "$C/GOG Games" ] || { echo "C:\\Games or C:\\GOG Games already exists in the prefix; remove it first"; exit 2; }
if [ "$SOURCE" = gog ]; then
  [ -f "$SAVE_GOG/CSTORM.EXE" ] || { echo "no CSTORM.EXE in $SAVE_GOG"; exit 2; }
  stop; mkdir -p "$GOGDIR"; cp -a "$SAVE_GOG/." "$GOGDIR/"
  wine reg add 'HKLM\SOFTWARE\GOG.com\Games\2099484877' /v path /d 'C:\GOG Games\MissionForce CyberStorm' /f /reg:32 >/dev/null 2>&1
fi
mkdir -p "$SHOTS"
export LAUNCHER="$EXE"
restart
keys "$WELCOME" alt+i; keys "$INSTALL" Return
pause 1; xdotool key ctrl+a; xdotool type --delay 30 'C:\Games\CyberStorm'
case $SOURCE in
  update|gog) pause 1; xdotool key Return; pause 1.5; xdotool key alt+i ;;          # Yes is the default; GOG asks nothing
  *)          pause 1; xdotool key Return; pause 1.5; xdotool key Up; pause 0.5; xdotool key alt+i ;;  # No
esac
wait_for 300 test -f "$TOML" && ok "installed" || { bad "the install did not finish"; stop; exit 1; }
want=$(case $SOURCE in update) echo 1.10a-en ;; gog) echo gog-1.1-en ;; *) echo 1.00a-en ;; esac)
grep -q "^edition = \"$want\"" "$TOML" && ok "edition $want" || { bad "edition is not $want"; stop; exit 1; }
pause 3; keys "$INSTALL" Escape
if [ "$SOURCE" = disc ]; then SHIFT=$((0x40)); PIN=$DLL_100; else SHIFT=0; PIN=$DLL_110; fi
[ "$(sha "$DLL")" = "$PIN" ] && ok "T15a: CWARSDLL.DLL is the pinned build with D1 and D2 (${PIN:0:12}...)" || bad "T15a: CWARSDLL.DLL is $(sha "$DLL"), expected $PIN"
cp "$DLL" "$work/real.dll"

echo "== 1. T15d: save and load with the real DLL"
variant t15d T15D.CBS works

echo "== 2. T15b: the lookup forced to fail, with D2"
cp "$work/real.dll" "$work/forced-d2.dll"
vabytes "$work/forced-d2.dll" "$(at 0x10016f25)" "8b f0" "33 f6" || { bad "T15b: could not force the lookup"; exit 1; }
cp "$work/forced-d2.dll" "$DLL"
variant t15b T15B.CBS works
cp "$work/real.dll" "$DLL"

echo "== 3. T15c (negative control): the lookup forced to fail, D1 only"
cp "$work/real.dll" "$work/forced-d1.dll"
vabytes "$work/forced-d1.dll" "$(at 0x10016f39)" "74 5f" "74 0f" \
  && vabytes "$work/forced-d1.dll" "$(at 0x10016f42)" "8b e8 eb d9 90 90 90 90" "50 e8 c9 30 00 00 8b f0" \
  && vabytes "$work/forced-d1.dll" "$(at 0x10016f25)" "8b f0" "33 f6" \
  && vabytes "$work/forced-d1.dll" "$(at 0x10016f48)" "8b f0" "33 f6" || { bad "T15c: could not build the D1-only forced DLL"; exit 1; }
cp "$work/forced-d1.dll" "$DLL"
variant t15c T15C.CBS crash
cp "$work/real.dll" "$DLL"
[ "$(sha "$DLL")" = "$PIN" ] && ok "the real DLL is back in place" || bad "the game folder's DLL is not the real one after the variants"

stop
if [ $fail -eq 0 ]; then
  rm -rf "$C/Games" "$DATA" "$U/Desktop/MissionForce CyberStorm Revival.lnk" "$C/GOG Games"
  [ "$SOURCE" = gog ] && { wine reg delete 'HKLM\SOFTWARE\GOG.com' /f /reg:32 >/dev/null 2>&1 || true; wineserver -k 2>/dev/null || true; }
fi
[ $fail -eq 0 ] && echo "save-test: pass" || echo "save-test: FAILED"
exit $fail
