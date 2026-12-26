#!/usr/bin/env bash
# fit-test.sh - prove the fit zoom (Wine-lane checks 1 to 7) end to end under
# Wine, with no person at the keyboard, by measuring screenshots against the fit arithmetic.
# (The fixed 1x/2x/3x zooms of 0.1.0 are gone; their old test with them.)
#
# Usage: DISPLAY=:96 tools/fit-test.sh                       checks 1, 3, 4, 5, 7 and 2 (from the disc)
#        DISPLAY=:96 FIT_UPDATE=1 tools/fit-test.sh          check 6 with Sierra's 1.1 update: checks 1
#                                                            and 3's first resize (downloads the update)
#        DISPLAY=:96 FIT_GOG=<GOG folder> tools/fit-test.sh  check 6 with a GOG copy: the same two
#        DISPLAY=:96 FIT_ONLY=2 tools/fit-test.sh            the install, then check 2 alone (from the
#                                                            disc; e.g. LAUNCHER=<0.2.1 exe> for the
#                                                            bar and column checks' negative control;
#                                                            FIT_SIZES="1080x1920" limits its sizes)
#   Needs the lane prefix from `tools/wine-lane.sh setup` (disc on D:), Wine's own desktop OFF
#   (`tools/wine-lane.sh desktop off`), a 1920 x 1080 virtual screen with a window manager on
#   $DISPLAY (Xvfb plus openbox), Xvfb and openbox for the other screen sizes, xdotool, wmctrl,
#   xwininfo, xprop, ImageMagick's import, Python with Pillow, i686-w64-mingw32-gcc (for
#   tools/game-window.c), and a built launcher (LAUNCHER, as
#   for wine-lane.sh, picks another build). Refuses to run over an existing Revival install, its
#   data folder, C:\Games or C:\GOG Games.
# How it measures: the game window's client is read from X (xwininfo) less the menu bar, whose
#   height is measured in the screenshot. Every expected size and position comes from
#   tools/fit-measure.py, which copies csfit_core.c's fit arithmetic (core_size, core_place, the map), and every click is a
#   game control's buffer position mapped through it. Tolerance 4 pixels.
# Checks (each prints ok or FAIL; screenshots are kept in $SHOTS, default $REVIVAL_RUN_DIR/fit-shots):
#   1. Install; full screen, sharp: the intro fills the fitted 4:3 frame; the main menu's fixed art
#      is where the fitted, centred 640 x 480 picture puts it; clicks on Single Player, Quick
#      Encounter and Begin Play at their fitted positions act; the battle fills the client (no bar
#      wider than 4 pixels); the right-click menu (M key) opens at the cursor; leaving the battle
#      gives a centred screen with clean black margins.
#   3. Window mode: the window opens at its starting size (4U x 3U, U from the work area); resized to
#      800 x 600, 1500 x 700, 700 x 1000, the smallest size the game allows and maximised, the
#      menu is fitted and centred each time and a click lands (the game sets that smallest size
#      itself, a 640 x 480 client, through WM_GETMINMAXINFO; Wine keeps it on the Windows side, not
#      in the X size hints, so tools/game-window.c asks the window, and the check requires it); a battle fills the window, after one resize it is fitted with
#      bars and a click still selects a unit, and after leaving and starting a battle again it
#      fills the window again.
#   4. Exact enlargement: with the client at exactly 1280 x 960, the menu's fixed part equals the
#      same part captured at 640 x 480, enlarged twice by nearest neighbour.
#   5. Smoothed: the main menu at full screen has the same box as sharp and more distinct colours in
#      its text; a click lands.
#   7. A movie during a resize in window mode: the intro follows the fitted rectangle.
#   2. Full screen at 1366 x 768, 2560 x 1440, 3840 x 2160, 5120 x 1440 and 1080 x 1920, each on
#      its own Xvfb (display :90 and up, started and stopped by this script): the main menu's size
#      and one click, the battle fills the client, and its bottom control bar reaches the
#      picture's right edge within 4 pixels (at 5120 x 1440 the 0.2.1 build fails
#      this, its bar ending about 530 pixels short); on the tall screen (1080 x 1920, a buffer
#      taller than the left column's 1023 rows) the left column also reaches the picture's
#      bottom within 4 pixels (the 0.2.1 build fails this, its column ending
#      about 130 pixels short).
#   6. FIT_UPDATE=1 or FIT_GOG: checks 1 and 3's first resize on that edition only.
# Exit: 0 pass; 1 a check failed; 2 bad set-up. Leaves the prefix clean on a pass.
# Never edit this script while a run is executing it: bash reads a script as it goes.
# The game copy: set CYBERSTORM_GAME_DIR (default $HOME/games/cyberstorm) once to the folder
# holding it; every default path here comes from it (tools/game-dir.sh lists the layout and the
# variables that still override it).
set -euo pipefail
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=game-dir.sh
source "$(dirname "${BASH_SOURCE[0]}")/game-dir.sh"
export WINEDEBUG=${WINEDEBUG:--all}
: "${DISPLAY:?set DISPLAY to a virtual screen with a window manager, e.g. DISPLAY=:96}"
EXE=${LAUNCHER:-$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe}
C="$WINEPREFIX/drive_c"; U="$C/users/$USER"; DATA="$U/AppData/Local/CyberStormRevival"
G="$C/Games/CyberStorm"; TOML="$G/launcher.toml"; GOGDIR="$C/GOG Games/MissionForce CyberStorm"
WELCOME="MissionForce: CyberStorm Revival [0-9]+\\.[0-9]+\\.[0-9]+"; INSTALL="Install CyberStorm"; SETTINGS="Game settings"
revival_run_dir
SHOTS=${SHOTS:-$REVIVAL_RUN_DIR/fit-shots}
M="python3 -I $CRATE/tools/fit-measure.py"
FIT_GOG=${FIT_GOG:-${CYBERSTORM_GOG:-}}; SOURCE=disc; [ "${FIT_UPDATE:-0}" = 1 ] && SOURCE=update; [ -n "${FIT_GOG:-}" ] && SOURCE=gog
ONLY=${FIT_ONLY:-}; [ -z "$ONLY" ] || [ "$ONLY" = 2 ] || { echo "FIT_ONLY takes 2 (check 2 alone)"; exit 2; }
[ -z "$ONLY" ] || [ "$SOURCE" = disc ] || { echo "FIT_ONLY=2 runs from the disc only"; exit 2; }
TOL=4
work=$(mktemp -d)
XPIDS=()
cleanup() { for p in "${XPIDS[@]}"; do kill "$p" 2>/dev/null || true; done; rm -rf "$work"; }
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
shot() { import -window root "$SHOTS/fit-$1.png" 2>/dev/null; }
S() { echo "$SHOTS/fit-$1.png"; }
# near A B: |A - B| <= TOL
near() { [ $(( $1 > $2 ? $1 - $2 : $2 - $1 )) -le "$TOL" ]; }
# settings KEYS...: open Settings, press the keys (alt+f full screen, alt+w window, alt+p smooth),
# Save, and wait for the rebuild.
settings() {
  keys "$WELCOME" alt+s
  wait_for 20 has "$SETTINGS" || { bad "no Settings window"; return 1; }
  keys "$SETTINGS" "$@" alt+s
  wait_for 120 bash -c "! xdotool search --name '^$SETTINGS\$' >/dev/null 2>&1"
}
# play: press Play and wait for the game's window; sets GPID and GWIN.
play() {
  keys "$WELCOME" alt+p
  GPID=""; for _ in $(seq 30); do GPID=$(bash "$CRATE/tools/prefix-pids.sh" '^([a-z]:\\.*)?cstorm\.exe' | head -1 || true); [ -n "$GPID" ] && break; pause 1; done
  wait_for 30 bash -c "xdotool search --onlyvisible --pid '${GPID:-0}' >/dev/null 2>&1"
  GWIN=$(xdotool search --onlyvisible --pid "${GPID:-0}" 2>/dev/null | head -1 || true)
}
# focus_game: bring the game's window to the front without clicking in it.
focus_game() { [ -n "${GWIN:-}" ] && xdotool windowactivate --sync "$GWIN" 2>/dev/null || true; pause 0.3; }
click() { focus_game; xdotool mousemove "$1" "$2" click 1; pause 0.3; xdotool mousemove 0 0; }
# restart: stop everything and start the launcher again (Welcome back, the install kept).
restart() { stop; bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1; wait_for 60 has "$WELCOME"; pause 3; }
# geom NAME: shoot NAME and read the game's client: WX WY (the X window), CX CY CW CH (the client
# below the menu bar, absolute) and XW XH (the X window's size).
geom() {
  local info; info=$(xwininfo -id "$GWIN")
  WX=$(echo "$info" | awk '/Absolute upper-left X/ {print $4}'); WY=$(echo "$info" | awk '/Absolute upper-left Y/ {print $4}')
  XW=$(echo "$info" | awk '/Width:/ {print $2}'); XH=$(echo "$info" | awk '/Height:/ {print $2}')
  shot "$1"; local mh; mh=$($M menubar "$(S "$1")" "$WX" "$WY" "$XW")
  CX=$WX; CY=$((WY + mh)); CW=$XW; CH=$((XH - mh))
}
# fit640: csfit_core.c's placement of a 640 x 480 screen in the client (hint 0 on those screens).
fit640() { read -r DX DY DW DH _ < <($M place "$CW" "$CH" 640 480); BW=640; BH=480; }
# at BX BY: the absolute screen point showing buffer pixel (BX, BY) under the current placement.
at() { echo $((CX + DX + (2 * $1 + 1) * DW / (2 * BW))) $((CY + DY + (2 * $2 + 1) * DH / (2 * BH))); }
clickb() { local x y; read -r x y < <(at "$1" "$2"); click "$x" "$y"; }
# menu_ok NAME WHAT: the main menu's fixed art in shot NAME is where the current placement puts it.
# Only the client down to the picture's bottom is measured: on a tall screen the game writes its
# hint line (e.g. "See another animation") in the black under the centred picture.
menu_ok() {
  local pl pr pt bl bb el er et ebl ebb
  read -r pl pr pt bl bb < <($M menu "$(S "$1")" "$CX" "$CY" "$CW" $((DY + DH)))
  read -r el er et ebl ebb < <($M expect "$DX" "$DY" "$DW" "$DH")
  MENU="$pl $pr $pt $bl $bb"
  if near "$pl" "$el" && near "$pr" "$er" && near "$pt" "$et" && near "$bl" "$ebl" && near "$bb" "$ebb"; then
    ok "$2: the menu is ${DW} x ${DH} at ($DX, $DY) in a ${CW} x ${CH} client (art at $pl $pr $pt $bl $bb)"
  else
    bad "$2: the menu's art is at $pl $pr $pt $bl $bb, expected $el $er $et $ebl $ebb (${DW} x ${DH} at ($DX, $DY) in ${CW} x ${CH}); $(S "$1")"
  fi
}
# left_changed A B: the menu's left part (buffer columns 0..289) differs between shots A and B.
left_changed() {
  local p; read -r p _ < <($M diff "$(S "$1")" "$(S "$2")" $((CX + DX)) $((CY + DY)) $((DW * 290 / 640)) "$DH")
  [ "$p" -ge 10 ]
}
# battle NAME: the battle in shot NAME; sets FX0 FX1 FY0 FY1 (the picture's filled edges, client
# coordinates) and HINT (rows under the picture).
battle() { read -r FX0 FX1 FY0 FY1 < <($M fill "$(S "$1")" "$CX" "$CY" "$CW" "$CH"); HINT=$((CH - 1 - FY1)); }
# fills NAME WHAT: the battle fills the client: no bar wider than TOL on the left, right or top,
# and under the picture only the hint line (at most 24 rows, measured in check 1 as HINT1).
fills() {
  battle "$1"
  if [ "$FX0" -le "$TOL" ] && [ $((CW - 1 - FX1)) -le "$TOL" ] && [ "$FY0" -le "$TOL" ] && [ "$HINT" -le 24 ]; then
    ok "$2: the battle fills the ${CW} x ${CH} client (bars $FX0, $((CW - 1 - FX1)), $FY0; hint line $HINT rows)"
  else
    bad "$2: the battle has bars: left $FX0, right $((CW - 1 - FX1)), top $FY0, under it $HINT rows; $(S "$1")"
  fi
}
# bar_reaches NAME WHAT: the battle's bottom bar in shot NAME runs to the picture's right edge
# (within TOL); uses FX0 FX1 FY0 FY1 and HINT from fills/battle, and the client's buffer rows from
# core_size.
bar_reaches() {
  local bbh; read -r _ bbh < <($M size "$CW" $((CH - HINT)))
  local be; be=$($M barend "$(S "$1")" $((CX + FX0)) $((CY + FY0)) $((FX1 + 1 - FX0)) $((FY1 + 1 - FY0)) "$bbh")
  if [ "$be" -ge 0 ] && [ $((FX1 - FX0 - be)) -le "$TOL" ]; then
    ok "$2: the bottom bar reaches the picture's right edge (last lit column $((FX0 + be)), edge $FX1)"
  else
    bad "$2: the bottom bar ends at column $((FX0 + be)), $((FX1 - FX0 - be)) pixels short of the picture's right edge $FX1; $(S "$1")"
  fi
}
# col_reaches NAME WHAT: the battle's left column in shot NAME runs to the picture's bottom (within
# TOL); uses FX0 FX1 FY0 FY1 from fills/battle (a tall battle only).
col_reaches() {
  local ce; ce=$($M colend "$(S "$1")" $((CX + FX0)) $((CY + FY0)) $((FX1 + 1 - FX0)) $((FY1 + 1 - FY0)))
  if [ "$ce" -ge 0 ] && [ $((FY1 - FY0 - ce)) -le "$TOL" ]; then
    ok "$2: the left column reaches the picture's bottom (last lit row $((FY0 + ce)), bottom $FY1)"
  else
    bad "$2: the left column ends at row $((FY0 + ce)), $((FY1 - FY0 - ce)) pixels short of the picture's bottom $FY1; $(S "$1")"
  fi
}
# start_battle PREFIX: from the main menu, Single Player, Quick Encounter, Begin Play, then Enter
# past the briefing; shots PREFIX-single, PREFIX-quick, PREFIX-battle. Uses the 640 x 480 placement.
start_battle() {
  fit640; shot "$1-menu0"
  clickb 75 341; pause 4; shot "$1-single"
  clickb 88 401; pause 6; shot "$1-quick"
  clickb 307 458; pause 25; xdotool key Return; pause 10; shot "$1-battle"
}
# leave_battle PREFIX: Battle > Leave Battle from the menu bar, Yes in the game's question box, then
# Done on the debriefing (which returns to Quick Encounter); shots PREFIX-leave, PREFIX-after.
leave_battle() {
  click $((WX + 71)) $((WY + 10)); pause 1.5; click $((WX + 103)) $((WY + 150)); pause 4; shot "$1-leave"
  local x y; read -r x y < <($M dialog "$(S "$1-leave")")
  [ "$x" -gt 0 ] || { bad "no question box after Battle > Leave Battle; $(S "$1-leave")"; return 1; }
  click "$x" "$y"; pause 10; shot "$1-after"
}
# install_game: the install for SOURCE.
install_game() {
  keys "$WELCOME" alt+i; keys "$INSTALL" Return
  pause 1; xdotool key ctrl+a; xdotool type --delay 30 'C:\Games\CyberStorm'
  case $SOURCE in
    update) pause 1; xdotool key Return; pause 1.5; xdotool key alt+i ;;              # Yes is the default
    gog)    pause 1; xdotool key Return; pause 1.5; xdotool key alt+i ;;              # no update question
    *)      pause 1; xdotool key Return; pause 1.5; xdotool key Up; pause 0.5; xdotool key alt+i ;;  # No
  esac
  wait_for 300 test -f "$TOML" && ok "installed" || { bad "the install did not finish"; stop; exit 1; }
  local want; want=$(case $SOURCE in update) echo 1.10a-en ;; gog) echo gog-1.1-en ;; *) echo 1.00a-en ;; esac)
  grep -q "^edition = \"$want\"" "$TOML" && ok "edition $want" || bad "edition is not $want"
  [ -f "$G/game/CSFIT.DLL" ] && ok "CSFIT.DLL is beside the game" || bad "no CSFIT.DLL in the game folder"
  pause 3; keys "$INSTALL" Escape
}

