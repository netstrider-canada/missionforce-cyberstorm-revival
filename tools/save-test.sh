#!/usr/bin/env bash
# save-test.sh - prove saving and loading through the game's own file windows end to end under
# Wine (tests T15a to T15d), with no person at the keyboard.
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
# Checks (each prints ok or FAIL; screenshots in $SHOTS, default $REVIVAL_RUN_DIR/save-shots):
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
# The game copy: set CYBERSTORM_GAME_DIR (default $HOME/games/cyberstorm) once to the folder
# holding it; every default path here comes from it (tools/game-dir.sh lists the layout and the
# variables that still override it).
set -euo pipefail
LANE_NAME=save
SAVE_GOG=${SAVE_GOG:-${CYBERSTORM_GOG:-}}; SOURCE=disc; [ "${SAVE_UPDATE:-0}" = 1 ] && SOURCE=update; [ -n "${SAVE_GOG:-}" ] && { SOURCE=gog; GOG_SRC=$SAVE_GOG; }
# Install, the base, menus, shots, crash detection and the forced DLLs: tools/lane-lib.sh.
source "$(dirname "${BASH_SOURCE[0]}")/lane-lib.sh"
# variant NAME CBS EXPECT: play with the DLL now in place, reach the base and save to CBS (a name
#   in the game folder); EXPECT is "works" (the file is written, the game runs, Load opens it) or
#   "crash" (pressing Save ends the game or brings up Wine's crash window).
variant() {
  local name=$1 cbs=$2 expect=$3 win="C:\\Games\\CyberStorm\\game\\$2"
  start_game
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
lane_preflight
lane_install

echo "== 1. T15d: save and load with the real DLL"
variant t15d T15D.CBS works

echo "== 2. T15b: the lookup forced to fail, with D2"
dll_forced_d2 "$work/forced-d2.dll" || { bad "T15b: could not force the lookup"; exit 1; }
dll_use "$work/forced-d2.dll"
variant t15b T15B.CBS works
dll_restore || true

echo "== 3. T15c (negative control): the lookup forced to fail, D1 only"
dll_forced_d1 "$work/forced-d1.dll" || { bad "T15c: could not build the D1-only forced DLL"; exit 1; }
dll_use "$work/forced-d1.dll"
variant t15c T15C.CBS crash
dll_restore && ok "the real DLL is back in place" || bad "the game folder's DLL is not the real one after the variants"

lane_finish save-test
