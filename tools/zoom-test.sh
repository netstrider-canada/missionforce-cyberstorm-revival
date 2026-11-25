#!/usr/bin/env bash
# zoom-test.sh - prove picture scale on every kind of screen (design leg 11, tests T11a, T11b,
# T11e, T11h) end to end under Wine, with no person at the keyboard, by measuring screenshots:
# the box around everything the game drew that is not black.
#
# Usage: DISPLAY=:96 tools/zoom-test.sh
#        DISPLAY=:96 ZOOM_UPDATE=1 tools/zoom-test.sh   (install with Sierra's 1.1 update, which
#        has its own hand-written mouse patch P8; downloads it from the Internet Archive)
#   Needs the lane prefix from `tools/wine-lane.sh setup` (disc on D:), Wine's own desktop OFF
#   (`tools/wine-lane.sh desktop off`), a 1920 x 1080 virtual screen with a window manager on
#   $DISPLAY (Xvfb plus openbox), xdotool, ImageMagick's import, Python with Pillow, and a built
#   launcher. Refuses to run over an existing Revival install, its data folder or C:\Games.
#   The click positions are the game's own controls at zoom 2 on that screen (the menu rows at
#   x = 470, y = 766 + 40 n), so the screen size is checked first.
# Checks (each prints ok or FAIL; screenshots are kept in $SHOTS, default /tmp/revival-zoom-test):
#   1. Install from the disc.
#   2. Zoom 2, full screen (T11b): the intro fills the zoomed frame, about 1280 x 960 from (320, 84),
#      four times its own 320 x 240 (the maintainer, 2026-11-24); the main menu about 1280 x 960 and centred; a click on "Single Player" at its
#      zoomed spot changes the screen; "Quick Encounter" then "Begin Play" reach a battle that
#      fills the screen; leaving the battle (Battle > Leave Battle, Yes) returns to a centred screen with black
#      margins, nothing of the battle left beside it (T11e).
#   3. Zoom 1, full screen (T11a): the main menu is 640 x 480 and centred, as the 1996 game drew it.
#   4. Zoom 2 in a window (T11h): the window is too small for a zoomed picture, so the menu is
#      drawn 1:1, whole, not clipped.
# Exit: 0 pass; 1 a check failed; 2 bad set-up. Leaves the prefix clean on a pass.
set -euo pipefail
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export WINEPREFIX=${WINEPREFIX:-$HOME/games/cyberstorm/wineprefix} WINEDEBUG=${WINEDEBUG:--all}
: "${DISPLAY:?set DISPLAY to a virtual screen with a window manager, e.g. DISPLAY=:96}"
EXE="$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe"
C="$WINEPREFIX/drive_c"; U="$C/users/$USER"; DATA="$U/AppData/Local/CyberStormRevival"
G="$C/Games/CyberStorm"; TOML="$G/launcher.toml"
WELCOME="MissionForce: CyberStorm Revival [0-9]+\\.[0-9]+\\.[0-9]+"; INSTALL="Install CyberStorm"; SETTINGS="Game settings"
SHOTS=${SHOTS:-${TMPDIR:-/tmp}/revival-zoom-test}
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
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
shot() { import -window root "$SHOTS/zoom-$1.png" 2>/dev/null; }
# box NAME: "x0 y0 w h" of every non-black pixel below the game's menu bar (y >= 48) in shot NAME.
cat > "$work/box.py" <<'PY'
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert("L"); w, h = im.size; px = im.load()
xs = [x for y in range(48, h - 2, 2) for x in range(2, w - 2, 2) if px[x, y] > 24]
ys = [y for y in range(48, h - 2, 2) for x in range(2, w - 2, 2) if px[x, y] > 24]
print(f"{min(xs)} {min(ys)} {max(xs) - min(xs)} {max(ys) - min(ys)}" if xs else "0 0 0 0")
PY
box() { python3 -I "$work/box.py" "$SHOTS/zoom-$1.png"; }
# near A B TOL: |A - B| <= TOL
near() { [ $(( $1 > $2 ? $1 - $2 : $2 - $1 )) -le "$3" ]; }
# changed A B: the two shots differ in more than 5 % of their pixels.
changed() {
  python3 -I -c 'import sys; from PIL import Image, ImageChops
a = Image.open(sys.argv[1]).convert("L"); b = Image.open(sys.argv[2]).convert("L")
d = ImageChops.difference(a, b).point(lambda v: 255 if v > 24 else 0)
sys.exit(0 if sum(1 for v in d.getdata() if v) > 0.05 * a.size[0] * a.size[1] else 1)' "$SHOTS/zoom-$1.png" "$SHOTS/zoom-$2.png"
}
# margins NAME: columns 2..300 and 1620..1916 below the menu bar are black (no stale pixels).
margins() {
  python3 -I -c 'import sys; from PIL import Image
im = Image.open(sys.argv[1]).convert("L"); w, h = im.size; px = im.load()
lit = [1 for y in range(50, h - 4, 3) for x in list(range(2, 300, 3)) + list(range(w - 300, w - 4, 3)) if px[x, y] > 24]
sys.exit(0 if not lit else 1)' "$SHOTS/zoom-$1.png"
}
# settings ZOOM_KEY MODE_KEY: open Settings, pick the zoom row (Up = 1, Down = 2 on this screen)
# and the screen mode (alt+f full screen, alt+w window), then Save and wait for the rebuild.
settings() {
  keys "$WELCOME" alt+s
  wait_for 20 has "$SETTINGS" || { bad "no Settings window"; return 1; }
  keys "$SETTINGS" alt+z "$1" "$2" alt+s
  wait_for 120 bash -c "! xdotool search --name '^$SETTINGS\$' >/dev/null 2>&1"
}
# play: press Play and wait for the game's window; sets GPID.
play() {
  keys "$WELCOME" alt+p
  GPID=""; for _ in $(seq 30); do GPID=$(pgrep -f -i 'CSTORM\.exe' | head -1 || true); [ -n "$GPID" ] && break; pause 1; done
  wait_for 30 bash -c "xdotool search --onlyvisible --pid '${GPID:-0}' >/dev/null 2>&1"
}
# focus_game: bring the game's window to the front without clicking in it (a click in a battle
# would order a unit to move).
focus_game() { xdotool search --onlyvisible --pid "${GPID:-0}" 2>/dev/null | head -1 | xargs -I{} xdotool windowactivate --sync {} 2>/dev/null || true; pause 0.3; }
click() { focus_game; xdotool mousemove "$1" "$2" click 1; }
# restart: stop everything and start the launcher again (Welcome back, the install kept).
restart() { stop; bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1; wait_for 60 has "$WELCOME"; pause 3; }