echo "== 0. set-up ($SOURCE)"
[ -f "$EXE" ] || { echo "no launcher at $EXE; build it first"; exit 2; }
python3 -c 'import PIL' 2>/dev/null || { echo "Python's Pillow is needed to measure the screenshots"; exit 2; }
for t in xdotool wmctrl xwininfo xprop import Xvfb openbox i686-w64-mingw32-gcc; do command -v $t >/dev/null || { echo "$t is needed"; exit 2; }; done
geo=$(xdotool getdisplaygeometry); [ "$geo" = "1920 1080" ] || { echo "the screen is $geo; this test needs 1920 x 1080"; exit 2; }
i686-w64-mingw32-gcc -O1 -o "$work/game-window.exe" "$CRATE/tools/game-window.c" || { echo "tools/game-window.c did not build"; exit 2; }
[ ! -e "$DATA" ] || { echo "Revival's data folder is already in the prefix; run Uninstall or move it aside first"; exit 2; }
[ ! -e "$C/Games" ] && [ ! -e "$C/GOG Games" ] || { echo "C:\\Games or C:\\GOG Games already exists in the prefix; remove it first"; exit 2; }
if [ "$SOURCE" = gog ]; then
  [ -f "$FIT_GOG/CSTORM.EXE" ] || { echo "no CSTORM.EXE in $FIT_GOG"; exit 2; }
  stop; mkdir -p "$GOGDIR"; cp -a "$FIT_GOG/." "$GOGDIR/"
  wine reg add 'HKLM\SOFTWARE\GOG.com\Games\2099484877' /v path /d 'C:\GOG Games\MissionForce CyberStorm' /f /reg:32 >/dev/null 2>&1
