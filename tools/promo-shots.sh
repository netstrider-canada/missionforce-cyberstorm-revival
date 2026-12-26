#!/usr/bin/env bash
# promo-shots.sh - real screenshots of Revival and the game for a public page (the Mod DB page,
# the GitHub README): the Welcome window with the game installed, a battle in full screen with
# Bigger battlefield on at 1920 x 1080, 3440 x 1440 and 5120 x 1440, and the main menu in full
# screen on 3840 x 2160 with the smooth filter on (plus a smoothed 4K battle as a spare). Nothing
# is drawn or composited: every file is a straight capture of the screen (the Welcome shot is
# cropped to its window). Look at every shot at full size before it goes anywhere public.
#
# Usage: tools/promo-shots.sh <out folder>
#   Starts its own virtual screens (Xvfb plus openbox, display :140 and up) and stops them at the
#   end, so it never touches a lane test's screen. Needs the lane prefix from `tools/wine-lane.sh
#   setup` (disc on D:), Wine's own desktop OFF, Xvfb, openbox, xdotool, xwininfo, ImageMagick,
#   Python with Pillow, and a built launcher (LAUNCHER picks another build; the default is
#   target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe). Refuses (via lane_preflight) to run over an existing install.
# Steps (shared steps and click positions from tools/lane-lib.sh and tools/fit-test.sh):
#   1. Install from the disc with the default settings (full screen, sharp, Bigger battlefield on).
#   2. Welcome at 144 dpi (150 %), with a silent ALSA sound device so the Music row reads as it does
#      on a PC with speakers: welcome-openbox.png (cropped to the window, openbox frame) and
#      welcome-winframe.png (Wine's own desktop, Windows-style frame, cropped by trimming the
#      desktop). The display scale goes back to 96 afterwards.
#   3. battle-1080.png: Single Player > Quick Encounter > Begin Play, Enter past the briefing.
#   4. battle-ultrawide-3440.png and battle-5120x1440.png: the same on those screens.
#   5. Settings: the smooth filter on (Alt+P); menu-4k.png on 3840 x 2160, then battle-4k-smooth.png.
#   6. Clean-up: stop Wine, remove the install, Revival's data and the shortcut, put the display
#      scale back to 96 and Wine's desktop off, stop the screens. Always, so the prefix is clean.
# Exit: 0 once it ran (a missing shot means its step failed: read the output); 2 bad set-up.
# Never edit this script while a run is executing it: bash reads a script as it goes.
# The game copy: set CYBERSTORM_GAME_DIR (default $HOME/games/cyberstorm) once to the folder
# holding it; every default path here comes from it (tools/game-dir.sh lists the layout and the
# variables that still override it).
set -euo pipefail
OUT=${1:?usage: tools/promo-shots.sh <out folder>}
mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd)
XPIDS=()
# newscreen WxH: start Xvfb plus openbox on the next free display from :140 and export DISPLAY.
newscreen() {
  local d=140
  while [ -e "/tmp/.X11-unix/X$d" ]; do d=$((d + 1)); done
  Xvfb ":$d" -screen 0 "$1x24" -nolisten tcp >/dev/null 2>&1 & XPIDS+=("$!")
  python3 -c "import time; time.sleep(2)"
  DISPLAY=":$d" setsid openbox >/dev/null 2>&1 & XPIDS+=("$!")
  python3 -c "import time; time.sleep(2)"
  export DISPLAY=":$d"; echo "   screen $1 on :$d"
}
# endscreens: stop every screen this script started.
endscreens() { for p in "${XPIDS[@]}"; do kill "$p" 2>/dev/null || true; done; XPIDS=(); }
newscreen 1920x1080; MAIN=$DISPLAY
LANE_NAME=promo
# shellcheck source=tools/lane-lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lane-lib.sh"
SETTINGS="Game settings"
fake=$(mktemp -d); printf 'pcm.!default { type null }\n' > "$fake/.asoundrc"
# set_dpi N: Wine's display scale (as tools/review-shots.sh): 96 is 100 %, 144 is 150 %.
set_dpi() { stop; wine reg add 'HKCU\Control Panel\Desktop' /v LogPixels /t REG_DWORD /d "$1" /f >/dev/null 2>&1; stop; }
# finish: always leave the prefix clean and the screens stopped.
finish() {
  stop
  wine reg delete 'HKCU\Software\Wine\Explorer' /v Desktop /f >/dev/null 2>&1 || true
  wine reg add 'HKCU\Control Panel\Desktop' /v LogPixels /t REG_DWORD /d 96 /f >/dev/null 2>&1 || true
  stop
  rm -rf "$C/Games" "$DATA" "$U/Desktop/MissionForce CyberStorm Revival.lnk" "$fake"
  lane_cleanup; endscreens
}
trap finish EXIT
# settings KEYS...: open Settings, press the keys, Save, and wait for the rebuild (as fit-test.sh).
settings() {
  keys "$WELCOME" alt+s
  wait_for 20 has "$SETTINGS" || { bad "no Settings window"; return 1; }
  keys "$SETTINGS" "$@" alt+s
  wait_for 120 bash -c "! xdotool search --name '^$SETTINGS\$' >/dev/null 2>&1"
}
# start_battle: from the main menu, Single Player, Quick Encounter, Begin Play, then Enter past the
#   briefing (fit-test.sh's buffer positions, through lane-lib's 640 x 480 placement).
start_battle() {
  clickb 75 341; pause 4
  clickb 88 401; pause 6
  clickb 307 458; pause 25; focus_game; xdotool key Return; pause 12
}
# battle_on NAME: restart Revival, Play, wait out the intro, start a battle, keep the screen as NAME.
battle_on() {
  restart; play; pause 55; geom "$1-menu"; start_battle; xdotool mousemove 0 0; pause 1
  import -window root "$OUT/$1.png" && echo "   shot $OUT/$1.png"
}