echo "== 0. set-up"
[ -f "$EXE" ] || { echo "no launcher at $EXE; build it first"; exit 2; }
python3 -c 'import PIL' 2>/dev/null || { echo "Python's Pillow is needed to measure the screenshots"; exit 2; }
geo=$(xdotool getdisplaygeometry); [ "$geo" = "1920 1080" ] || { echo "the screen is $geo; this test needs 1920 x 1080"; exit 2; }
[ ! -e "$DATA" ] || { echo "Revival's data folder is already in the prefix; run Uninstall or move it aside first"; exit 2; }
[ ! -e "$C/Games" ] || { echo "C:\\Games already exists in the prefix; remove it first"; exit 2; }
mkdir -p "$SHOTS"
restart

echo "== 1. install"
keys "$WELCOME" alt+i; keys "$INSTALL" Return
pause 1; xdotool key ctrl+a; xdotool type --delay 30 'C:\Games\CyberStorm'
if [ "${ZOOM_UPDATE:-0}" = 1 ]; then
  pause 1; xdotool key Return; pause 1.5; xdotool key alt+i   # the update page: Yes is the default
else
  pause 1; xdotool key Return; pause 1.5; xdotool key Up; pause 0.5; xdotool key alt+i   # No
fi
wait_for 300 test -f "$TOML" && ok "installed" || { bad "the install did not finish"; stop; exit 1; }
want=$([ "${ZOOM_UPDATE:-0}" = 1 ] && echo 1.10a-en || echo 1.00a-en)
grep -q "^edition = \"$want\"" "$TOML" && ok "edition $want" || bad "edition is not $want"
pause 3; keys "$INSTALL" Escape