fi
mkdir -p "$SHOTS"
export LAUNCHER="$EXE"
restart

echo "== 1. install; full screen 1920 x 1080, sharp"
install_game
if [ -z "$ONLY" ]; then   # FIT_ONLY=2 goes from the install straight to check 2
grep -q '^fullscreen = true' "$TOML" && grep -q '^smooth = false' "$TOML" && ok "the defaults are full screen, sharp" || bad "the defaults are not full screen, sharp"
play
# The intro: the box of three shots (a movie frame can be dark at an edge).
pause 7; geom intro-a; pause 2; shot intro-b; pause 2; shot intro-c
fit640
ix0=99999; iy0=99999; ix1=0; iy1=0
for s in intro-a intro-b intro-c; do
  read -r a b c d < <($M lit "$(S $s)" "$CX" "$CY" "$CW" "$CH")
  [ "$c" -gt 0 ] || continue
  ix0=$((a < ix0 ? a : ix0)); iy0=$((b < iy0 ? b : iy0)); ix1=$((c > ix1 ? c : ix1)); iy1=$((d > iy1 ? d : iy1))
done
near "$ix0" "$DX" && near "$iy0" "$DY" && near "$((ix1 + 1))" "$((DX + DW))" && near "$((iy1 + 1))" "$((DY + DH))" \
  && ok "the intro fills the fitted frame: ($ix0, $iy0)..($ix1, $iy1), expected ${DW} x ${DH} at ($DX, $DY)" \
  || bad "the intro is ($ix0, $iy0)..($ix1, $iy1), expected ${DW} x ${DH} at ($DX, $DY); $(S intro-b)"