echo "== 1. install"
lane_preflight
lane_install

echo "== 2. Welcome at 144 dpi"
set_dpi 144
HOME="$fake" bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1
wait_for 60 has "$WELCOME"; pause 4; xdotool mousemove 0 0; pause 1
id=$(winid "$WELCOME"); f=$(xwininfo -id "$(xwininfo -id "$id" -tree | awk '/Parent window id/ {print $4}')" 2>/dev/null || true)
# The openbox frame is the window's parent: crop to it so the title bar is kept.
fx=$(echo "$f" | awk '/Absolute upper-left X/ {print $4}'); fy=$(echo "$f" | awk '/Absolute upper-left Y/ {print $4}')
fw=$(echo "$f" | awk '/Width:/ {print $2}'); fh=$(echo "$f" | awk '/Height:/ {print $2}')
import -window root -crop "${fw}x${fh}+${fx}+${fy}" +repage "$OUT/welcome-openbox.png" && echo "   shot $OUT/welcome-openbox.png"
bash "$CRATE/tools/wine-lane.sh" desktop on >/dev/null
HOME="$fake" bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1
pause 12; xdotool mousemove 1919 0; pause 1
# Wine's desktop fills the screen with a taskbar along the bottom: trim the plain desktop away.
import -window root png:- | convert - -crop 1920x1040+0+0 +repage -fuzz 3% -trim +repage "$OUT/welcome-winframe.png" && echo "   shot $OUT/welcome-winframe.png"
bash "$CRATE/tools/wine-lane.sh" desktop off >/dev/null
set_dpi 96

echo "== 3. battle at 1920 x 1080"
battle_on battle-1080

echo "== 4. battles on wide screens"
for s in 3440x1440:battle-ultrawide-3440 5120x1440:battle-5120x1440; do
  stop; newscreen "${s%%:*}"; battle_on "${s#*:}"
done

echo "== 5. smoothed: the menu and a battle at 3840 x 2160"
stop; export DISPLAY=$MAIN; restart; settings alt+p
grep -q '^smooth = true' "$TOML" && ok "smooth filter saved" || bad "the smooth filter was not saved"
stop; newscreen 3840x2160
restart; play; pause 55; xdotool mousemove 0 0; pause 1
import -window root "$OUT/menu-4k.png" && echo "   shot $OUT/menu-4k.png"
geom menu4k; start_battle; xdotool mousemove 0 0; pause 1
import -window root "$OUT/battle-4k-smooth.png" && echo "   shot $OUT/battle-4k-smooth.png"

echo "== 6. clean-up"
echo "promo-shots: shots in $OUT"