echo "== 2. zoom 2, full screen"
settings Down alt+f; grep -q '^scale = 2' "$TOML" && ok "zoom 2 saved" || bad "zoom 2 was not saved"
play
pause 10; shot intro-2; read -r x y w h < <(box intro-2)
near "$w" 1280 48 && near "$h" 960 48 && near "$x" 320 16 && near "$y" 84 16 \
  && ok "the intro fills the zoomed frame: ${w} x ${h} at ($x, $y)" || bad "the intro is ${w} x ${h} at ($x, $y), expected about 1280 x 960 at (320, 84)"
pause 45; shot menu-2; read -r x y w h < <(box menu-2)
# The menu's art is not symmetric, so "centred" is checked at its left edge: (1920 - 1280) / 2.
[ "$w" -ge 1100 ] && [ "$h" -ge 860 ] && near "$x" 320 16 \
  && ok "the main menu is twice its size and centred: ${w} x ${h} at ($x, $y)" || bad "the main menu is ${w} x ${h} at ($x, $y)"
click 470 766; pause 4; shot single-2
changed menu-2 single-2 && ok "a click on Single Player at its zoomed spot opened the next menu" || bad "the click on Single Player did nothing"
click 495 884; pause 6; shot quick-2; read -r x y w h < <(box quick-2)
[ "$w" -ge 1100 ] && ok "Quick Encounter's screen is zoomed too: ${w} x ${h}" || bad "Quick Encounter's screen is ${w} x ${h}"
click 934 998; pause 25; xdotool key Return; pause 10; shot battle-2; read -r x y w h < <(box battle-2)
[ "$w" -ge 1800 ] && [ "$h" -ge 1000 ] && ok "the battle fills the screen: ${w} x ${h}" || bad "the battle is ${w} x ${h}, expected the whole screen"
# Battle > Leave Battle from the menu bar (not zoomed), then Yes in the game's question.
click 73 38; pause 1.5; click 105 178; pause 4; shot leave-2; click 817 566; pause 10; shot after-2; read -r x y w h < <(box after-2)
[ "$w" -ge 1100 ] && margins after-2 && ok "after the battle: a centred, zoomed screen with clean black margins" \
  || bad "after the battle: ${w} x ${h} at ($x, $y), or something left in the margins"
[ -n "${GPID:-}" ] && kill -0 "$GPID" 2>/dev/null && ok "the game is still running" || bad "the game ended"

echo "== 3. zoom 1, full screen"
restart; settings Up alt+f; grep -q '^scale = 1' "$TOML" && ok "zoom 1 saved" || bad "zoom 1 was not saved"
play; pause 55; shot menu-1; read -r x y w h < <(box menu-1)
[ "$w" -le 660 ] && [ "$h" -le 500 ] && near "$x" 640 16 \
  && ok "the main menu is its 1996 size and centred: ${w} x ${h} at ($x, $y)" || bad "the main menu is ${w} x ${h} at ($x, $y)"

echo "== 4. zoom 2 in a window"
restart; settings Down alt+w; grep -q '^fullscreen = false' "$TOML" && ok "window mode saved" || bad "window mode was not saved"
play; pause 55; shot menu-2w; read -r x y w h < <(box menu-2w)
# The box takes in the window's own frame, title and menu bar: 640 x 480 plus about 45 rows.
[ "$w" -ge 600 ] && [ "$w" -le 660 ] && [ "$h" -le 540 ] && ok "in a window the menu is drawn whole at 1:1: ${w} x ${h}" \
  || bad "in a window the menu is ${w} x ${h} (clipped or zoomed)"

stop
if [ $fail -eq 0 ]; then
  rm -rf "$C/Games" "$DATA" "$U/Desktop/MissionForce CyberStorm Revival.lnk"
fi
[ $fail -eq 0 ] && echo "zoom-test: pass" || echo "zoom-test: FAILED"
exit $fail