pause 40; geom menu; fit640; menu_ok menu "full screen"; SHARP_MENU=$MENU
start_battle fs
left_changed fs-menu0 fs-single && ok "a click on Single Player at its fitted spot opened the next menu" || bad "the click on Single Player did nothing; $(S fs-single)"
read -r p _ < <($M diff "$(S fs-single)" "$(S fs-quick)" "$CX" "$CY" "$CW" "$CH"); [ "$p" -ge 100 ] && ok "Quick Encounter opened" || bad "Quick Encounter did not open; $(S fs-quick)"
geom fs-battle; fills fs-battle "full screen"; HINT1=$HINT
# The right-click menu: M at the centre of the client; it must open with its corner at the cursor.
mx=$((CX + CW / 2)); my=$((CY + CH / 3)); focus_game; xdotool mousemove "$mx" "$my"; pause 1; shot fs-m0
xdotool key m; pause 2; shot fs-m1; xdotool key Escape; pause 1; xdotool mousemove 0 0
read -r px py < <($M popup "$(S fs-m1)" "$CX" "$CY" "$CW" "$CH")
scale=$(( (CH - HINT1 + 479) / 480 ))
[ "$px" -gt 0 ] && [ $((px - mx)) -ge -$((TOL + scale)) ] && [ $((px - mx)) -le $((TOL + scale)) ] && [ $((py - my)) -ge -$((TOL + scale)) ] && [ $((py - my)) -le $((TOL + scale)) ] \
  && ok "the M menu opened at the cursor: corner ($px, $py), cursor ($mx, $my)" || bad "the M menu's corner is ($px, $py) for a cursor at ($mx, $my); $(S fs-m1)"
if leave_battle fs; then
  geom fs-after; fit640
  read -r a b c d < <($M lit "$(S fs-after)" "$CX" "$CY" "$CW" "$CH")
  ml=$($M dark "$(S fs-after)" "$CX" "$CY" $((DX - TOL)) "$CH"); mr=$($M dark "$(S fs-after)" $((CX + DX + DW + TOL)) "$CY" $((CW - DX - DW - TOL)) "$CH")
  [ "$ml" = 0 ] && [ "$mr" = 0 ] && [ $((c - a)) -ge $((DW * 3 / 4)) ] && ok "after the battle: a centred ${DW} x ${DH} screen with clean black margins" \
    || bad "after the battle: art ($a, $b)..($c, $d), $ml and $mr lit pixels in the margins; $(S fs-after)"
fi
[ -n "${GPID:-}" ] && kill -0 "$GPID" 2>/dev/null && ok "the game is still running" || bad "the game ended"

echo "== 3. window mode at 1920 x 1080"
restart; settings alt+w; grep -q '^fullscreen = false' "$TOML" && ok "window mode saved" || bad "window mode was not saved"
play; pause 55; geom win-open
read -r _ _ waw wah < <(xprop -root _NET_WORKAREA | tr -d ',' | awk '{print $3, $4, $5, $6}')
u=$(( waw * 3 / 16 < wah / 4 ? waw * 3 / 16 : wah / 4 ))
near "$CW" $((4 * u)) && near "$CH" $((3 * u)) && ok "the window opened with a ${CW} x ${CH} client (expected $((4 * u)) x $((3 * u)))" \
  || bad "the window opened with a ${CW} x ${CH} client, expected $((4 * u)) x $((3 * u)); $(S win-open)"
OPEN_XW=$XW; OPEN_XH=$XH
fit640; menu_ok win-open "the opening window"
# gamewin: the game window's Windows-side sizes (tools/game-window.c): MINW MINH WINW WINH CLW CLH.
gamewin() { wine "$work/game-window.exe" 2>/dev/null | tr -d '\r' || echo 0 0 0 0 0 0; }
# resize_menu NAME W H: resize the window to W x H (or "max"), then the menu and a click.
resize_menu() {
  if [ "$2" = max ]; then wmctrl -i -r "$GWIN" -b add,maximized_vert,maximized_horz; else xdotool windowsize "$GWIN" "$2" "$3"; fi
  pause 4; geom "$1"; fit640; menu_ok "$1" "window $2${3:+ x $3}"
  clickb 75 341; pause 4; shot "$1-single"
  left_changed "$1" "$1-single" && ok "window $2${3:+ x $3}: a click on Single Player landed" || bad "window $2${3:+ x $3}: the click on Single Player did nothing; $(S "$1-single")"
  clickb 27 421; pause 4      # Return to General Menu
  [ "$2" = max ] && { wmctrl -i -r "$GWIN" -b remove,maximized_vert,maximized_horz; pause 2; }
  return 0
}
resize_menu win-800 800 600
if [ "$SOURCE" = disc ]; then
  resize_menu win-1500 1500 700
  resize_menu win-700 700 1000
  # The smallest window. The game answers WM_GETMINMAXINFO with a minimum tracking size, so a
  # player's drag stops there; Revival does not fit the picture below it (an X window forced
  # smaller leaves the Windows client at the minimum). Ask the window, then check that size.
  read -r mnw mnh ww wh cw ch < <(gamewin)
  minw=$((mnw - (ww - cw))); minh=$((mnh - (wh - ch)))
  if [ "${mnw:-0}" -gt 0 ] && [ "$minw" -ge 640 ] && [ "$minh" -ge 480 ]; then
    ok "the game sets a smallest window of ${mnw} x ${mnh}: a ${minw} x ${minh} client"
    resize_menu win-min "$minw" $((minh + XH - CH))
    read -r _ _ _ _ cw ch < <(gamewin)
    [ "$cw" = "$minw" ] && [ "$ch" = "$minh" ] && [ "$CW" = "$minw" ] && [ "$CH" = "$minh" ] \
      && ok "at the smallest size the game's client and the X window agree: ${CW} x ${CH}" \
      || bad "at the smallest size the game's client is ${cw} x ${ch}, the X window's ${CW} x ${CH}, expected ${minw} x ${minh}"
  else
    bad "the game sets no smallest window size of at least a 640 x 480 client: minimum ${mnw:-?} x ${mnh:-?}, window ${ww:-?} x ${wh:-?}, client ${cw:-?} x ${ch:-?}"
  fi
  resize_menu win-max max
  # A battle in the opening size, then one resize.
  xdotool windowsize "$GWIN" "$OPEN_XW" "$OPEN_XH"; pause 4; geom win-b0
  # The hint line's height is measured here: in a window it is not the full-screen one.
  start_battle win; geom win-battle; fills win-battle "window ${CW} x ${CH}"; HINTW=$HINT
  read -r BW0 BH0 < <($M size "$CW" $((CH - HINTW)))
  xdotool windowsize "$GWIN" 1500 700; pause 5; geom win-battle2; battle win-battle2
  read -r DX DY DW DH _ < <($M place "$CW" $((CH - HINTW)) "$BW0" "$BH0"); BW=$BW0; BH=$BH0
  near "$FX0" "$DX" && near $((FX1 + 1)) $((DX + DW)) && near "$FY0" "$DY" && near $((FY1 + 1)) $((DY + DH)) \
    && ok "the battle resized to ${CW} x ${CH} keeps its ${BW} x ${BH} buffer, fitted ${DW} x ${DH} at ($DX, $DY) with bars" \
    || bad "the resized battle is ($FX0, $FY0)..($FX1, $FY1), expected ${DW} x ${DH} at ($DX, $DY); $(S win-battle2)"
  clickb 424 $((BH - 64)); pause 3; shot win-next
  read -r p _ < <($M diff "$(S win-battle2)" "$(S win-next)" $((CX + DX)) $((CY + DY + DH * (BH - 90) / BH)) "$DW" $((DH * 90 / BH)))
  [ "$p" -ge 5 ] && ok "a click on the next-unit arrow in the resized battle selected another unit" || bad "the click on the next-unit arrow did nothing; $(S win-next)"
  if leave_battle win; then
    geom win-after; fit640; clickb 587 453; pause 6; shot win-quick2
    fit640; clickb 307 458; pause 25; xdotool key Return; pause 10; geom win-battle3; fills win-battle3 "the next battle at ${CW} x ${CH}"
  fi
fi
fi   # the end of checks 1 and 3 (skipped by FIT_ONLY=2)

if [ "$SOURCE" = disc ]; then
  if [ -z "$ONLY" ]; then
  echo "== 4. exact enlargement at 1280 x 960"
  restart; play; pause 55
  geom e0; xdotool windowsize "$GWIN" 640 $((480 + CY - WY)); pause 4; geom ref640
  [ "$CW" = 640 ] && [ "$CH" = 480 ] || bad "the client is ${CW} x ${CH}, not 640 x 480"
  RX=$CX; RY=$CY
  xdotool windowsize "$GWIN" 1280 $((960 + CY - WY)); pause 4; geom x2
  if [ "$CW" = 1280 ] && [ "$CH" = 960 ]; then
    # 250 columns, not 290 (2026-12-04): the menu's turning Herc reaches buffer columns 262 to
    # 289 with its gun at some angles, so the two captures differed there by about 900 pixels (in two
    # separate runs), only there, whenever they caught it at different angles. Columns 0 to 249 hold
    # the menu text and the logo's left part and never the Herc; a one-row shift still gives 32,750.
    n=$($M same "$(S ref640)" "$RX" "$RY" "$(S x2)" "$CX" "$CY" 250 480)
    [ "$n" = 0 ] && ok "at 1280 x 960 the menu's fixed part (250 x 480) is the 640 x 480 capture enlarged twice, pixel for pixel" \
      || bad "at 1280 x 960, $n pixels differ from the 640 x 480 capture enlarged twice; $(S x2) $(S ref640)"
  else
    bad "the client is ${CW} x ${CH}, not 1280 x 960"
  fi

  echo "== 5. smoothed, full screen"
  restart; settings alt+f alt+p; grep -q '^smooth = true' "$TOML" && grep -q '^fullscreen = true' "$TOML" && ok "full screen, smoothed saved" || bad "smoothed was not saved"
  play; pause 55; geom smooth-menu; fit640; menu_ok smooth-menu "smoothed"
  [ "$MENU" = "$SHARP_MENU" ] && ok "the same box as sharp ($MENU)" || { read -r a b c d e <<< "$MENU"; read -r f g h i j <<< "$SHARP_MENU"
    near "$a" "$f" && near "$b" "$g" && near "$c" "$h" && near "$d" "$i" && near "$e" "$j" && ok "the same box as sharp, within $TOL ($MENU against $SHARP_MENU)" || bad "smoothed $MENU, sharp $SHARP_MENU"; }
  read -r tx ty < <(at 70 330); read -r tx1 ty1 < <(at 290 470)
  ns=$($M colours "$(S smooth-menu)" "$tx" "$ty" $((tx1 - tx)) $((ty1 - ty))); nh=$($M colours "$(S menu)" "$tx" "$ty" $((tx1 - tx)) $((ty1 - ty)))
  [ "$ns" -gt "$nh" ] && ok "more distinct colours in the menu text: $ns smoothed against $nh sharp" || bad "$ns colours smoothed, $nh sharp"
  clickb 75 341; pause 4; shot smooth-single
  left_changed smooth-menu smooth-single && ok "smoothed: a click on Single Player landed" || bad "smoothed: the click did nothing; $(S smooth-single)"

  echo "== 7. a movie during a resize, in a window"
  restart; settings alt+w alt+p; grep -q '^smooth = false' "$TOML" && ok "window, sharp saved" || bad "window, sharp was not saved"
  play; pause 6; xdotool windowsize "$GWIN" 1500 700; pause 3; geom mov-a; pause 2; shot mov-b; pause 2; shot mov-c
  fit640; ix0=99999; iy0=99999; ix1=0; iy1=0
  for s in mov-a mov-b mov-c; do
    read -r a b c d < <($M lit "$(S $s)" "$CX" "$CY" "$CW" "$CH")
    [ "$c" -gt 0 ] || continue
    ix0=$((a < ix0 ? a : ix0)); iy0=$((b < iy0 ? b : iy0)); ix1=$((c > ix1 ? c : ix1)); iy1=$((d > iy1 ? d : iy1))
  done
  near "$ix0" "$DX" && near "$iy0" "$DY" && near "$((ix1 + 1))" "$((DX + DW))" && near "$((iy1 + 1))" "$((DY + DH))" \
    && ok "the intro followed the resize: ($ix0, $iy0)..($ix1, $iy1), the fitted ${DW} x ${DH} at ($DX, $DY)" \
    || bad "the intro after the resize is ($ix0, $iy0)..($ix1, $iy1), expected ${DW} x ${DH} at ($DX, $DY); $(S mov-b)"
  fi   # the end of checks 4, 5 and 7 (skipped by FIT_ONLY=2)

  echo "== 2. full screen on other screens"
  restart; settings alt+f; stop
  d=90
  for size in ${FIT_SIZES:-1366x768 2560x1440 3840x2160 5120x1440 1080x1920}; do
    while [ -e "/tmp/.X11-unix/X$d" ]; do d=$((d + 1)); done
    Xvfb ":$d" -screen 0 "${size}x24" -nolisten tcp >/dev/null 2>&1 & xp=$!; XPIDS+=("$xp"); pause 2
    DISPLAY=":$d" setsid openbox >/dev/null 2>&1 & op=$!; XPIDS+=("$op"); pause 2
    (
      export DISPLAY=":$d"
      restart; play; pause 55; geom "s$size-menu"; fit640; menu_ok "s$size-menu" "$size"
      start_battle "s$size"
      left_changed "s$size-menu0" "s$size-single" && ok "$size: a click on Single Player landed" || bad "$size: the click did nothing; $(S "s$size-single")"
      geom "s$size-battle"; fills "s$size-battle" "$size"; bar_reaches "s$size-battle" "$size"
      [ "${size#*x}" -gt "${size%x*}" ] && col_reaches "s$size-battle" "$size"
      stop
      exit $fail
    ) || fail=1
    kill "$op" "$xp" 2>/dev/null || true; pause 1
  done
fi

stop
if [ $fail -eq 0 ]; then
  rm -rf "$C/Games" "$DATA" "$U/Desktop/MissionForce CyberStorm Revival.lnk" "$C/GOG Games"
  [ "$SOURCE" = gog ] && { wine reg delete 'HKLM\SOFTWARE\GOG.com' /f /reg:32 >/dev/null 2>&1 || true; wineserver -k 2>/dev/null || true; }
fi
[ $fail -eq 0 ] && echo "fit-test: pass" || echo "fit-test: FAILED"
exit $fail
